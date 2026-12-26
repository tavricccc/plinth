//! One round of the sync: what happens to every path, given the local file, the one on the server
//! and the state that both had in common.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dayleaf_backend::fs;
use dayleaf_core::diff::{Merge3Result, merge3};

use crate::config::SyncConflictPolicy;
use crate::files::{canonicalize, write_atomic_dated};

use super::e2ee::{decrypt_blob, encrypt_blob};
use super::engine::{
    LOCAL_CHANGED, ManifestEntry, RemoteStore, SyncOptions, SyncSummary, TOO_LARGE,
    WorkspaceManifest, build_local_entry, content_hash, is_safe_sync_rel, object_key,
};
use super::scan::{
    Current, FOLDER_MARK, LocalScanned, ScannedWorkspace, fold_case, forget_hash, join_rel,
    marked_folder, read_again,
};
use super::trash;

/// Start of an error that concerns a single file. The others are synced all the same.
const BLOCKED: &str = "Cannot sync this file";

type Files = BTreeMap<String, ManifestEntry>;

/// What a [`Round`] starts from.
pub(super) struct Start<'a> {
    pub scanned: ScannedWorkspace,
    /// Example notes as they were installed.
    pub starter: WorkspaceManifest,
    /// The file list of the server.
    pub theirs: &'a WorkspaceManifest,
    /// The last state that both sides had in common.
    pub base: WorkspaceManifest,
}

/// Result of a [`Round`].
pub(super) struct Outcome {
    /// The new file list for the server.
    pub manifest: WorkspaceManifest,
    /// The baseline once the server has that list.
    pub baseline: WorkspaceManifest,
    /// The baseline as long as it does not.
    pub reached: WorkspaceManifest,
}

pub(super) struct Round<'a> {
    root: &'a Path,
    remote: &'a dyn RemoteStore,
    options: &'a SyncOptions<'a>,
    summary: &'a mut SyncSummary,
    scanned: ScannedWorkspace,
    /// Example notes as they were installed.
    starter: WorkspaceManifest,
    /// The files on the server, under the names they are going to have.
    theirs: Files,
    /// The last state that both sides had in common. Follows as local files are replaced.
    base: Files,
    next: Files,
    /// 本轮没有处理的路径在基线里保持原样，等内容可读时再比较。
    untouched: Vec<(String, Option<ManifestEntry>)>,
    /// Folders that lost something to another device, and go too if nothing is left in them.
    emptied: BTreeSet<String>,
    /// Contents that the server has.
    uploaded: HashSet<String>,
    /// Deleted items on the server by original path and contents.
    trashed: HashMap<(String, String), String>,
}

impl<'a> Round<'a> {
    pub fn new(
        root: &'a Path,
        remote: &'a dyn RemoteStore,
        options: &'a SyncOptions<'a>,
        summary: &'a mut SyncSummary,
        Start {
            scanned,
            starter,
            theirs,
            base,
        }: Start<'_>,
    ) -> Self {
        let hashes = theirs.files.values().map(|entry| entry.blob_hash.clone());
        let trashed = theirs.files.iter().filter_map(|(name, entry)| {
            let original = original_path(name)?.to_owned();
            Some(((original, entry.blob_hash.clone()), name.clone()))
        });
        Self {
            root,
            remote,
            options,
            summary,
            scanned,
            starter,
            uploaded: hashes.collect(),
            trashed: trashed.collect(),
            theirs: theirs.files.clone(),
            base: base.files,
            next: Files::new(),
            untouched: Vec::new(),
            emptied: BTreeSet::new(),
        }
    }

    /// Brings every path in order. What was done up to an error is in [`Round::finish`].
    ///
    /// # Errors
    /// The server failed, or something changed meanwhile.
    pub fn run(&mut self) -> Result<(), String> {
        self.match_letter_case();
        let paths: BTreeSet<String> = (self.scanned.files.keys())
            .chain(self.theirs.keys())
            .chain(self.base.keys())
            .cloned()
            .collect();
        for rel in paths {
            match self.settle(&rel) {
                Err(error) if error.starts_with(BLOCKED) => self.block(rel),
                result => result?,
            }
        }
        self.drop_clashes();
        for folder in &self.emptied {
            remove_emptied_folder(self.root, folder, &self.next);
        }
        Ok(())
    }

    pub fn finish(self) -> Outcome {
        let manifest = |files| WorkspaceManifest {
            files,
            ..WorkspaceManifest::default()
        };
        let mut baseline = self.next.clone();
        for (rel, entry) in self.untouched {
            match entry {
                Some(entry) => baseline.insert(rel, entry),
                None => baseline.remove(&rel),
            };
        }
        Outcome {
            manifest: manifest(self.next),
            baseline: manifest(baseline),
            reached: manifest(self.base),
        }
    }

    /// Leaves both sides of `rel` as they are.
    fn leave(&mut self, rel: String) {
        if let Some(entry) = self.theirs.get(&rel) {
            self.next.insert(rel.clone(), entry.clone());
        }
        let base = self.base.get(&rel).cloned();
        self.untouched.push((rel, base));
    }

    fn block(&mut self, rel: String) {
        self.summary.blocked.push(rel.clone());
        self.leave(rel);
    }

    /// Follows files whose names changed in nothing but letter case. Windows takes both names for
    /// the same file: the new one would look taken, and deleting the old one would delete it.
    fn match_letter_case(&mut self) {
        let mut renamed: HashMap<String, Option<String>> = HashMap::new();
        for rel in self.theirs.keys() {
            if !self.scanned.files.contains_key(rel) {
                renamed
                    .entry(fold_case(rel))
                    .and_modify(|name| *name = None)
                    .or_insert_with(|| Some(rel.clone()));
            }
        }
        let pairs: Vec<(String, String)> = (self.scanned.files.keys())
            .filter(|ours| !self.theirs.contains_key(*ours) && !self.scanned.is_skipped(ours))
            .filter_map(|ours| {
                let folded = fold_case(ours);
                let theirs = renamed.get(&folded)?.clone()?;
                let clear =
                    !self.scanned.ambiguous.contains(&folded) && !self.scanned.is_skipped(&theirs);
                clear.then(|| (ours.clone(), theirs))
            })
            .collect();
        for (ours, theirs) in pairs {
            match (
                self.base.contains_key(&ours),
                self.base.contains_key(&theirs),
            ) {
                (true, true) => {}
                (false, true) => {
                    // Renamed here.
                    rename_key(&mut self.theirs, &theirs, &ours);
                    rename_key(&mut self.base, &theirs, &ours);
                }
                (_, false) => self.follow_rename(&ours, &theirs),
            }
        }
    }

    /// Gives the local file `old` the name `new` that it has on the server.
    fn follow_rename(&mut self, old: &str, new: &str) {
        let (from, to) = match (marked_folder(old), marked_folder(new)) {
            (Some(from), Some(to)) => (from, to),
            _ => (old, new),
        };
        if rename_letter_case(self.root, from, to).is_err() {
            // Open in another program, for example. The next round tries again.
            self.summary.blocked.push(old.to_owned());
            self.scanned
                .skipped
                .extend([old.to_owned(), new.to_owned()]);
            return;
        }
        if let Some(mut item) = self.scanned.files.remove(old) {
            forget_hash(&item.abs_path);
            item.abs_path = join_rel(self.root, new);
            self.scanned.files.insert(new.to_owned(), item);
        }
        self.scanned.folded.insert(fold_case(new), new.to_owned());
        rename_key(&mut self.base, old, new);
        if let Some((folder, _)) = from.rsplit_once('/') {
            self.emptied.insert(folder.to_owned());
        }
        self.summary.downloaded += 1;
    }

    /// Whether a file whose name differs in letter case only is in the place of `rel`.
    fn is_taken(&self, rel: &str) -> bool {
        (self.scanned.folded.get(&fold_case(rel))).is_some_and(|name| name != rel)
            && fs::is_file(join_rel(self.root, rel))
    }

    fn settle(&mut self, rel: &str) -> Result<(), String> {
        if self.scanned.is_skipped(rel) {
            self.leave(rel.to_owned());
            return Ok(());
        }
        let local = self.scanned.files.get(rel);
        let theirs = self.theirs.get(rel);
        let local_hash = local.map(|item| item.entry.blob_hash.as_str());
        let remote_hash = theirs.map(|entry| entry.blob_hash.as_str());
        if local_hash == remote_hash {
            // 沿用远端的修改时间：只有时间不同不值得重写清单。
            match theirs.cloned() {
                Some(entry) => self.agree(rel, entry),
                None => drop(self.base.remove(rel)),
            }
            return Ok(());
        }
        let (local, theirs) = (local.cloned(), theirs.cloned());
        let base = self.base.get(rel).cloned();
        if local.is_none() && theirs.is_some() {
            if self.is_taken(rel) {
                self.summary.case_collisions.push(rel.to_owned());
                return Err(blocked(rel, "the name is taken"));
            }
            if cfg!(windows) && !is_windows_name(rel) {
                return Err(blocked(rel, "the name is not allowed here"));
            }
        }
        let base_hash = base.as_ref().map(|entry| entry.blob_hash.as_str());
        let local_hash = local.as_ref().map(|item| item.entry.blob_hash.as_str());
        let remote_hash = theirs.as_ref().map(|entry| entry.blob_hash.as_str());
        if let Some(folder) = marked_folder(rel) {
            let local_changed = local_hash != base_hash;
            return self.settle_folder(rel, folder, local, theirs, local_changed);
        }

        // A pristine example has no user edits. A real note at the same path wins,
        // but the on-disk content must still match our scan before replacing it.
        let example = base.is_none()
            && local_hash.is_some()
            && local_hash
                == (self.starter.files.get(original_path(rel).unwrap_or(rel)))
                    .map(|e| e.blob_hash.as_str());
        if example && theirs.is_none() {
            return Ok(());
        }
        let local_changed = !example && local_hash != base_hash;
        let remote_changed = remote_hash != base_hash;
        match (local, theirs) {
            (Some(local), Some(theirs)) if local_changed && remote_changed => {
                self.reconcile(rel, &local, theirs, base.as_ref())
            }
            // 远端删除但本地有未同步新改动时同样上传：保留本地版本，不静默删文件。
            (Some(local), _) if local_changed => self.upload(rel, &local),
            // 本地已删但远端有新改动时同样下载：拉回远端新版本以免丢改动。
            (local, Some(theirs)) if remote_changed => self.download(rel, local.as_ref(), theirs),
            (Some(local), None) => self.remove_local(rel, &local),
            _ => {
                // Deleted here. A file that is being replaced can be missing for a moment.
                if fs::is_file(join_rel(self.root, rel)) {
                    return Err(format!("{LOCAL_CHANGED}: {rel}"));
                }
                self.summary.deleted_remote += 1;
                Ok(())
            }
        }
    }

    /// Records that both sides have `entry` at `rel`.
    fn agree(&mut self, rel: &str, entry: ManifestEntry) {
        self.base.insert(rel.to_owned(), entry.clone());
        self.next.insert(rel.to_owned(), entry);
    }

    fn settle_folder(
        &mut self,
        rel: &str,
        folder: &str,
        local: Option<LocalScanned>,
        theirs: Option<ManifestEntry>,
        local_changed: bool,
    ) -> Result<(), String> {
        if local_changed {
            if let Some(local) = local {
                self.upload_blob(&local.entry, || Ok(Vec::new()))?;
                self.next.insert(rel.to_owned(), local.entry);
            }
        } else if let Some(entry) = theirs {
            let path = join_rel(self.root, folder);
            if !fs::is_dir(&path) {
                fs::create_dir_all(&path).map_err(|e| blocked(rel, e))?;
                self.summary.downloaded += 1;
            }
            self.agree(rel, entry);
        } else {
            self.base.remove(rel);
            self.emptied.insert(folder.to_owned());
        }
        Ok(())
    }

    fn upload(&mut self, rel: &str, local: &LocalScanned) -> Result<(), String> {
        let key = self.options.key;
        if self.upload_blob(&local.entry, || read_scanned(key, rel, local))? {
            self.next.insert(rel.to_owned(), local.entry.clone());
            self.summary.uploaded += 1;
        } else {
            // The server keeps what it has, and this device still counts as changed.
            self.summary.oversized.push(rel.to_owned());
            self.leave(rel.to_owned());
        }
        Ok(())
    }

    fn download(
        &mut self,
        rel: &str,
        local: Option<&LocalScanned>,
        theirs: ManifestEntry,
    ) -> Result<(), String> {
        let bytes = self.fetch(rel, &theirs.blob_hash)?;
        self.ensure_unchanged(rel, local)?;
        self.write(rel, local, &bytes, theirs.modified_unix)?;
        self.agree(rel, theirs);
        self.summary.downloaded += 1;
        Ok(())
    }

    fn remove_local(&mut self, rel: &str, local: &LocalScanned) -> Result<(), String> {
        self.ensure_unchanged(rel, Some(local))?;
        let archived = (self.trashed)
            .get(&(rel.to_owned(), local.entry.blob_hash.clone()))
            .is_some_and(|path| fs::is_file(join_rel(self.root, path)));
        if rel.starts_with(trash::PREFIX) || archived {
            fs::remove_file(&local.abs_path)
        } else {
            (self.options.discard)(&local.abs_path)
        }
        .map_err(|e| blocked(rel, e))?;
        self.base.remove(rel);
        if let Some((folder, _)) = rel.rsplit_once('/') {
            self.emptied.insert(folder.to_owned());
        }
        self.summary.deleted_local += 1;
        Ok(())
    }

    /// Both sides changed: merges them, or keeps the local version as a conflict copy.
    fn reconcile(
        &mut self,
        rel: &str,
        local: &LocalScanned,
        theirs: ManifestEntry,
        base: Option<&ManifestEntry>,
    ) -> Result<(), String> {
        let key = self.options.key;
        let remote_bytes = self.fetch(rel, &theirs.blob_hash)?;
        let local_bytes = read_scanned(key, rel, local)?;
        if self.options.conflict_policy == SyncConflictPolicy::AutoMerge
            && let Some(base) = base
            // Old versions disappear from the server after a while. Being offline is no reason to
            // leave the user with two versions, though.
            && let Some(base_bytes) = self.fetch_if_present(&base.blob_hash)?
            && let Some(merged) = merge(&base_bytes, &local_bytes, &remote_bytes)
        {
            let modified = local.entry.modified_unix.max(theirs.modified_unix);
            self.ensure_unchanged(rel, Some(local))?;
            self.write(rel, Some(local), &merged, modified)?;
            self.base.insert(rel.to_owned(), theirs.clone());
            self.summary.merged += 1;
            let entry = build_local_entry(key, &merged, modified);
            if self.upload_blob(&entry, || Ok(merged))? {
                self.next.insert(rel.to_owned(), entry);
            } else {
                self.summary.oversized.push(rel.to_owned());
                self.next.insert(rel.to_owned(), theirs);
            }
            return Ok(());
        }
        // 存在不可无损合并的交叉冲突：本地另存冲突副本，工作路径写回远端最新版本以免丢任何一方。
        self.ensure_unchanged(rel, Some(local))?;
        let copy = self.write_conflict_copy(rel, &local_bytes, local.entry.modified_unix)?;
        if let Err(error) = self.write(rel, Some(local), &remote_bytes, theirs.modified_unix) {
            // Or every round would add another copy as long as the file is locked.
            let _ = fs::remove_file(join_rel(self.root, &copy));
            return Err(error);
        }
        self.agree(rel, theirs);
        self.summary.conflicts += 1;
        // The other devices need the second version as well, to let the user choose.
        let entry = build_local_entry(key, &local_bytes, local.entry.modified_unix);
        if self.upload_blob(&entry, || Ok(local_bytes))? {
            self.next.insert(copy, entry);
        } else {
            self.summary.oversized.push(copy);
        }
        Ok(())
    }

    /// The server refuses a list in which a file is also a folder. Two devices can add such a pair;
    /// the newcomer waits until one of them is renamed.
    fn drop_clashes(&mut self) {
        let clashes: Vec<String> = (self.next.keys())
            .filter_map(|rel| {
                let file = (rel.match_indices('/'))
                    .map(|(at, _)| &rel[..at])
                    .find(|folder| self.next.contains_key(*folder))?;
                let newcomer = if self.theirs.contains_key(rel) {
                    file
                } else {
                    rel
                };
                Some(newcomer.to_owned())
            })
            .collect();
        for rel in clashes {
            if self.next.remove(&rel).is_some() {
                self.block(rel);
            }
        }
    }

    /// 改写本地文件之前确认它仍是扫描时的内容：传输期间用户可能正在保存，直接覆盖会丢掉这次改动。
    fn ensure_unchanged(&self, rel: &str, local: Option<&LocalScanned>) -> Result<(), String> {
        let path = self.path_of(rel, local);
        match read_again(self.options.key, &path, local) {
            Ok(Current::Same(_)) => Ok(()),
            Ok(Current::Changed) => Err(format!("{LOCAL_CHANGED}: {rel}")),
            Err(e) => Err(blocked(rel, e)),
        }
    }

    /// An existing file keeps its own spelling: accents can be written in two ways.
    fn path_of(&self, rel: &str, local: Option<&LocalScanned>) -> PathBuf {
        local.map_or_else(|| join_rel(self.root, rel), |item| item.abs_path.clone())
    }

    fn write(
        &mut self,
        rel: &str,
        local: Option<&LocalScanned>,
        bytes: &[u8],
        modified_unix: u64,
    ) -> Result<(), String> {
        if !is_safe_sync_rel(rel) {
            return Err(format!("Refusing unsafe sync path: {rel:?}"));
        }
        let path = self.path_of(rel, local);
        // Lists show and sort notes by this time, which should not be that of the download.
        let modified = (modified_unix > 0)
            .then(|| UNIX_EPOCH.checked_add(Duration::from_secs(modified_unix)))
            .flatten();
        forget_hash(&path);
        write_atomic_dated(&path, bytes, modified).map_err(|e| blocked(rel, e))?;
        self.scanned
            .folded
            .entry(fold_case(rel))
            .or_insert_with(|| rel.to_owned());
        Ok(())
    }

    /// Writes `bytes` next to `rel` under a name of its own and returns that name.
    fn write_conflict_copy(
        &mut self,
        rel: &str,
        bytes: &[u8],
        modified_unix: u64,
    ) -> Result<String, String> {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (dir, file) = match rel.rsplit_once('/') {
            Some((d, f)) => (Some(d), f),
            None => (None, rel),
        };
        let (stem, ext) = match file.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s, Some(e)),
            _ => (file, None),
        };
        let mut candidate = String::new();
        for suffix in 0..1000 {
            let name = match (ext, suffix) {
                (Some(ext), 0) => format!("{stem}.sync-conflict-{secs}.{ext}"),
                (Some(ext), n) => format!("{stem}.sync-conflict-{secs}-{n}.{ext}"),
                (None, 0) => format!("{stem}.sync-conflict-{secs}"),
                (None, n) => format!("{stem}.sync-conflict-{secs}-{n}"),
            };
            candidate = match dir {
                Some(d) => format!("{d}/{name}"),
                None => name,
            };
            if !fs::exists(join_rel(self.root, &candidate)) {
                break;
            }
        }
        self.write(&candidate, None, bytes, modified_unix)?;
        Ok(candidate)
    }

    /// 上传远端还没有的内容；只有需要上传时才调用 `read` 取得内容。`false` 表示服务器因大小拒绝。
    fn upload_blob(
        &mut self,
        entry: &ManifestEntry,
        read: impl FnOnce() -> Result<Vec<u8>, String>,
    ) -> Result<bool, String> {
        // Refused contents of this run of the app, so that they are not sent again every minute.
        static REFUSED: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());
        let refused = || REFUSED.lock().unwrap_or_else(|e| e.into_inner());

        let (remote, key, uploaded) = (self.remote, self.options.key, &mut self.uploaded);
        if uploaded.contains(&entry.blob_hash) {
            return Ok(true);
        }
        let id = (remote.identity(), entry.blob_hash.clone());
        if entry.size > remote.upload_limit() || refused().contains(&id) {
            return Ok(false);
        }
        let obj_key = object_key(&entry.blob_hash, key.is_some())?;
        if entry.size >= remote.direct_upload_limit() && remote.has_object(&obj_key)? {
            uploaded.insert(entry.blob_hash.clone());
            return Ok(true);
        }
        let bytes = read()?;
        let payload = match key {
            Some(k) => encrypt_blob(k, &bytes)?,
            None => bytes,
        };
        match remote.put_object(&obj_key, &payload, None) {
            Ok(_) => {
                uploaded.insert(entry.blob_hash.clone());
                Ok(true)
            }
            Err(error) if error.starts_with(TOO_LARGE) => {
                refused().insert(id);
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    /// Contents that the server lists for `rel`. If it does not have them, only this file is stuck.
    fn fetch(&self, rel: &str, blob_hash: &str) -> Result<Vec<u8>, String> {
        self.fetch_if_present(blob_hash)?
            .ok_or_else(|| blocked(rel, "the server lacks its contents"))
    }

    /// Contents with the hash `blob_hash`; `None` if the server has none or others.
    fn fetch_if_present(&self, blob_hash: &str) -> Result<Option<Vec<u8>>, String> {
        let key = self.options.key;
        let Some((bytes, _)) = (self.remote).get_object(&object_key(blob_hash, key.is_some())?)?
        else {
            return Ok(None);
        };
        let bytes = match key {
            Some(k) => decrypt_blob(k, &bytes)?,
            None => bytes,
        };
        Ok(Some(bytes).filter(|bytes| content_hash(key, bytes) == blob_hash))
    }
}

fn blocked(rel: &str, reason: impl std::fmt::Display) -> String {
    format!("{BLOCKED}: {rel}: {reason}")
}

/// Where the item in Recently Deleted that `rel` belongs to was before.
fn original_path(rel: &str) -> Option<&str> {
    let (_, original) = rel.strip_prefix(trash::PREFIX)?.split_once('/')?;
    Some(original)
}

fn rename_key(files: &mut Files, old: &str, new: &str) {
    if let Some(entry) = files.remove(old) {
        files.insert(new.to_owned(), entry);
    }
}

/// The merged text, unless both sides changed the same lines or one is not text.
fn merge(base: &[u8], ours: &[u8], theirs: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8;
    match merge3(text(base).ok()?, text(ours).ok()?, text(theirs).ok()?) {
        Merge3Result::Clean(merged) => Some(merged.into_bytes()),
        Merge3Result::Conflict { .. } => None,
    }
}

/// Whether Windows can have a file at `rel`.
fn is_windows_name(rel: &str) -> bool {
    rel.split('/').all(|part| {
        let stem = part.split('.').next().unwrap_or_default().trim_end();
        let device = |name: &str| stem.eq_ignore_ascii_case(name);
        let port = stem.len() == 4
            && stem.is_char_boundary(3)
            && ["com", "lpt"]
                .iter()
                .any(|p| stem[..3].eq_ignore_ascii_case(p))
            && matches!(stem.as_bytes()[3], b'1'..=b'9');
        !part.contains(|c: char| c.is_control() || r#"<>:"|?*\"#.contains(c))
            && !part.ends_with(['.', ' '])
            && !["con", "prn", "aux", "nul"].into_iter().any(device)
            && !port
    })
}

/// Renames `old` to `new`, which differ in letter case only, together with the folders above.
fn rename_letter_case(root: &Path, old: &str, new: &str) -> std::io::Result<()> {
    let mut folder = root.to_path_buf();
    let mut parts = old.split('/').zip(new.split('/'));
    while let Some((from, to)) = parts.next() {
        let (source, target) = (folder.join(from), folder.join(to));
        if from != to {
            // Where letter case counts, the folder may hold other files that keep their place.
            let same =
                matches!((canonicalize(&source), canonicalize(&target)), (Ok(a), Ok(b)) if a == b);
            if !same {
                let (source, target) = parts
                    .fold((source, target), |(source, target), (from, to)| {
                        (source.join(from), target.join(to))
                    });
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                return fs::rename_no_replace(source, target);
            }
            fs::rename(&source, &target)?;
        }
        folder = target;
    }
    Ok(())
}

/// 重新读取扫描过的文件。扫描只留下哈希，整个工作区的内容（例如上百张照片）不会同时占用内存。
fn read_scanned(key: Option<&[u8; 32]>, rel: &str, item: &LocalScanned) -> Result<Vec<u8>, String> {
    match read_again(key, &item.abs_path, Some(item)) {
        Ok(Current::Same(Some(bytes))) => Ok(bytes),
        Ok(_) => Err(format!("{LOCAL_CHANGED}: {rel}")),
        Err(e) => Err(blocked(rel, e)),
    }
}

/// Removes `folder` and the folders around it as long as they are empty and gone from the vault.
fn remove_emptied_folder(root: &Path, folder: &str, manifest: &Files) {
    let mut folder = Some(folder);
    while let Some(rel) = folder {
        let inside = format!("{rel}/");
        let next = manifest.range(inside.clone()..).next();
        if next.is_some_and(|(name, _)| name.starts_with(&inside)) {
            return;
        }
        let path = join_rel(root, rel);
        let Ok(entries) = fs::read_dir(&path) else {
            return;
        };
        let names: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
        let is_junk = |path: &PathBuf| {
            let name = path.file_name().and_then(|name| name.to_str());
            name.is_some_and(|name| matches!(name, ".DS_Store" | "Thumbs.db" | FOLDER_MARK))
        };
        if !names.iter().all(is_junk) {
            return;
        }
        for junk in &names {
            let _ = fs::remove_file(junk);
        }
        // Fails if something was put there meanwhile, which then stays.
        if std::fs::remove_dir(&path).is_err() {
            return;
        }
        folder = rel.rsplit_once('/').map(|(parent, _)| parent);
    }
}
