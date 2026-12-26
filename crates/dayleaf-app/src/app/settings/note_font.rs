//! Note typeface resolution for the bundled fonts, the platform system font, and per-device font
//! files (mirroring `ios/Dayleaf/Core/Typeface.swift`).

#![allow(
    clippy::disallowed_methods,
    reason = "imported note fonts live in the local application config directory"
)]

use std::path::{Path, PathBuf};

use dayleaf_render::FontSpec;

/// Stored id for the default note font, the bundled `Resource Han Rounded`.
pub(crate) const BUILTIN_NOTE_FONT_ID: &str = "";
/// Stored id for the bundled Swei Inter.
pub(crate) const SWEI_NOTE_FONT_ID: &str = "Swei Inter";
/// Stored id for the platform system font.
pub(crate) const SYSTEM_NOTE_FONT_ID: &str = "system";

/// Directory storing user-imported font files (local to this machine, never synced).
pub(crate) fn imported_fonts_dir() -> Option<PathBuf> {
    dayleaf_config::files::fonts_dir()
}

/// Locate the bundled font file `name` beside the binary or in the repo.
fn bundled_font(name: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        dirs.push(dir.join("fonts"));
        dirs.push(dir.join("assets").join("fonts"));
    }
    if let Some(cfg) = imported_fonts_dir() {
        dirs.push(cfg);
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    dirs.push(manifest.join("assets").join("fonts"));
    if let Some(root) = manifest.parent().and_then(Path::parent) {
        dirs.push(root.join("release").join("windows").join("fonts"));
        dirs.push(root.join("ios").join("Dayleaf").join("Resources"));
    }
    dirs.into_iter()
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

/// The bundled fonts for Typst documents: those of the official app, and the app's own for Chinese.
pub(crate) fn typst_fonts() -> Vec<PathBuf> {
    const FILES: [&str; 14] = [
        "LibertinusSerif-Regular.otf",
        "LibertinusSerif-Italic.otf",
        "LibertinusSerif-Semibold.otf",
        "LibertinusSerif-SemiboldItalic.otf",
        "LibertinusSerif-Bold.otf",
        "LibertinusSerif-BoldItalic.otf",
        "NewCMMath-Book.otf",
        "NewCMMath-Bold.otf",
        "DejaVuSansMono.ttf",
        "DejaVuSansMono-Oblique.ttf",
        "DejaVuSansMono-Bold.ttf",
        "DejaVuSansMono-BoldOblique.ttf",
        "ResourceHanRoundedTW-Regular.ttf",
        "ResourceHanRoundedTW-Bold.ttf",
    ];
    FILES.into_iter().filter_map(bundled_font).collect()
}

/// Resolve `config.markdown_note_font` into renderer `FontSpec`s for body & heading text.
///
/// Passing the regular face lets `dayleaf-render`'s `Face::open_bold` find the bold face of the
/// same family beside it, so that nothing is made bold twice.
pub(crate) fn resolve_note_font_specs(configured: Option<&str>) -> Vec<FontSpec> {
    let id = configured.unwrap_or(BUILTIN_NOTE_FONT_ID).trim();
    if id == SYSTEM_NOTE_FONT_ID {
        return vec![
            FontSpec::Name("Segoe UI".to_owned()),
            FontSpec::Name("Microsoft JhengHei UI".to_owned()),
        ];
    }
    let bundled = if id == BUILTIN_NOTE_FONT_ID {
        Some((
            "ResourceHanRoundedTW-Regular.ttf",
            "Resource Han Rounded TW",
        ))
    } else if id.eq_ignore_ascii_case(SWEI_NOTE_FONT_ID) {
        Some(("SweiInter-Regular.ttf", SWEI_NOTE_FONT_ID))
    } else {
        None
    };
    if let Some((file, family)) = bundled {
        if let Some(path) = bundled_font(file) {
            return vec![FontSpec::Path(path)];
        }
        return vec![FontSpec::Name(family.to_owned())];
    }
    let path = Path::new(id);
    if path.is_file() {
        return vec![FontSpec::Path(path.to_path_buf())];
    }
    vec![FontSpec::Name(id.to_owned())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_builtin_system_and_named_note_fonts() {
        let sys = resolve_note_font_specs(Some(SYSTEM_NOTE_FONT_ID));
        assert_eq!(sys.len(), 2);

        let named = resolve_note_font_specs(Some("Noto Serif TC"));
        assert_eq!(named, vec![FontSpec::Name("Noto Serif TC".to_owned())]);

        for (id, file) in [
            (BUILTIN_NOTE_FONT_ID, "ResourceHanRoundedTW-Regular.ttf"),
            (SWEI_NOTE_FONT_ID, "SweiInter-Regular.ttf"),
        ] {
            let specs = resolve_note_font_specs(Some(id));
            assert!(matches!(&specs[..], [FontSpec::Path(path)] if path.ends_with(file)));
        }
    }
}
