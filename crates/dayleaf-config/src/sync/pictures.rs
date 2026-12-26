//! Moves the pictures that no note uses any more to the trash, and back when a note uses them again.
//!
//! Only those in the folder of the app itself, `assets` at the top of the vault. They do not show up
//! among the recently deleted notes: whoever undoes a change, opens an older version or edits on
//! another device gets them back without doing anything.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use dayleaf_backend::fs;
use dayleaf_core::percent;
use unicode_normalization::UnicodeNormalization;

use super::trash::{self, KEEP, PREFIX};

const FOLDER: &str = "assets";
/// Since when each picture is unused, one per line. The cache is not synced.
const UNUSED: &str = ".dayleaf/cache/unused-pictures";
/// Marks the folders in the trash that hold a picture; the apps do not list them.
const MARK: &str = "picture-";
/// How long a picture has to be unused. A note that is being written may not be saved yet.
const GRACE: u64 = 3600;
/// The trash is looked through this often even when nothing changes.
const REST: u64 = 6 * 3600;

const PICTURES: [&str; 14] = [
    "apng", "avif", "bmp", "gif", "heic", "heif", "ico", "jpeg", "jpg", "png", "svg", "tif",
    "tiff", "webp",
];
/// Large files that cannot name a picture.
const NO_TEXT: [&str; 16] = [
    "pdf", "zip", "docx", "xlsx", "pptx", "epub", "mp3", "m4a", "wav", "mp4", "mov", "m4v", "ttf",
    "otf", "woff", "woff2",
];

/// What a sweep did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Swept {
    /// Pictures moved to the trash.
    pub removed: usize,
    /// Pictures moved back.
    pub restored: usize,
}

impl Swept {
    /// Whether there is something to sync and to show again.
    pub fn any(self) -> bool {
        self.removed + self.restored > 0
    }
}

/// The vault of the last sweep, the state it was in, and when there may be something to do again
/// though nothing changed.
static LAST: Mutex<Option<(PathBuf, u64, u64)>> = Mutex::new(None);

/// Sweeps the vault `root`, right after a sync that went well. `open` holds the texts of the open
/// notes, which may not be saved yet.
///
/// # Errors
/// A file cannot be read. It might use a picture, so nothing was moved.
pub fn sweep(root: &Path, open: &[String]) -> io::Result<Swept> {
    let mut found = Found::default();
    walk(root, "", &mut found)?;
    if found.pictures.is_empty() && found.trashed.is_empty() {
        return Ok(Swept::default());
    }
    let mut state = found.state.clone();
    open.hash(&mut state);
    let (state, now) = (state.finish(), trash::now());
    let last = || LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last()
        .as_ref()
        .is_some_and(|(vault, seen, next)| vault == root && *seen == state && now < *next)
    {
        return Ok(Swept::default());
    }
    let (swept, next) = sweep_at(root, open, &found, now)?;
    // What was moved is another state, which the next sweep has to look at.
    *last() = Some((root.to_owned(), state, if swept.any() { 0 } else { next }));
    Ok(swept)
}

/// Files of the vault that matter here.
#[derive(Default)]
struct Found {
    /// Name, path and time of change of each picture.
    pictures: Vec<(String, PathBuf, u64)>,
    /// Those in the trash by the time they came there: time, name, path.
    trashed: Vec<(u64, String, PathBuf)>,
    /// Files that may name a picture, and whether they are in the trash.
    texts: Vec<(PathBuf, bool)>,
    state: DefaultHasher,
}

fn has_extension(name: &str, extensions: &[&str]) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| extensions.iter().any(|e| ext.eq_ignore_ascii_case(e)))
}

/// The time at which `rel` came to the trash, if it is a picture that was moved there by a sweep.
fn trashed_picture(rel: &str) -> Option<u64> {
    let (time, rest) = rel.strip_prefix(PREFIX)?.split_once('-')?;
    let (_, inside) = rest.strip_prefix(MARK)?.split_once('/')?;
    let name = inside.strip_prefix(FOLDER)?.strip_prefix('/')?;
    (!name.contains('/')).then(|| time.parse().ok()).flatten()
}

fn walk(dir: &Path, prefix: &str, found: &mut Found) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        };
        let rel = format!("{prefix}{name}");
        if matches!(rel.as_str(), ".git" | ".dayleaf/cache" | ".dayleaf/locks") {
            continue;
        }
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if meta.is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk(&path, &format!("{rel}/"), found)?;
            continue;
        }
        let modified = meta.modified.map_or((0, 0), |at| (at.secs, at.nanos));
        (&rel, meta.len, modified).hash(&mut found.state);
        if has_extension(&name, &PICTURES) {
            if prefix == "assets/" {
                found.pictures.push((name, path, modified.0.max(0) as u64));
            } else if let Some(time) = trashed_picture(&rel) {
                found.trashed.push((time, name, path));
            }
        } else if !has_extension(&name, &NO_TEXT) {
            // Its text is in the cloud only.
            if meta.cloud_placeholder {
                return Err(io::Error::from(io::ErrorKind::WouldBlock));
            }
            found.texts.push((path, rel.starts_with(PREFIX)));
        }
    }
    Ok(())
}

/// `text` for comparing names, as file systems do that ignore letter case.
fn plain(text: &str) -> String {
    text.nfc().flat_map(char::to_lowercase).collect()
}

/// `text` as it is, and with the ways undone to write a name in a link.
fn readings(text: &str) -> [String; 2] {
    let link = percent::decode_lossy(text)
        .replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace('\\', "");
    [plain(text), plain(&link)]
}

/// Whether one of `texts` has the file name `name`, and not only a longer one that ends like it.
fn is_named(texts: &[String], name: &str) -> bool {
    let name = plain(name);
    texts.iter().any(|text| {
        text.match_indices(&name).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            before.is_none_or(|c| !c.is_alphanumeric() && c != '-' && c != '_')
        })
    })
}

/// Returns as well when the next picture is due.
fn sweep_at(root: &Path, open: &[String], found: &Found, now: u64) -> io::Result<(Swept, u64)> {
    let mut swept = Swept::default();
    let mut live: Vec<String> = open.iter().flat_map(|text| readings(text)).collect();
    let mut deleted = Vec::new();
    for (path, in_trash) in &found.texts {
        let bytes = fs::read(path)?;
        let texts = readings(&String::from_utf8_lossy(&bytes));
        if *in_trash { &mut deleted } else { &mut live }.extend(texts);
    }

    let mut trashed: Vec<_> = found.trashed.iter().collect();
    trashed.sort_by_key(|(time, ..)| std::cmp::Reverse(*time));
    for (time, name, path) in trashed {
        let target = root.join(FOLDER).join(name);
        let restores = is_named(&live, name) && !fs::exists(&target);
        if restores {
            fs::create_dir_all(root.join(FOLDER))?;
            fs::rename_no_replace(path, &target)?;
            swept.restored += 1;
        }
        // <bucket>/assets/<picture>
        if (restores || now.saturating_sub(*time) >= KEEP)
            && let Some(bucket) = path.parent().and_then(Path::parent)
        {
            fs::remove_all(bucket)?;
        }
    }

    let list = root.join(UNUSED);
    let before = fs::read_to_string(&list).unwrap_or_default();
    let known: BTreeMap<&str, u64> = (before.lines())
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(time, name)| Some((name, time.parse().ok()?)))
        .collect();
    let (mut after, mut next) = (String::new(), now + REST);
    for (name, path, modified) in &found.pictures {
        if is_named(&live, name) || is_named(&deleted, name) {
            continue;
        }
        // Another picture may have got the name in the meantime.
        let since = known.get(name.as_str()).copied().unwrap_or(now);
        let due = since.max(*modified) + GRACE;
        if now >= due {
            trash::add_marked(root, path, MARK)?;
            swept.removed += 1;
        } else {
            next = next.min(due);
            after.push_str(&format!("{since} {name}\n"));
        }
    }
    if before != after {
        fs::create_dir_all(list.parent().unwrap_or(root))?;
        fs::write(&list, after)?;
    }
    Ok((swept, next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unused_pictures_leave_and_come_back() {
        let root = std::env::temp_dir().join(format!("dayleaf-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["assets", "日記", ".dayleaf/trash/1-ab"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let names = [
            "a.webp",
            "a b (1).webp",
            "圖.PNG",
            "R&D.webp",
            "deleted.webp",
            "open.webp",
            "unused.webp",
            "見unused.webp",
        ];
        for name in names {
            std::fs::write(root.join("assets").join(name), name).unwrap();
        }
        let note = "![](../assets/a.webp) ![](../assets/a%20b%20%281%29.webp) 100% ![[圖.png]]\n\
                    <img src=\"../assets/R&amp;D.webp\"> ![](../assets/見unused.webp)";
        std::fs::write(root.join("日記/a.md"), note).unwrap();
        std::fs::write(
            root.join(".dayleaf/trash/1-ab/b.md"),
            "![](assets/deleted.webp)",
        )
        .unwrap();
        let open = ["![](assets/open.webp)".to_owned()];
        let now = trash::now();
        let run = |time| {
            let mut found = Found::default();
            walk(&root, "", &mut found).unwrap();
            sweep_at(&root, &open, &found, time).unwrap().0
        };
        let count = |removed, restored| Swept { removed, restored };
        let unused = root.join("assets/unused.webp");

        assert_eq!(run(now), count(0, 0));
        assert_eq!(run(now + GRACE + 5), count(1, 0));
        assert!(!unused.exists());
        assert_eq!(std::fs::read_dir(root.join("assets")).unwrap().count(), 7);
        assert!(trash::items(&root).is_ok_and(|items| items.is_empty()));

        std::fs::write(root.join("c.md"), "![](assets/unused.webp)").unwrap();
        assert_eq!(run(now + GRACE + 6), count(0, 1));
        assert_eq!(std::fs::read(&unused).unwrap(), b"unused.webp");

        // Unused again: a full hour has to pass, and after a month it is gone for good.
        std::fs::remove_file(root.join("c.md")).unwrap();
        assert_eq!(run(now + GRACE + 7), count(0, 0));
        assert_eq!(run(now + 3 * GRACE), count(1, 0));
        assert_eq!(run(now + 3 * GRACE + KEEP), count(0, 0));
        assert_eq!(std::fs::read_dir(root.join(PREFIX)).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}
