//! Notes that were changed in the same place on two devices. Sync keeps the second version next to
//! the note, as `name.sync-conflict-<seconds>.md`, until the user picks one.

use std::io;
use std::path::{Path, PathBuf};

use dayleaf_backend::fs;

use super::trash;

const MARK: &str = ".sync-conflict-";

/// A note and its second version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Versions {
    /// The note under its own name.
    pub note: PathBuf,
    /// The other version.
    pub copy: PathBuf,
}

/// Stem and extension of the file name of `path`.
fn parts(path: &Path) -> Option<(&str, &str)> {
    let stem = path.file_stem()?.to_str()?;
    Some((stem, path.extension().map_or(Some(""), |ext| ext.to_str())?))
}

fn file_name(stem: &str, ext: &str) -> String {
    if ext.is_empty() {
        stem.to_owned()
    } else {
        format!("{stem}.{ext}")
    }
}

/// Whether the name of `path` is that of a second version.
pub fn is_copy(path: &Path) -> bool {
    parts(path).is_some_and(|(stem, _)| stem.contains(MARK))
}

/// Finds the pair that `path` belongs to, whichever of the two it is. With several copies the
/// oldest comes first. Reads the folder of `path`.
pub fn find(path: &Path) -> Option<Versions> {
    let (stem, ext) = parts(path)?;
    if let Some((original, _)) = stem.split_once(MARK) {
        let note = path.with_file_name(file_name(original, ext));
        return fs::is_file(&note).then(|| Versions {
            note,
            copy: path.to_owned(),
        });
    }
    let copy = fs::read_dir(path.parent()?)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|other| {
            parts(other).is_some_and(|(other_stem, other_ext)| {
                let copy_of = other_stem.split_once(MARK).map(|(original, _)| original);
                copy_of == Some(stem) && other_ext == ext
            })
        })
        .min()?;
    Some(Versions {
        note: path.to_owned(),
        copy,
    })
}

impl Versions {
    /// A name for the copy, derived from the note: `<stem><middle><n>.<ext>` that is not taken.
    fn free_path(&self, middle: &str, first: u64) -> io::Result<PathBuf> {
        let (stem, ext) = parts(&self.note).ok_or(io::ErrorKind::InvalidInput)?;
        (first..first + 1000)
            .map(|n| (self.note).with_file_name(file_name(&format!("{stem}{middle}{n}"), ext)))
            .find(|path| fs::symlink_metadata(path).is_err())
            .ok_or_else(|| io::ErrorKind::AlreadyExists.into())
    }

    /// Keeps the note and moves the other version to Recently Deleted of the vault `root`.
    ///
    /// # Errors
    /// Propagates filesystem errors.
    pub fn keep_note(&self, root: &Path) -> io::Result<()> {
        trash::add(root, &self.copy)
    }

    /// Puts the other version in the place of the note, whose text goes to Recently Deleted. It
    /// goes there as a copy, so that the history of the note stays with the note.
    ///
    /// # Errors
    /// Propagates filesystem errors. Both versions still exist then.
    pub fn use_copy(&self, root: &Path) -> io::Result<()> {
        let old = self.free_path(MARK, trash::now())?;
        fs::create_new(&old, &fs::read(&self.note)?)?;
        fs::rename(&self.copy, &self.note)?;
        trash::add(root, &old)
    }

    /// Makes the other version a note of its own and returns its path.
    ///
    /// # Errors
    /// Propagates filesystem errors.
    pub fn keep_both(&self) -> io::Result<PathBuf> {
        let path = self.free_path(" ", 2)?;
        fs::rename_no_replace(&self.copy, &path)?;
        Ok(path)
    }
}
