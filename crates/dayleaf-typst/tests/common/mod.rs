//! What the tests share: the bundled fonts, and a folder of their own.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use dayleaf_typst::{Engine, Fonts, Place};

/// The files of the bundled fonts.
pub fn files() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../release/windows/fonts");
    let mut files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "otf" || e == "ttf"))
        .collect();
    files.sort();
    files
}

/// The bundled fonts, and none of the system.
pub fn fonts() -> Arc<Fonts> {
    Arc::new(Fonts::new(&files()).with_folders(Vec::new()))
}

/// A folder that is deleted at the end of the test.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("dayleaf-typst-{name}-{}-{count}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn write(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }

    /// The document `name` in this folder, which is the root.
    pub fn open(&self, name: &str) -> Engine {
        let place = Place {
            root: Some(self.0.clone()),
            file: Some(self.0.join(name)),
        };
        Engine::new(fonts(), &place)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
