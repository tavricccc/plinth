//! What a sync does when something goes wrong: the network fails half way, a file is locked, a name
//! does not fit, or one side lost its files.

use std::cell::RefCell;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::super::engine::{
    ManifestEntry, SyncSummary, WorkspaceManifest, baseline_path, sync_with_retries,
};
use super::*;

/// What happens to the next request that matches.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    /// The server is not reached.
    Offline,
    /// The server does what it is asked, but its reply gets lost.
    ReplyLost,
}

/// A server that fails on request.
struct FaultyStore {
    name: String,
    inner: MemoryStore,
    /// Method and start of the key of the requests that fail, and how many are let through before.
    fault: RefCell<Option<(&'static str, &'static str, usize, Fault)>>,
}

impl FaultyStore {
    fn check(&self, method: &str, key: &str) -> Option<Fault> {
        let mut fault = self.fault.borrow_mut();
        let (at, start, left, kind) = fault.as_mut()?;
        if *at != method || !key.starts_with(*start) {
            return None;
        }
        if *left > 0 {
            *left -= 1;
            return None;
        }
        Some(*kind)
    }
}

impl RemoteStore for FaultyStore {
    fn identity(&self) -> String {
        self.name.clone()
    }

    fn get_object(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        match self.check("GET", key) {
            Some(_) => Err("offline".to_owned()),
            None => self.inner.get_object(key),
        }
    }

    fn has_object(&self, key: &str) -> Result<bool, String> {
        Ok(self.inner.get_object(key)?.is_some())
    }

    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String> {
        match self.check("PUT", key) {
            Some(Fault::Offline) => Err("offline".to_owned()),
            Some(Fault::ReplyLost) => {
                self.inner.put_object(key, data, if_match)?;
                Err("offline".to_owned())
            }
            None => self.inner.put_object(key, data, if_match),
        }
    }

    fn delete_object(&self, key: &str) -> Result<(), String> {
        self.inner.delete_object(key)
    }
}

struct Devices {
    dir: PathBuf,
    a: PathBuf,
    b: PathBuf,
    remote: FaultyStore,
}

impl Devices {
    fn new(name: &str) -> Self {
        let dir = temp_dir(name);
        let (a, b) = (dir.join("a"), dir.join("b"));
        for vault in [&a, &b] {
            std::fs::create_dir(vault).unwrap();
        }
        let remote = FaultyStore {
            name: dir.display().to_string(),
            inner: MemoryStore::default(),
            fault: RefCell::new(None),
        };
        Self { dir, a, b, remote }
    }

    fn try_sync(&self, root: &Path) -> (SyncSummary, Result<(), String>) {
        let baseline = baseline_path(root, &root.with_extension("state"), &self.remote.identity());
        let mut summary = SyncSummary::default();
        let result = sync_with_retries(root, &baseline, &self.remote, &options(None), &mut summary);
        (summary, result)
    }

    fn sync(&self, root: &Path) -> SyncSummary {
        let (summary, result) = self.try_sync(root);
        result.unwrap();
        summary
    }

    fn settle(&self) {
        for root in [&self.a, &self.b, &self.a, &self.b] {
            self.sync(root);
        }
        let before = self.remote.get_object("manifest.json").unwrap();
        self.sync(&self.a);
        self.sync(&self.b);
        assert_eq!(self.remote.get_object("manifest.json").unwrap(), before);
    }

    /// Fails the requests with `method` for keys that begin with `key`, after `passed` of them.
    fn fail(&self, method: &'static str, key: &'static str, passed: usize, fault: Fault) {
        *self.remote.fault.borrow_mut() = Some((method, key, passed, fault));
    }

    fn recover(&self) {
        *self.remote.fault.borrow_mut() = None;
    }

    fn manifest(&self) -> WorkspaceManifest {
        let (bytes, _) = self
            .remote
            .inner
            .get_object("manifest.json")
            .unwrap()
            .unwrap();
        WorkspaceManifest::from_json_bytes(&bytes).unwrap()
    }

    /// Adds a file on the server, as a device could that allows more names than this one.
    fn add_remote(&self, rel: &str, text: &str) {
        let mut manifest = self.manifest();
        let blob_hash = sha256_hex(text.as_bytes());
        let key = format!("objects/{blob_hash}.bin");
        self.remote
            .inner
            .put_object(&key, text.as_bytes(), None)
            .unwrap();
        let entry = ManifestEntry {
            blob_hash,
            size: text.len() as u64,
            modified_unix: 1,
        };
        manifest.files.insert(rel.to_owned(), entry);
        self.remote
            .inner
            .put_object("manifest.json", &manifest.to_json_bytes(), None)
            .unwrap();
    }
}

impl Drop for Devices {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

/// All files and folders in `root` as they are spelled on disk.
fn names(root: &Path) -> Vec<String> {
    fn visit(dir: &Path, prefix: &str, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let rel = format!("{prefix}{}", entry.file_name().to_str().unwrap());
            if entry.file_type().unwrap().is_dir() {
                visit(&entry.path(), &format!("{rel}/"), out);
            }
            out.push(rel);
        }
    }
    let mut out = Vec::new();
    visit(root, "", &mut out);
    out.sort();
    out
}

#[test]
fn a_new_letter_case_arrives_as_a_rename() {
    let devices = Devices::new("letter-case");
    let (a, b) = (&devices.a, &devices.b);
    std::fs::create_dir_all(a.join("work/empty")).unwrap();
    std::fs::write(a.join("work/plan.md"), "plan").unwrap();
    std::fs::write(a.join("note.md"), "one\n\ntwo\n").unwrap();
    std::fs::write(a.join("École.md"), "é").unwrap();
    devices.settle();

    std::fs::rename(a.join("note.md"), a.join("Note.md")).unwrap();
    std::fs::rename(a.join("École.md"), a.join("école.md")).unwrap();
    std::fs::rename(a.join("work"), a.join("Work")).unwrap();
    // The edits of both devices survive the new name.
    std::fs::write(a.join("Note.md"), "one A\n\ntwo\n").unwrap();
    std::fs::write(b.join("note.md"), "one\n\ntwo B\n").unwrap();
    devices.sync(a);
    let summary = devices.sync(b);
    assert_eq!((summary.merged, summary.conflicts), (1, 0));
    assert_eq!(summary.deleted_local, 0, "nothing went to the trash");
    devices.settle();
    for root in [a, b] {
        assert_eq!(
            names(root),
            ["Note.md", "Work", "Work/empty", "Work/plan.md", "école.md"]
        );
        assert_eq!(read(root, "Note.md"), "one A\n\ntwo B\n");
    }

    // Renamed here while the other device wrote.
    std::fs::rename(b.join("Note.md"), b.join("NOTE.md")).unwrap();
    std::fs::write(a.join("Note.md"), "new\n").unwrap();
    devices.settle();
    for root in [a, b] {
        assert!(names(root).contains(&"NOTE.md".to_owned()));
        assert_eq!(read(root, "NOTE.md"), "new\n");
    }
}

#[cfg(windows)]
#[test]
fn names_that_windows_cannot_store_stay_on_the_server() {
    let devices = Devices::new("names");
    let (a, b) = (&devices.a, &devices.b);
    std::fs::write(a.join("Taken.md"), "mine").unwrap();
    devices.settle();
    let odd = ["taken.md", "what?.md", "aux.md", "end./n.md", "com1"];
    for rel in odd {
        devices.add_remote(rel, rel);
    }
    std::fs::write(a.join("new.md"), "new").unwrap();
    let summary = devices.sync(a);
    assert_eq!(summary.blocked.len(), odd.len(), "{:?}", summary.blocked);
    devices.settle();
    assert_eq!(read(b, "new.md"), "new", "everything else is synced");
    assert_eq!(read(b, "Taken.md"), "mine");
    assert_eq!(names(b), ["Taken.md", "new.md"]);
    for rel in odd {
        assert!(devices.manifest().files.contains_key(rel), "{rel}");
    }
}

#[cfg(windows)]
#[test]
fn a_locked_file_waits_for_its_turn() {
    use std::os::windows::fs::OpenOptionsExt;
    let devices = Devices::new("locked");
    let (a, b) = (&devices.a, &devices.b);
    for name in ["edited.md", "gone.md", "both.md"] {
        std::fs::write(a.join(name), "old").unwrap();
    }
    devices.settle();
    std::fs::write(a.join("edited.md"), "new").unwrap();
    std::fs::write(a.join("both.md"), "from a").unwrap();
    std::fs::remove_file(a.join("gone.md")).unwrap();
    std::fs::write(a.join("other.md"), "other").unwrap();
    std::fs::write(b.join("both.md"), "from b").unwrap();
    devices.sync(a);

    // Others may read these files, but neither replace nor delete them.
    let locks: Vec<_> = ["edited.md", "gone.md", "both.md"]
        .map(|name| {
            let mut options = std::fs::OpenOptions::new();
            options.read(true).share_mode(1).open(b.join(name)).unwrap()
        })
        .into();
    for _ in 0..2 {
        let summary = devices.sync(b);
        assert_eq!(summary.blocked, ["both.md", "edited.md", "gone.md"]);
        assert_eq!(names(b), ["both.md", "edited.md", "gone.md", "other.md"]);
    }
    drop(locks);
    let summary = devices.sync(b);
    assert!(summary.blocked.is_empty());
    assert_eq!((summary.conflicts, summary.deleted_local), (1, 1));
    assert_eq!(read(b, "edited.md"), "new");

    // Nobody else may even read this one. It is not taken for deleted.
    let mut options = std::fs::OpenOptions::new();
    std::fs::write(b.join("edited.md"), "newer").unwrap();
    let lock = options
        .read(true)
        .share_mode(0)
        .open(b.join("edited.md"))
        .unwrap();
    assert_eq!(devices.sync(b).blocked, ["edited.md"]);
    drop(lock);
    devices.settle();
    assert_eq!(read(a, "edited.md"), "newer");
}

#[test]
fn contents_missing_on_the_server_do_not_hold_up_the_others() {
    let devices = Devices::new("missing-blob");
    let (a, b) = (&devices.a, &devices.b);
    std::fs::write(a.join("lost.md"), "lost").unwrap();
    std::fs::write(a.join("damaged.md"), "damaged").unwrap();
    std::fs::write(a.join("n.md"), "n").unwrap();
    devices.sync(a);
    let key = |text: &str| format!("objects/{}.bin", sha256_hex(text.as_bytes()));
    devices.remote.delete_object(&key("lost")).unwrap();
    (devices.remote.inner)
        .put_object(&key("damaged"), b"dam", None)
        .unwrap();
    assert_eq!(devices.sync(b).blocked, ["damaged.md", "lost.md"]);
    assert_eq!(names(b), ["n.md"]);
    devices.settle();
    assert_eq!(names(a), ["damaged.md", "lost.md", "n.md"]);
}

#[test]
fn an_emptied_folder_is_filled_again_instead_of_emptying_the_server() {
    let devices = Devices::new("emptied");
    let (a, b) = (&devices.a, &devices.b);
    std::fs::create_dir(a.join("f")).unwrap();
    for name in ["f/1.md", "2.md", "3.md"] {
        std::fs::write(a.join(name), name).unwrap();
    }
    devices.settle();
    std::fs::remove_dir_all(a).unwrap();
    std::fs::create_dir(a).unwrap();
    std::fs::write(a.join("today.md"), "written into the new folder").unwrap();
    devices.settle();
    for root in [a, b] {
        assert_eq!(names(root), ["2.md", "3.md", "f", "f/1.md", "today.md"]);
    }
    // Deleting most of the notes is still possible.
    for name in ["f/1.md", "2.md", "today.md"] {
        std::fs::remove_file(b.join(name)).unwrap();
    }
    devices.settle();
    assert_eq!(names(a), ["3.md", "f"]);
}

#[test]
fn an_interrupted_download_is_no_conflict_later() {
    let devices = Devices::new("interrupted");
    let (a, b) = (&devices.a, &devices.b);
    for name in ["1.md", "2.md"] {
        std::fs::write(a.join(name), format!("{name}\n")).unwrap();
    }
    devices.sync(a);
    devices.fail("GET", "objects/", 1, Fault::Offline);
    let (summary, result) = devices.try_sync(b);
    assert!(result.is_err() && summary.local_changed());
    devices.recover();

    std::fs::write(b.join("1.md"), "edited before the next sync\n").unwrap();
    let summary = devices.sync(b);
    assert_eq!((summary.conflicts, summary.uploaded), (0, 1));
    devices.settle();
    assert_eq!(names(a), ["1.md", "2.md"]);
    assert_eq!(read(a, "1.md"), "edited before the next sync\n");
}

#[test]
fn an_upload_whose_reply_was_lost_is_no_conflict_later() {
    let devices = Devices::new("reply-lost");
    let (a, b) = (&devices.a, &devices.b);
    std::fs::write(a.join("n.md"), "one\n").unwrap();
    devices.settle();
    std::fs::write(a.join("n.md"), "two\n").unwrap();
    devices.fail("PUT", "manifest.json", 0, Fault::ReplyLost);
    assert!(devices.try_sync(a).1.is_err());
    devices.recover();
    std::fs::write(a.join("n.md"), "three\n").unwrap();
    assert_eq!(devices.sync(a).conflicts, 0);
    devices.settle();
    for root in [a, b] {
        assert_eq!(names(root), ["n.md"]);
        assert_eq!(read(root, "n.md"), "three\n");
    }
}

#[test]
fn losing_the_network_during_a_merge_leaves_no_second_version() {
    let devices = Devices::new("merge-offline");
    let (a, b) = (&devices.a, &devices.b);
    std::fs::write(a.join("n.md"), "one\n\ntwo\n").unwrap();
    devices.settle();
    std::fs::write(a.join("n.md"), "one A\n\ntwo\n").unwrap();
    std::fs::write(b.join("n.md"), "one\n\ntwo B\n").unwrap();
    devices.sync(a);
    // The new contents arrive, those from before the edits do not.
    devices.fail("GET", "objects/", 1, Fault::Offline);
    assert!(devices.try_sync(b).1.is_err());
    // This time the merge is done, but not uploaded.
    devices.fail("PUT", "manifest.json", 0, Fault::Offline);
    assert!(devices.try_sync(b).1.is_err());
    devices.recover();
    std::fs::write(b.join("n.md"), "one A!\n\ntwo B\n").unwrap();
    devices.settle();
    for root in [a, b] {
        assert_eq!(names(root), ["n.md"]);
        assert_eq!(read(root, "n.md"), "one A!\n\ntwo B\n");
    }
}

#[test]
fn a_file_and_a_folder_of_the_same_name_do_not_reach_the_server() {
    let devices = Devices::new("clash");
    let (a, b) = (&devices.a, &devices.b);
    std::fs::write(a.join("x"), "file").unwrap();
    std::fs::create_dir(b.join("x")).unwrap();
    std::fs::write(b.join("x/n.md"), "in a folder").unwrap();
    std::fs::write(b.join("other.md"), "other").unwrap();
    devices.sync(a);
    let blocked = devices.sync(b).blocked;
    assert_eq!(blocked, ["x", "x/n.md"]);
    assert!(!devices.manifest().files.contains_key("x/n.md"));
    devices.sync(a);
    assert_eq!(names(a), ["other.md", "x"]);

    std::fs::rename(b.join("x"), b.join("y")).unwrap();
    devices.settle();
    for root in [a, b] {
        assert_eq!(names(root), ["other.md", "x", "y", "y/n.md"]);
    }
}

#[test]
fn notes_keep_the_time_of_their_last_edit() {
    let devices = Devices::new("dates");
    let (a, b) = (&devices.a, &devices.b);
    let edited = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let date = |time: SystemTime| {
        std::fs::File::options()
            .write(true)
            .open(a.join("n.md"))
            .unwrap()
            .set_modified(time)
            .unwrap();
    };
    let shown = || {
        std::fs::metadata(b.join("n.md"))
            .unwrap()
            .modified()
            .unwrap()
    };
    std::fs::write(a.join("n.md"), "old").unwrap();
    date(edited);
    devices.settle();
    assert_eq!(shown(), edited);

    // An edit of the same length is noticed, on the device that wrote it and on the other one.
    std::fs::write(a.join("n.md"), "new").unwrap();
    date(edited + Duration::from_secs(60));
    devices.settle();
    assert_eq!(read(b, "n.md"), "new");
    assert_eq!(shown(), edited + Duration::from_secs(60));
}
