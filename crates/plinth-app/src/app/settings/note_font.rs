//! Note typeface selection, bundled Swei Inter lookup, and per-device imported font files
//! (`docs/windows-redesign-plan.md` §4.2, mirroring `ios/Plinth/Core/Typeface.swift`).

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

/// One selectable note typeface entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NoteTypeface {
    /// Stored identifier (`""` = Swei Inter, `"system"` = system, otherwise family name).
    pub id: String,
    /// Display name shown in the picker.
    pub name: String,
    /// Whether this typeface supports Traditional Chinese characters.
    pub is_chinese: bool,
    /// Whether this typeface was imported by the user into `<config>/fonts/`.
    pub imported: bool,
}

impl NoteTypeface {
    pub(crate) fn builtin() -> Self {
        Self {
            id: BUILTIN_NOTE_FONT_ID.to_owned(),
            name: "Swei Inter".to_owned(),
            is_chinese: true,
            imported: false,
        }
    }

    pub(crate) fn system() -> Self {
        Self {
            id: SYSTEM_NOTE_FONT_ID.to_owned(),
            name: "系統字體".to_owned(),
            is_chinese: true,
            imported: false,
        }
    }
}

/// Directory storing user-imported font files (local to this machine, never synced).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn imported_fonts_dir() -> Option<PathBuf> {
    plinth_config::files::fonts_dir()
}

/// Supported font extensions for user-imported note fonts.
pub(crate) fn is_supported_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case("ttf")
                || ext.eq_ignore_ascii_case("otf")
                || ext.eq_ignore_ascii_case("ttc")
        })
}

/// Locate the bundled Swei Inter regular font file if present beside the binary or in the repo.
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
    // Development workspace fallback so local builds immediately pick up Swei Inter.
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

/// List user-imported font files in `<config>/fonts/`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn list_imported_font_files() -> Vec<PathBuf> {
    let Some(dir) = imported_fonts_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_supported_font_file(p))
        .collect();
    files.sort();
    files
}

/// Copy a font file into `<config>/fonts/` and return the imported typeface entry.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn import_font_file(source: &Path) -> Result<NoteTypeface, String> {
    if !source.is_file() || !is_supported_font_file(source) {
        return Err("只支援 .ttf、.otf 或 .ttc 字體檔".to_owned());
    }
    let dir = imported_fonts_dir().ok_or_else(|| "無法取得設定資料夾".to_owned())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file_name = source
        .file_name()
        .ok_or_else(|| "無效的字體檔名".to_owned())?;
    let dest = dir.join(file_name);
    std::fs::copy(source, &dest).map_err(|e| e.to_string())?;
    let stem = dest
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("自訂字體")
        .to_owned();
    Ok(NoteTypeface {
        id: dest.to_string_lossy().into_owned(),
        name: stem,
        is_chinese: true,
        imported: true,
    })
}

/// Remove a user-imported font file from `<config>/fonts/`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn remove_imported_font(id: &str) -> Result<(), String> {
    let path = Path::new(id);
    let Some(dir) = imported_fonts_dir() else {
        return Ok(());
    };
    if path.starts_with(&dir) && path.is_file() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Partition installed device fonts into Chinese and Latin-only note typeface lists.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn partition_installed_fonts(
    installed: &[plinth_render::FontFamily],
) -> (Vec<NoteTypeface>, Vec<NoteTypeface>) {
    let mut chinese = Vec::new();
    let mut latin = Vec::new();
    for f in installed {
        if f.name.starts_with('.') || f.name.eq_ignore_ascii_case("Swei Inter") {
            continue;
        }
        let display = f
            .localized_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(f.name.as_str())
            .to_owned();
        let entry = NoteTypeface {
            id: f.name.clone(),
            name: display,
            is_chinese: f.cjk,
            imported: false,
        };
        if f.cjk {
            chinese.push(entry);
        } else if f.latin {
            latin.push(entry);
        }
    }
    (chinese, latin)
}

/// Resolve `config.markdown_note_font` into renderer `FontSpec`s for body & heading text.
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
