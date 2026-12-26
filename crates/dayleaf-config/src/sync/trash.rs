//! Vault-relative recycle bin shared with iOS Trash.swift.
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dayleaf_backend::fs;

pub(super) const PREFIX: &str = ".dayleaf/trash/";
pub(super) const KEEP: u64 = 30 * 86400;

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// One deleted note or folder. The original relative path is preserved inside the bucket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    bucket: PathBuf,
    /// Original vault-relative path.
    pub relative: PathBuf,
    /// Deletion time in Unix seconds.
    pub deleted: u64,
    folder: bool,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid recently deleted item")
}

fn safe_path(base: &Path, relative: &Path) -> io::Result<PathBuf> {
    let mut path = base.to_owned();
    for part in relative.components() {
        let std::path::Component::Normal(name) = part else {
            return Err(invalid());
        };
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_symlink() => return Err(invalid()),
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(path)
}

/// Move a vault entry into its own timestamped bucket.
///
/// # Errors
/// Rejects paths outside the vault and propagates filesystem errors.
pub fn add(root: &Path, path: &Path) -> io::Result<()> {
    add_marked(root, path, "")
}

/// As [`add`], with `mark` in the name of the bucket. [`items`] skips those with one.
pub(super) fn add_marked(root: &Path, path: &Path, mark: &str) -> io::Result<()> {
    let rel = path.strip_prefix(root).map_err(|_| invalid())?;
    if rel.as_os_str().is_empty() || rel.starts_with(".dayleaf") {
        return Err(invalid());
    }
    safe_path(root, rel)?;
    let bin = safe_path(root, Path::new(PREFIX))?;
    fs::create_dir_all(&bin)?;
    let mut id = [0u8; 16];
    getrandom::getrandom(&mut id).map_err(|_| invalid())?;
    let bucket = bin.join(format!("{}-{mark}{}", now(), super::e2ee::hex_encode(&id)));
    fs::create_dir(&bucket)?;
    let dest = bucket.join(rel);
    fs::create_dir_all(dest.parent().ok_or_else(invalid)?)?;
    if fs::is_dir(path) {
        fs::create_new(
            bucket.join(".folder"),
            rel.to_str()
                .ok_or_else(invalid)?
                .replace('\\', "/")
                .as_bytes(),
        )?;
    }
    if let Err(error) = fs::rename(path, &dest) {
        fs::remove_all(&bucket)?;
        return Err(error);
    }
    Ok(())
}

/// List recently deleted entries, newest first, expiring items after thirty days.
///
/// # Errors
/// Propagates directory and permission errors.
pub fn items(root: &Path) -> io::Result<Vec<Item>> {
    let bin = safe_path(root, Path::new(PREFIX))?;
    if !fs::is_dir(&bin) {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(&bin)? {
        let bucket = entry?.path();
        let Some((stamp, id)) = bucket
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|s| s.split_once('-'))
        else {
            continue;
        };
        let Ok(deleted) = stamp.parse::<u64>() else {
            continue;
        };
        if id.len() < 32
            || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
            || !fs::is_dir(&bucket)
            || fs::symlink_metadata(&bucket)?.is_symlink()
        {
            continue;
        }
        if now().saturating_sub(deleted) >= KEEP {
            fs::remove_all(&bucket)?;
            continue;
        }
        let mark = safe_path(&bucket, Path::new(".folder"))?;
        let folder = fs::is_file(&mark);
        let relative = if folder {
            let rel = fs::read_to_string(&mark)?;
            if rel.is_empty() || rel.contains([':', '\\']) || rel.starts_with('.') {
                continue;
            }
            let rel = PathBuf::from(rel);
            if safe_path(&bucket, &rel).is_err() {
                continue;
            }
            rel
        } else {
            let mut path = bucket.clone();
            while fs::is_dir(&path) {
                let mut children = fs::read_dir(&path)?;
                let Some(child) = children.next() else { break };
                if children.next().is_some() {
                    break;
                }
                path = child?.path();
                if fs::symlink_metadata(&path)?.is_symlink() {
                    return Err(invalid());
                }
            }
            if !fs::is_file(&path) {
                continue;
            }
            path.strip_prefix(&bucket)
                .map_err(|_| invalid())?
                .to_owned()
        };
        items.push(Item {
            bucket,
            relative,
            deleted,
            folder,
        });
    }
    items.sort_by_key(|item| std::cmp::Reverse(item.deleted));
    Ok(items)
}

impl Item {
    /// Restore without replacing an existing note, or permanently remove a confirmed item.
    ///
    /// # Errors
    /// Returns an error if the workspace changed or a path cannot be moved.
    pub fn finish(&self, root: &Path, permanent: bool) -> io::Result<()> {
        let bin = safe_path(root, Path::new(PREFIX))?;
        if self.bucket.parent() != Some(bin.as_path())
            || fs::symlink_metadata(&self.bucket)?.is_symlink()
        {
            return Err(invalid());
        }
        if !permanent {
            let src = safe_path(&self.bucket, &self.relative)?;
            let original = safe_path(root, &self.relative)?;
            if self.relative.starts_with(".dayleaf") {
                return Err(invalid());
            }
            let parent = original.parent().ok_or_else(invalid)?;
            fs::create_dir_all(parent)?;
            let mut dest = original.clone();
            let mut n = 2;
            while fs::symlink_metadata(&dest).is_ok() {
                let stem = if self.folder {
                    original.file_name()
                } else {
                    original.file_stem()
                }
                .ok_or_else(invalid)?;
                let mut name = format!("{} {n}", stem.to_string_lossy());
                if !self.folder
                    && let Some(ext) = original.extension()
                {
                    name.push('.');
                    name.push_str(&ext.to_string_lossy());
                }
                dest = parent.join(name);
                n += 1;
            }
            if self.folder && !fs::exists(&src) && fs::is_file(self.bucket.join(".folder")) {
                fs::create_dir(&dest)?;
            } else {
                fs::rename_no_replace(src, dest)?;
            }
        }
        fs::remove_all(&self.bucket)
    }
}
