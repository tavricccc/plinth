//! The files of the workspace as the sync engine sees them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use dayleaf_backend::fs::{self, Metadata, Stamp};
use unicode_normalization::UnicodeNormalization;

use super::engine::{
    ManifestEntry, SyncSummary, build_local_entry, content_hash, is_safe_sync_rel,
};
use super::trash;

/// Stands for an empty folder in the manifest, which only lists files. It is never written to disk.
pub(super) const FOLDER_MARK: &str = ".dayleaf-folder";

/// The folder that the manifest entry `rel` stands for.
pub(super) fn marked_folder(rel: &str) -> Option<&str> {
    rel.strip_suffix(FOLDER_MARK)?.strip_suffix('/')
}

/// Whether an empty folder at `rel` is worth syncing: everything but Dayleaf's own folders. Those of
/// a deleted folder count, or it would come back incomplete.
fn keeps_empty_folder(rel: &str) -> bool {
    match rel.strip_prefix(trash::PREFIX) {
        Some(item) => item.contains('/'),
        None => !rel.is_empty() && rel != ".dayleaf" && !rel.starts_with(".dayleaf/"),
    }
}

/// `rel` as file systems compare it that ignore letter case.
pub(super) fn fold_case(rel: &str) -> String {
    rel.to_lowercase()
}

pub(super) fn join_rel(root: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .fold(root.to_path_buf(), |acc, part| acc.join(part))
}

#[derive(Clone)]
pub(super) struct LocalScanned {
    pub abs_path: PathBuf,
    pub entry: ManifestEntry,
}

#[derive(Default)]
pub(super) struct ScannedWorkspace {
    pub files: BTreeMap<String, LocalScanned>,
    /// 存在但这一轮读不到内容的文件或目录：云盘占位符、仅大小写不同的重名。它们不是被删除了。
    pub skipped: BTreeSet<String>,
    /// Name of each file by its [`fold_case`].
    pub folded: HashMap<String, String>,
    /// Those of `folded` that several files share.
    pub ambiguous: HashSet<String>,
}

impl ScannedWorkspace {
    /// `rel` 自身或它所在的某一级目录是否被跳过。
    pub fn is_skipped(&self, rel: &str) -> bool {
        self.skipped.contains(rel)
            || rel
                .match_indices('/')
                .any(|(at, _)| self.skipped.contains(&rel[..at]))
    }

    fn block(&mut self, rel: String, summary: &mut SyncSummary) {
        summary.blocked.push(rel.clone());
        self.skipped.insert(rel);
    }
}

/// Hashes by path, for files whose size and modification time are still the same. A sync runs every
/// minute and after every edit; it must not read all photos of the vault each time.
static HASHES: Mutex<BTreeMap<PathBuf, (u64, Stamp, String)>> = Mutex::new(BTreeMap::new());

/// A file changed this recently may change again without getting another modification time.
const SETTLED_SECS: i64 = 2;

fn hashes() -> std::sync::MutexGuard<'static, BTreeMap<PathBuf, (u64, Stamp, String)>> {
    HASHES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Has the next scan read the file at `path` again.
pub(super) fn forget_hash(path: &Path) {
    hashes().remove(path);
}

/// The manifest entry of the file at `path`, which had `meta` just now.
fn entry_of(
    path: &Path,
    meta: &Metadata,
    key: Option<&[u8; 32]>,
) -> std::io::Result<ManifestEntry> {
    let modified_unix = meta.modified.map_or(0, |s| s.secs.max(0) as u64);
    // Encrypted hashes depend on the key as well, and no app uses them at the moment.
    let stamp = meta.modified.filter(|_| key.is_none());
    if let Some(stamp) = stamp
        && let Some((len, seen, hash)) = hashes().get(path)
        && (*len, *seen) == (meta.len, stamp)
    {
        return Ok(ManifestEntry {
            blob_hash: hash.clone(),
            size: meta.len,
            modified_unix,
        });
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let bytes = fs::read(path)?;
    let entry = build_local_entry(key, &bytes, modified_unix);
    if let Some(stamp) = stamp
        && stamp.secs + SETTLED_SECS < now
        && entry.size == meta.len
    {
        hashes().insert(
            path.to_path_buf(),
            (meta.len, stamp, entry.blob_hash.clone()),
        );
    }
    Ok(entry)
}

/// Reads the workspace `root`.
///
/// # Errors
/// `root` itself cannot be read. Anything inside that cannot be read is skipped.
pub(super) fn scan(
    root: &Path,
    key: Option<&[u8; 32]>,
    summary: &mut SyncSummary,
) -> Result<ScannedWorkspace, String> {
    let mut scanned = ScannedWorkspace::default();
    walk(root, "", key, &mut scanned, summary)
        .map_err(|e| format!("Failed reading {}: {e}", root.display()))?;
    Ok(scanned)
}

fn walk(
    dir: &Path,
    prefix: &str,
    key: Option<&[u8; 32]>,
    out: &mut ScannedWorkspace,
    summary: &mut SyncSummary,
) -> std::io::Result<()> {
    let mut empty = true;
    for entry in fs::read_dir(dir)? {
        // 读不到的文件不能当作不存在，否则会被当成本地删除而从远端移除。
        let path = entry?.path();
        let raw_name = path.file_name().and_then(|n| n.to_str());
        if raw_name.is_some_and(|name| should_ignore_entry(prefix, name)) {
            continue;
        }
        let name: String = match raw_name {
            Some(name) => name.nfc().collect(),
            None => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        };
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        empty = false;
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(_) => {
                out.block(rel, summary);
                continue;
            }
        };
        if meta.is_symlink() {
            out.skipped.insert(rel);
            continue;
        }
        // One name that the other devices refuse would stop the sync of everything.
        if raw_name.is_none() || !is_safe_sync_rel(&rel) {
            out.block(rel, summary);
            continue;
        }
        if meta.cloud_placeholder {
            summary.skipped_placeholders += 1;
            out.skipped.insert(rel);
            continue;
        }
        if meta.is_dir() {
            if walk(&path, &rel, key, out, summary).is_err() {
                out.block(rel, summary);
            }
        } else if meta.is_file() {
            let folded = fold_case(&rel);
            if let Some(first) = out.folded.get(&folded) {
                summary.case_collisions.push(format!("{first} <-> {rel}"));
                out.ambiguous.insert(folded);
                // Two spellings of the same characters: neither of them is the one that was synced.
                if *first == rel {
                    out.files.remove(&rel);
                }
                out.block(rel, summary);
                continue;
            }
            out.folded.insert(folded, rel.clone());
            match entry_of(&path, &meta, key) {
                Ok(entry) => {
                    let abs_path = path;
                    out.files.insert(rel, LocalScanned { abs_path, entry });
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(_) => out.block(rel, summary),
            }
        }
    }
    if empty && keeps_empty_folder(prefix) {
        let mark = LocalScanned {
            abs_path: dir.join(FOLDER_MARK),
            entry: build_local_entry(key, &[], 0),
        };
        out.files.insert(format!("{prefix}/{FOLDER_MARK}"), mark);
    }
    Ok(())
}

fn should_ignore_entry(prefix: &str, name: &str) -> bool {
    if matches!(name, ".git" | ".DS_Store" | "Thumbs.db" | FOLDER_MARK)
        || name.ends_with(".tmp")
        || name.ends_with('~')
    {
        return true;
    }
    // 严格隔离 .dayleaf/cache 与 .dayleaf/locks，不同步本机临时状态或写锁。
    prefix == ".dayleaf" && matches!(name, "cache" | "locks")
}

/// A file on disk compared with what the scan found.
pub(super) enum Current {
    Same(Option<Vec<u8>>),
    Changed,
}

/// Reads the file at `path` and compares it with `scanned`: during a transfer the user may be
/// saving, and what the scan remembers of the file may be wrong.
pub(super) fn read_again(
    key: Option<&[u8; 32]>,
    path: &Path,
    scanned: Option<&LocalScanned>,
) -> std::io::Result<Current> {
    let bytes = match fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let hash = bytes.as_deref().map(|bytes| content_hash(key, bytes));
    if hash.as_deref() == scanned.map(|item| item.entry.blob_hash.as_str()) {
        return Ok(Current::Same(bytes));
    }
    forget_hash(path);
    Ok(Current::Changed)
}
