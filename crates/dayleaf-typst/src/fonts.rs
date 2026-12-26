//! The fonts a document can use.
//!
//! The host names the files of the bundled fonts. They come first and look the same everywhere. The
//! fonts of the system are read only once a document asks for one of them, or has a character that no
//! bundled font has, because reading them all takes a while.

use std::collections::BTreeSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use typst::foundations::Bytes;
use typst::text::{Coverage, Font, FontBook, FontInfo, FontVariant};

/// One face: where it is and what it can do. The face itself is opened when text is set in it.
#[derive(Debug)]
struct Slot {
    path: Arc<Path>,
    index: u32,
    info: FontInfo,
    font: OnceLock<Option<Font>>,
}

impl Slot {
    fn font(&self) -> Option<Font> {
        self.font
            .get_or_init(|| Font::new(map(&self.path)?, self.index))
            .clone()
    }
}

/// The bundled fonts, and the fonts of the system once they are needed. Shared by all documents.
#[derive(Debug)]
pub struct Fonts {
    bundled: Vec<Arc<Slot>>,
    system: OnceLock<System>,
    /// Folders that are searched instead of those of the system.
    folders: Option<Vec<PathBuf>>,
}

#[derive(Debug)]
struct System {
    slots: Vec<Arc<Slot>>,
    book: FontBook,
}

impl Fonts {
    /// The fonts in `files`, in this order; files that cannot be read are left out.
    #[must_use]
    pub fn new(files: &[PathBuf]) -> Self {
        Self {
            bundled: files.iter().flat_map(|path| slots(path)).collect(),
            system: OnceLock::new(),
            folders: None,
        }
    }

    /// Looks for further fonts in `folders` only, not in the folders of the system.
    #[must_use]
    pub fn with_folders(mut self, folders: Vec<PathBuf>) -> Self {
        self.folders = Some(folders);
        self
    }

    /// Leaves out the bundled faces of `family`: a file may have one that is only for the interface of
    /// the app.
    #[must_use]
    pub fn without(mut self, family: &str) -> Self {
        self.bundled.retain(|slot| slot.info.family != family);
        self
    }

    /// Whether the fonts of the system have been read.
    #[must_use]
    pub fn system_read(&self) -> bool {
        self.system.get().is_some()
    }

    fn system(&self) -> &System {
        self.system.get_or_init(|| {
            let mut database = fontdb::Database::new();
            if let Some(folders) = &self.folders {
                for folder in folders {
                    database.load_fonts_dir(folder);
                }
            } else {
                database.load_system_fonts();
                #[cfg(target_os = "ios")]
                database.load_fonts_dir("/System/Library/Fonts");
            }
            let files: BTreeSet<PathBuf> = database
                .faces()
                .filter_map(|face| match &face.source {
                    fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => {
                        Some(path.clone())
                    }
                    fontdb::Source::Binary(_) => None,
                })
                .collect();
            let slots: Vec<_> = files.iter().flat_map(|path| slots(path)).collect();
            let book = FontBook::from_infos(slots.iter().map(|slot| slot.info.clone()));
            System { slots, book }
        })
    }
}

/// The faces in the file at `path`.
fn slots(path: &Path) -> Vec<Arc<Slot>> {
    let Some(data) = map(path) else {
        return Vec::new();
    };
    let shared: Arc<Path> = path.into();
    FontInfo::iter(&data)
        .enumerate()
        .map(|(index, info)| {
            Arc::new(Slot {
                path: Arc::clone(&shared),
                index: u32::try_from(index).unwrap_or(u32::MAX),
                info,
                font: OnceLock::new(),
            })
        })
        .collect()
}

/// Maps the file at `path` into memory: only the parts that are used are read.
fn map(path: &Path) -> Option<Bytes> {
    let file = File::open(path).ok()?;
    // SAFETY: the file is only read. Font files are replaced by an installer, not written to in place.
    #[allow(unsafe_code)]
    let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
    Some(Bytes::new(map))
}

/// The fonts that one document sees: the bundled ones, and those of the system it has asked for.
///
/// A font of the system never replaces a bundled one: it is only used where the document names it, or
/// for the characters that no bundled font has. Chinese text without a font of its own therefore stays
/// in the font of the app, whatever else is installed.
#[derive(Debug)]
pub(crate) struct Selection {
    fonts: Arc<Fonts>,
    /// Fonts of the system in use, with the characters they stand in for.
    added: Vec<(Arc<Slot>, BTreeSet<u32>)>,
    /// Names and characters that were looked up already.
    names: BTreeSet<String>,
    chars: BTreeSet<char>,
}

impl Selection {
    pub(crate) fn new(fonts: Arc<Fonts>) -> Self {
        Self {
            fonts,
            added: Vec::new(),
            names: BTreeSet::new(),
            chars: BTreeSet::new(),
        }
    }

    pub(crate) fn book(&self) -> FontBook {
        let added = self.added.iter().map(|(slot, chars)| FontInfo {
            coverage: Coverage::from_vec(chars.iter().copied().collect()),
            ..slot.info.clone()
        });
        FontBook::from_infos(
            (self.fonts.bundled.iter())
                .map(|slot| slot.info.clone())
                .chain(added),
        )
    }

    pub(crate) fn font(&self, index: usize) -> Option<Font> {
        let bundled = self.fonts.bundled.len();
        match self.fonts.bundled.get(index) {
            Some(slot) => slot.font(),
            None => self.added.get(index.checked_sub(bundled)?)?.0.font(),
        }
    }

    /// Adds the fonts of the system called `name`; returns whether there are any that are new.
    pub(crate) fn add_family(&mut self, name: &str) -> bool {
        let name = name.to_lowercase();
        if !self.names.insert(name.clone()) {
            return false;
        }
        let fonts = Arc::clone(&self.fonts);
        let system = fonts.system();
        let before = self.added.len();
        for index in system.book.select_family(&name) {
            self.add(&system.slots[index]);
        }
        self.added.len() > before
    }

    /// Finds a font of the system for `c`, which is missing in text set in a font like `like`; returns
    /// whether there is one.
    pub(crate) fn add_char(&mut self, c: char, like: &FontInfo, variant: FontVariant) -> bool {
        if !self.chars.insert(c) {
            return false;
        }
        let fonts = Arc::clone(&self.fonts);
        let system = fonts.system();
        let text = c.encode_utf8(&mut [0; 4]).to_owned();
        let Some(index) = system.book.select_fallback(Some(like), variant, &text) else {
            return false;
        };
        let at = self.add(&system.slots[index]);
        self.added[at].1.insert(c.into())
    }

    fn add(&mut self, slot: &Arc<Slot>) -> usize {
        let known = self.added.iter().position(|(s, _)| Arc::ptr_eq(s, slot));
        known.unwrap_or_else(|| {
            self.added.push((Arc::clone(slot), BTreeSet::new()));
            self.added.len() - 1
        })
    }
}

/// Every part of this crate that waits for a lock only guards a cache, so a panic elsewhere does not
/// make its content wrong.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
