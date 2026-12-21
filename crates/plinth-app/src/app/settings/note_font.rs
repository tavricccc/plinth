//! Note typeface resolution for bundled Swei Inter, platform system font, and per-device font
//! files (`docs/windows-redesign-plan.md` §4.2, mirroring `ios/Plinth/Core/Typeface.swift`).

#![allow(
    clippy::disallowed_methods,
    reason = "imported note fonts live in the local application config directory"
)]

use std::path::{Path, PathBuf};

use plinth_render::FontSpec;

/// Stored id for the bundled Swei Inter note font.
pub(crate) const BUILTIN_NOTE_FONT_ID: &str = "";
/// Stored id for the platform system font.
pub(crate) const SYSTEM_NOTE_FONT_ID: &str = "system";

/// Directory storing user-imported font files (local to this machine, never synced).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn imported_fonts_dir() -> Option<PathBuf> {
    plinth_config::files::fonts_dir()
}

/// Locate the bundled Swei Inter regular/bold font files beside the binary or in the repo.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn bundled_swei_inter_paths() -> Vec<PathBuf> {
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
        dirs.push(root.join("ios").join("Plinth").join("Resources"));
    }
    for dir in dirs {
        let regular = dir.join("SweiInter-Regular.ttf");
        if regular.is_file() {
            let mut out = vec![regular];
            let bold = dir.join("SweiInter-Bold.ttf");
            if bold.is_file() {
                out.push(bold);
            }
            return out;
        }
    }
    Vec::new()
}

/// Resolve `config.markdown_note_font` into renderer `FontSpec`s for body & heading text.
///
/// Passing the Regular face (`SweiInter-Regular.ttf`) lets `plinth-render`'s `Face::open_bold`
/// automatically resolve the sibling `SweiInter-Bold.ttf` with zero faux double-bolding.
pub(crate) fn resolve_note_font_specs(configured: Option<&str>) -> Vec<FontSpec> {
    let id = configured.unwrap_or(BUILTIN_NOTE_FONT_ID).trim();
    if id == SYSTEM_NOTE_FONT_ID {
        #[cfg(target_os = "windows")]
        return vec![
            FontSpec::Name("Segoe UI".to_owned()),
            FontSpec::Name("Microsoft JhengHei UI".to_owned()),
        ];
        #[cfg(not(target_os = "windows"))]
        return Vec::new();
    }
    if id.is_empty() || id.eq_ignore_ascii_case("Swei Inter") {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let bundled = bundled_swei_inter_paths();
            if let Some(regular) = bundled.into_iter().next() {
                return vec![FontSpec::Path(regular)];
            }
        }
        return vec![FontSpec::Name("Swei Inter".to_owned())];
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
        #[cfg(target_os = "windows")]
        assert_eq!(sys.len(), 2);
        #[cfg(not(target_os = "windows"))]
        assert!(sys.is_empty());

        let named = resolve_note_font_specs(Some("Noto Serif TC"));
        assert_eq!(named, vec![FontSpec::Name("Noto Serif TC".to_owned())]);

        let builtin = resolve_note_font_specs(Some(BUILTIN_NOTE_FONT_ID));
        assert!(!builtin.is_empty());
    }
}
