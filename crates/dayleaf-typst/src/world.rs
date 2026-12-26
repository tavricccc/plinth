//! What a document can see: its own text, the files beside it, fonts and the date.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use typst::diag::{FileError, FileResult, PackageError};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_ide::IdeWorld;

use crate::fonts::{Fonts, Selection, lock};

/// Where a document lies, and which files it may read.
#[derive(Debug, Clone, Default)]
pub struct Place {
    /// The folder that paths starting with `/` begin at. Nothing outside of it is read; without one, no
    /// file is read at all.
    pub root: Option<PathBuf>,
    /// The file of the document, inside `root`. Other paths are relative to it.
    pub file: Option<PathBuf>,
}

/// The text of the error for a package, by which it is recognised again.
pub(crate) const PACKAGE: &str = "dayleaf-no-packages";

/// A file that was read, or could not be.
struct Slot {
    path: Option<PathBuf>,
    /// Time and size when it was read; `None` if it is not there.
    stamp: Option<(SystemTime, u64)>,
    /// Whether it was compared with the disk in this run.
    fresh: bool,
    bytes: FileResult<Bytes>,
    source: Option<FileResult<Source>>,
}

/// The world of one document, kept from run to run.
pub(crate) struct Desk {
    library: LazyHash<Library>,
    pub(crate) fonts: Selection,
    book: LazyHash<FontBook>,
    pub(crate) source: Source,
    root: Option<PathBuf>,
    /// The root with links followed: what a path leads to in the end is compared with it.
    real_root: Option<PathBuf>,
    files: Mutex<HashMap<FileId, Slot>>,
    now: SystemTime,
    /// Minutes that the local time is ahead of UTC.
    pub(crate) offset: i32,
}

/// Where `path` is when all links are followed. Only compared with other real paths, never shown.
#[allow(
    clippy::disallowed_methods,
    reason = "this crate has no part of the app, and both sides have the same form"
)]
fn real(path: &Path) -> std::io::Result<PathBuf> {
    path.canonicalize()
}

impl Desk {
    pub(crate) fn new(fonts: Arc<Fonts>, place: &Place) -> Self {
        let real_root = place.root.as_deref().and_then(|p| real(p).ok());
        let inside = |path: &Path| {
            let root = place.root.as_deref()?;
            VirtualPath::virtualize(root, path).ok()
        };
        let path = (place.file.as_deref().and_then(inside))
            .unwrap_or_else(|| VirtualPath::new("main.typ").expect("a plain name is a valid path"));
        let id = RootedPath::new(VirtualRoot::Project, path).intern();
        let fonts = Selection::new(fonts);
        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(fonts.book()),
            fonts,
            source: Source::new(id, String::new()),
            root: place.root.clone(),
            real_root,
            files: Mutex::default(),
            now: SystemTime::now(),
            offset: 0,
        }
    }

    pub(crate) fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Prepares for a run: the time is read again, and every file is compared with the disk when the
    /// document asks for it.
    pub(crate) fn start(&mut self) {
        self.now = SystemTime::now();
        for slot in lock(&self.files).values_mut() {
            slot.fresh = false;
        }
    }

    /// Forgets the files the last run did not ask for.
    pub(crate) fn finish(&mut self) {
        lock(&self.files).retain(|_, slot| slot.fresh);
    }

    /// Builds the font book again after fonts were added.
    pub(crate) fn fonts_changed(&mut self) {
        self.book = LazyHash::new(self.fonts.book());
    }

    /// The files the document asked for, found or not.
    pub(crate) fn files(&self) -> Vec<PathBuf> {
        let files = lock(&self.files);
        files
            .values()
            .filter_map(|slot| slot.path.clone())
            .collect()
    }

    /// Calls `read` with the slot of `id`, which is up to date.
    fn slot<T>(&self, id: FileId, read: impl FnOnce(&mut Slot) -> T) -> T {
        let mut files = lock(&self.files);
        let slot = files.entry(id).or_insert_with(|| Slot {
            path: self.path(id).ok(),
            stamp: None,
            fresh: false,
            bytes: Err(FileError::AccessDenied),
            source: None,
        });
        if !slot.fresh {
            let first = slot.source.is_none() && slot.stamp.is_none();
            let stamp = slot.path.as_deref().and_then(stamp);
            if first || stamp != slot.stamp {
                (slot.stamp, slot.source) = (stamp, None);
                slot.bytes = self.read(id);
            }
            slot.fresh = true;
        }
        read(slot)
    }

    /// The place of `id` on the disk, before links are followed.
    fn path(&self, id: FileId) -> FileResult<PathBuf> {
        match id.root() {
            VirtualRoot::Package(_) => Err(FileError::Package(PackageError::Other(Some(
                PACKAGE.into(),
            )))),
            VirtualRoot::Project => {
                let root = self.root.as_deref().ok_or(FileError::AccessDenied)?;
                Ok(id.vpath().realize(root)?)
            }
        }
    }

    fn read(&self, id: FileId) -> FileResult<Bytes> {
        let path = self.path(id)?;
        let shown = Path::new(id.vpath().get_without_slash());
        let fail = |e| FileError::from_io(e, shown);
        // A link may lead out of the root, and a name such as `CON` is a device.
        let real = real(&path).map_err(fail)?;
        let inside = |root: &PathBuf| real.starts_with(root);
        if !self.real_root.as_ref().is_some_and(inside) {
            return Err(FileError::AccessDenied);
        }
        if real.is_dir() {
            return Err(FileError::IsDirectory);
        }
        fs::read(&real).map(Bytes::new).map_err(fail)
    }
}

/// When the file at `path` was changed, and its size.
fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

impl World for Desk {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            return Ok(self.source.clone());
        }
        self.slot(id, |slot| {
            if slot.source.is_none() {
                let source = slot.bytes.clone().and_then(|bytes| {
                    let text = std::str::from_utf8(&bytes)?;
                    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
                    Ok(Source::new(id, text.to_owned()))
                });
                slot.source = Some(source);
            }
            slot.source.clone().unwrap_or(Err(FileError::NotSource))
        })
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.source.id() {
            return Ok(Bytes::from_string(self.source.clone()));
        }
        self.slot(id, |slot| slot.bytes.clone())
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let offset = match offset {
            Some(offset) => offset.seconds() as i64,
            None => i64::from(self.offset) * 60,
        };
        let now = self.now.duration_since(SystemTime::UNIX_EPOCH).ok()?;
        let days = (i64::try_from(now.as_secs()).ok()? + offset).div_euclid(86_400);
        let (year, month, day) = civil(days);
        Datetime::from_ymd(year, month, day)
    }
}

impl IdeWorld for Desk {
    fn upcast(&self) -> &dyn World {
        self
    }
}

/// The same world with an older text of the document: the places in a finished document belong to the
/// text it was made from.
pub(crate) struct Earlier<'a> {
    pub(crate) desk: &'a Desk,
    pub(crate) source: &'a Source,
}

impl World for Earlier<'_> {
    fn library(&self) -> &LazyHash<Library> {
        self.desk.library()
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.desk.book()
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            return Ok(self.source.clone());
        }
        self.desk.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.desk.file(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.desk.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        self.desk.today(offset)
    }
}

impl IdeWorld for Earlier<'_> {
    fn upcast(&self) -> &dyn World {
        self
    }
}

/// The date `days` days after 1970-01-01 (year, month, day), after Howard Hinnant's `civil_from_days`.
fn civil(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    ((yoe + era * 400 + i64::from(month <= 2)) as i32, month, day)
}

#[cfg(test)]
mod tests {
    #[test]
    fn days_become_dates() {
        for (days, date) in [
            (0, (1970, 1, 1)),
            (-1, (1969, 12, 31)),
            (11_016, (2000, 2, 29)),
            (20_809, (2026, 12, 22)),
        ] {
            assert_eq!(super::civil(days), date);
        }
    }
}
