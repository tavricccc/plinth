#![allow(
    clippy::disallowed_methods,
    reason = "Imported fonts are local files outside the workspace backend."
)]
//! Local font files managed by the appearance settings page.
use crate::app::App;
#[cfg(windows)]
use {crate::layout::Setting, plinth_i18n::t, std::path::Path};

impl App {
    pub(in crate::app) fn import_font(&mut self) {
        #[cfg(windows)]
        if let Some(path) = rfd::FileDialog::new()
            .set_title(t!("settings-font-add-file"))
            .add_filter("OpenType / TrueType", &["ttf", "otf", "ttc", "otc"])
            .pick_file()
        {
            let result = self.import_font_file(&path);
            self.font_file_result(result);
        }
    }

    #[cfg(windows)]
    pub(in crate::app) fn import_font_file(&mut self, path: &Path) -> Result<(), String> {
        use std::fs;
        let invalid = || t!("settings-font-invalid-file").to_owned();
        let families = plinth_render::font_file_families(path);
        if families.is_empty() {
            return Err(invalid());
        }
        let dir = plinth_config::files::fonts_dir().ok_or_else(invalid)?;
        let dest = dir.join(path.file_name().ok_or_else(invalid)?);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut from = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut to = fs::File::create_new(&dest).map_err(|e| e.to_string())?;
        if let Err(e) = std::io::copy(&mut from, &mut to) {
            drop(to);
            fs::remove_file(dest).map_err(|cleanup| format!("{e}: {cleanup}"))?;
            return Err(e.to_string());
        }
        drop(to);
        plinth_render::refresh_installed_fonts();
        self.apply_fonts()
    }

    #[cfg(windows)]
    fn font_file_result(&mut self, result: Result<(), String>) {
        if let Some(sub) = self.settings.font_subpage_mut() {
            sub.custom_error = result.err();
        }
        self.request_redraw();
    }

    pub(in crate::app) fn delete_font(&mut self, idx: usize) {
        #[cfg(not(windows))]
        let _ = idx;
        #[cfg(windows)]
        {
            let fonts = plinth_render::installed_fonts();
            let Some(path) = fonts.get(idx).and_then(|f| f.imported_path()) else {
                return;
            };
            let slots = [
                Setting::UiFont,
                Setting::BodyFont,
                Setting::HeadingFont,
                Setting::EditorFont,
            ];
            let old = slots.map(|s| self.font_value(s).clone());
            for slot in slots {
                let mut chain = self.font_chain_for(slot);
                let before = chain.len();
                chain.retain(|entry| {
                    !fonts
                        .iter()
                        .any(|f| f.imported_path() == Some(path) && f.matches_name(entry))
                        && Path::new(entry) != path
                });
                if before != chain.len() {
                    *self.font_setting(slot) = (!chain.is_empty()).then(|| chain.join(", "));
                }
            }
            let result = self
                .apply_fonts()
                .and_then(|()| std::fs::remove_file(path).map_err(|e| e.to_string()));
            if result.is_err() {
                for (slot, value) in slots.into_iter().zip(old) {
                    *self.font_setting(slot) = value;
                }
                if let Err(error) = self.apply_fonts() {
                    self.font_file_result(Err(error));
                    return;
                }
            } else {
                self.save_config();
                plinth_render::refresh_installed_fonts();
            }
            self.font_file_result(result);
        }
    }
}
