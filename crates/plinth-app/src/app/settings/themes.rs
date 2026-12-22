//! 外观页的主题卡片、强调色与自定义主题管理。

use plinth_i18n::t;
#[cfg(not(target_arch = "wasm32"))]
use plinth_theme::Scheme;
use plinth_theme::{Hue, Rgba};

use super::*;
use crate::theme::registry::ThemeRegistry;

/// 外观页的一张主题卡片。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThemeCard {
    /// 跟随系统，在浅色与深色主题之间切换。
    Auto,
    /// 内置主题，`index` 是同一明暗的内置列表中的下标。
    Builtin { dark: bool, index: usize },
    /// 自己安装或扩展带来的主题，`index` 指向 `ThemeRegistry::custom`。
    Custom { dark: bool, index: usize },
}

impl App {
    /// 配置文件中写明的强调色；选过色相或跟随主题以后不再存在。
    pub(crate) fn configured_accent_color(&self) -> Option<Rgba> {
        self.config
            .ui_accent_color
            .as_deref()
            .and_then(plinth_theme::parse_hex_rgb)
    }

    /// Select one of the ten accent hues, or follow the theme with `None`.
    pub(crate) fn set_accent_hue(&mut self, hue: Option<Hue>) {
        self.config.ui_accent_hue = hue.map(Hue::id);
        self.config.ui_accent_color = None;
        self.select_theme(self.palette.dark);
        self.save_config();
        self.request_redraw();
    }

    /// 当前主题自己的强调色，不受所选色相影响。
    pub(crate) fn theme_accent(&self) -> Rgba {
        let dark = self.palette.dark;
        match self.active_theme.variant(dark) {
            Some(variant) if !self.is_sheet_theme() => variant.palette.accent,
            _ => plinth_theme::Accent::of(Hue::default(), dark).fill,
        }
    }

    /// 强调色圆点中选中的一个：0 为跟随主题；配置文件中写了其他颜色时没有选中的圆点。
    pub(crate) fn active_accent_dot(&self) -> Option<usize> {
        if self.configured_accent_color().is_some() {
            return None;
        }
        let hue = self.config.ui_accent_hue.and_then(Hue::from_id);
        Some(hue.map_or(0, |hue| {
            Hue::ALL.iter().position(|&h| h == hue).map_or(0, |i| i + 1)
        }))
    }

    /// 选择第 `index` 个强调色圆点。
    pub(in crate::app) fn choose_accent_dot(&mut self, index: usize) {
        self.set_accent_hue(index.checked_sub(1).and_then(|i| Hue::ALL.get(i).copied()));
    }

    /// 外观页的主题卡片，依次是自动、浅色主题和深色主题。
    pub(crate) fn theme_cards(&self) -> Vec<ThemeCard> {
        let mut cards = vec![ThemeCard::Auto];
        for dark in [false, true] {
            cards.extend(
                (0..ThemeRegistry::builtins(dark).len())
                    .map(|index| ThemeCard::Builtin { dark, index }),
            );
            cards.extend(
                self.themes
                    .custom_entries(dark)
                    .map(|(index, _)| ThemeCard::Custom { dark, index }),
            );
        }
        cards
    }

    /// 主题卡片下方的名称；内置主题不重复写应用的名字。
    pub(crate) fn theme_card_name(&self, card: ThemeCard) -> String {
        let theme = match card {
            ThemeCard::Auto => return t!("settings-theme-auto").to_owned(),
            ThemeCard::Builtin { dark, index } => ThemeRegistry::builtins(dark).get(index),
            ThemeCard::Custom { index, .. } => self.themes.custom_by_index(index),
        };
        let name = theme.map_or("", |theme| theme.meta.name.as_str());
        // 自定义主题的名称来自外部文件：去掉控制字符和改变文字方向的字符。
        name.strip_prefix("Plinth ")
            .unwrap_or(name)
            .chars()
            .filter(|c| {
                !c.is_control()
                    && !matches!(
                        c,
                        '\u{061C}'
                            | '\u{200E}'
                            | '\u{200F}'
                            | '\u{202A}'..='\u{202E}'
                            | '\u{2066}'..='\u{2069}'
                    )
            })
            .collect()
    }

    /// 主题卡片上的底色与文字颜色；「自动」依次是当前选用的浅色和深色主题。
    pub(crate) fn theme_card_colors(&self, card: ThemeCard) -> Vec<(Rgba, Rgba)> {
        let colors = |theme: &plinth_theme::Theme, dark: bool| {
            theme
                .variant(dark)
                .map(|variant| (variant.palette.editor_bg, variant.palette.text))
        };
        match card {
            ThemeCard::Auto => [false, true]
                .into_iter()
                .filter_map(|dark| colors(&self.chosen_theme(dark), dark))
                .collect(),
            ThemeCard::Builtin { dark, index } => ThemeRegistry::builtins(dark)
                .get(index)
                .and_then(|theme| colors(theme, dark))
                .into_iter()
                .collect(),
            ThemeCard::Custom { dark, index } => self
                .themes
                .custom_by_index(index)
                .and_then(|theme| colors(theme, dark))
                .into_iter()
                .collect(),
        }
    }

    /// 是否为当前选中的主题卡片。
    pub(crate) fn theme_card_active(&self, card: ThemeCard) -> bool {
        let (dark, theme) = match card {
            ThemeCard::Auto => return self.theme_choice == ThemeChoice::Auto,
            ThemeCard::Builtin { dark, index } => (dark, ThemeRegistry::builtins(dark).get(index)),
            ThemeCard::Custom { dark, index } => (dark, self.themes.custom_by_index(index)),
        };
        let choice = if dark {
            ThemeChoice::Dark
        } else {
            ThemeChoice::Light
        };
        self.theme_choice == choice
            && theme.is_some_and(|theme| theme.meta.id == self.chosen_theme(dark).meta.id)
    }

    /// 选择第 `index` 张主题卡片：一套主题同时决定明暗，「自动」沿用最近选过的浅色和深色主题。
    pub(in crate::app) fn choose_theme_card(&mut self, index: usize) {
        let Some(&card) = self.theme_cards().get(index) else {
            return;
        };
        let (dark, theme) = match card {
            ThemeCard::Auto => return self.set_theme_choice(ThemeChoice::Auto),
            ThemeCard::Builtin { dark, index } => (dark, ThemeRegistry::builtins(dark).get(index)),
            ThemeCard::Custom { dark, index } => (dark, self.themes.custom_by_index(index)),
        };
        let Some(id) = theme.map(|theme| theme.meta.id.clone()) else {
            return;
        };
        self.set_theme_id(dark, id);
        self.set_theme_choice(if dark {
            ThemeChoice::Dark
        } else {
            ThemeChoice::Light
        });
    }

    fn set_theme_id(&mut self, dark: bool, id: String) {
        if dark {
            self.config.dark_theme = Some(id);
        } else {
            self.config.light_theme = Some(id);
        }
    }

    /// `←` `→` 在主题卡片或强调色圆点之间移动并立即生效，到两端后停止。
    pub(in crate::app) fn settings_step_swatch(&mut self, setting: Setting, forward: bool) {
        let theme = setting == Setting::Theme;
        let (current, len) = if theme {
            let cards = self.theme_cards();
            let current = cards.iter().position(|&card| self.theme_card_active(card));
            (current, cards.len())
        } else {
            (self.active_accent_dot(), Hue::ALL.len() + 1)
        };
        let next = match current {
            Some(i) if forward => (i + 1).min(len - 1),
            Some(i) => i.saturating_sub(1),
            None => 0,
        };
        if current == Some(next) {
            return;
        }
        if theme {
            self.choose_theme_card(next);
        } else {
            self.choose_accent_dot(next);
        }
    }

    /// 若当前槽位选用的是已安装的自定义主题，返回它在 `ThemeRegistry::custom` 中的索引。
    pub(crate) fn active_custom_theme_index(&self, dark: bool) -> Option<usize> {
        let active_id = self
            .themes
            .select(self.configured_theme(dark), dark)
            .meta
            .id
            .clone();
        self.themes
            .custom_entries(dark)
            .find(|(_, theme)| theme.meta.id == active_id)
            .map(|(index, _)| index)
    }

    /// 选择内建主题（`dark` 为槽位极性，`index` 为内置列表下标）。
    pub(crate) fn select_builtin_theme(&mut self, dark: bool, index: usize) {
        let Some(theme) = ThemeRegistry::builtins(dark).get(index) else {
            return;
        };
        self.apply_selected_theme_id(dark, theme.meta.id.clone(), theme.meta.name.clone());
    }

    /// 选择自定义主题（`dark` 为槽位极性，`custom_index` 指向 `ThemeRegistry::custom`）。
    pub(crate) fn select_custom_theme(&mut self, dark: bool, custom_index: usize) {
        let Some(theme) = self.themes.custom_by_index(custom_index) else {
            return;
        };
        self.apply_selected_theme_id(dark, theme.meta.id.clone(), theme.meta.name.clone());
    }

    fn apply_selected_theme_id(&mut self, dark: bool, id: String, name: String) {
        self.set_theme_id(dark, id);
        self.apply_theme(self.theme_choice);
        self.save_config();
        if self.theme_choice == ThemeChoice::Auto && self.palette.dark != dark {
            self.flash(if dark {
                t!("settings-theme-used-when-dark", name = name)
            } else {
                t!("settings-theme-used-when-light", name = name)
            });
        }
        self.request_redraw();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn install_theme_file(&mut self, path: &std::path::Path) {
        use crate::theme::install::InstallError;

        let result = crate::theme::registry::ensure_directory()
            .map_err(|e| InstallError::Io(e.to_string()))
            .and_then(|root| crate::theme::install::local(path, &root));
        match result {
            Err(InstallError::AlreadyExists(id)) if self.window.handle.is_some() => {
                self.confirm_replace_theme(path, &id);
            }
            other => self.finish_theme_install(other, false),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn confirm_replace_theme(&mut self, path: &std::path::Path, id: &str) {
        use crate::app::AlertButton;

        let message = t!("settings-theme-replace-confirm", id = id);
        let detail = t!("settings-theme-replace-detail");
        let buttons = vec![
            AlertButton::destructive(t!("settings-theme-replace-button")),
            AlertButton::cancel(t!("common-cancel")),
        ];
        let path = path.to_path_buf();
        self.show_alert(&message, detail, buttons, None, move |index, _| {
            (index == 0).then(|| UserEvent::ReplaceTheme(path.clone()))
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn replace_theme_file(&mut self, path: &std::path::Path) {
        use crate::theme::install::InstallError;

        let result = crate::theme::registry::ensure_directory()
            .map_err(|e| InstallError::Io(e.to_string()))
            .and_then(|root| crate::theme::install::local_replace(path, &root));
        self.finish_theme_install(result, true);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn finish_theme_install(
        &mut self,
        result: Result<String, crate::theme::install::InstallError>,
        replaced: bool,
    ) {
        match result {
            Ok(id) => {
                self.reload_themes();
                if let Some(theme) = self.themes.find_custom(&id).cloned() {
                    match theme.meta.scheme {
                        Scheme::Auto => {
                            self.config.light_theme = Some(id.clone());
                            self.config.dark_theme = Some(id.clone());
                        }
                        Scheme::Light => {
                            self.config.light_theme = Some(id.clone());
                        }
                        Scheme::Dark => {
                            self.config.dark_theme = Some(id.clone());
                        }
                    }
                    self.apply_theme(self.theme_choice);
                    self.save_config();
                }
                let notice = if replaced {
                    t!("settings-theme-replaced", id = id)
                } else {
                    t!("settings-theme-installed", id = id)
                };
                self.notify(NoticeKind::Done, notice);
                self.request_redraw();
            }
            Err(error) => self.notify(
                NoticeKind::Error,
                t!("settings-theme-install-failed", error = error.message()),
            ),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn reveal_custom_theme(&mut self, custom_index: usize) {
        let Some(theme) = self.themes.custom_by_index(custom_index) else {
            return;
        };
        let path = if self.themes.is_user_theme_index(custom_index) {
            plinth_config::files::themes_dir().map(|root| root.join(&theme.meta.id))
        } else {
            self.extensions.effective_dir()
        };
        let result = path
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
            .and_then(|path| crate::system::open_with_default_app(&path));
        if let Err(error) = result {
            self.flash(t!("settings-link-open-failed", error = error.to_string()));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn remove_custom_theme(&mut self, custom_index: usize) {
        use crate::theme::install::InstallError;

        if !self.themes.is_user_theme_index(custom_index) {
            return;
        }
        let Some(id) = self
            .themes
            .custom_by_index(custom_index)
            .map(|theme| theme.meta.id.clone())
        else {
            return;
        };
        let result = plinth_config::files::themes_dir()
            .ok_or(InstallError::ThemeDirNotFound)
            .and_then(|root| crate::theme::install::remove(&id, &root));
        match result {
            Ok(()) => {
                if self.config.light_theme.as_deref() == Some(id.as_str()) {
                    self.config.light_theme = None;
                }
                if self.config.dark_theme.as_deref() == Some(id.as_str()) {
                    self.config.dark_theme = None;
                }
                self.reload_themes();
                self.apply_theme(self.theme_choice);
                self.save_config();
                self.notify(NoticeKind::Done, t!("settings-theme-removed", id = id));
            }
            Err(error) => {
                self.notify(
                    NoticeKind::Error,
                    t!("settings-theme-remove-failed", error = error.message()),
                );
            }
        }
    }

    /// Opens the quick-picker listing all installed built-in and custom themes.
    pub(in crate::app) fn open_theme_picker(&mut self) {
        use crate::app::workspace::picker::ThemePickerRow;

        self.finish_name_input();
        let mut rows = Vec::new();
        for dark in [self.palette.dark, !self.palette.dark] {
            for (index, theme) in ThemeRegistry::builtins(dark).iter().enumerate() {
                rows.push(ThemePickerRow {
                    dark,
                    custom_index: None,
                    builtin_index: Some(index),
                    id: theme.meta.id.clone(),
                    name: theme.meta.name.clone(),
                });
            }
            let mut customs: Vec<(usize, String, String)> = self
                .themes
                .custom_entries(dark)
                .map(|(index, theme)| (index, theme.meta.id.clone(), theme.meta.name.clone()))
                .collect();
            customs.sort_by_key(|a| a.2.to_lowercase());
            for (index, id, name) in customs {
                rows.push(ThemePickerRow {
                    dark,
                    custom_index: Some(index),
                    builtin_index: None,
                    id,
                    name,
                });
            }
        }
        let picker = &mut self.overlays.picker;
        picker.places = None;
        picker.notebook = None;
        picker.property = None;
        picker.folders = false;
        picker.languages = false;
        picker.recent_only = false;
        picker.local_history = false;
        picker.history_entries.clear();
        picker.templates = false;
        picker.template_entries.clear();
        picker.theme_rows = rows;
        picker.themes = true;
        picker.open = true;
        picker.doc = self.editor.active().map(|d| d.id);
        picker.input.set_text("");
        self.focus = Focus::Picker;
        self.picker_refresh();
        if let Some(at) = self.overlays.picker.hits.iter().position(|&hit| {
            self.overlays.picker.theme_rows.get(hit).is_some_and(|row| {
                row.dark == self.palette.dark && self.theme_picker_is_active(row)
            })
        }) {
            self.overlays.picker.selected = at;
        }
        self.relayout();
        self.reset_blink();
        self.request_redraw();
    }

    /// Re-filters the installed theme picker rows against the current search query.
    pub(in crate::app) fn theme_picker_refresh(&mut self) {
        use crate::app::input::palette::{needle, rate};

        let query = needle(self.overlays.picker.input.text());
        if query.is_empty() {
            self.overlays.picker.hits = (0..self.overlays.picker.theme_rows.len()).collect();
        } else {
            let mut ranked: Vec<_> = self
                .overlays
                .picker
                .theme_rows
                .iter()
                .enumerate()
                .filter_map(|(index, row)| {
                    let by_name = rate(&query, &row.name);
                    let by_id = rate(&query, &row.id);
                    let best = match (by_name, by_id) {
                        (Some(a), Some(b)) => a.min(b),
                        (Some(a), None) | (None, Some(a)) => a,
                        (None, None) => return None,
                    };
                    Some((best, index))
                })
                .collect();
            ranked.sort_by_key(|&(score, index)| (score, index));
            self.overlays.picker.hits = ranked.into_iter().map(|(_, index)| index).collect();
        }
        if self.overlays.picker.hits.is_empty() {
            self.overlays.picker.selected = 0;
        } else {
            self.overlays.picker.selected = self
                .overlays
                .picker
                .selected
                .min(self.overlays.picker.hits.len() - 1);
        }
        self.overlays.picker.scroll = 0.0;
    }

    /// Character indices in the visible theme row's name matched by the picker query.
    pub(crate) fn theme_matched(&self, visible_index: usize) -> Vec<usize> {
        use crate::app::input::palette::{matched, needle};

        let Some(&hit) = self.overlays.picker.hits.get(visible_index) else {
            return Vec::new();
        };
        let Some(row) = self.overlays.picker.theme_rows.get(hit) else {
            return Vec::new();
        };
        matched(&needle(self.overlays.picker.input.text()), &row.name)
    }

    /// Returns whether `row` is currently selected for its light/dark polarity.
    pub(crate) fn theme_picker_is_active(
        &self,
        row: &crate::app::workspace::picker::ThemePickerRow,
    ) -> bool {
        if row.custom_index.is_some() {
            return self.active_custom_theme_index(row.dark) == row.custom_index;
        }
        if self.active_custom_theme_index(row.dark).is_some() {
            return false;
        }
        let configured = if row.dark {
            self.config.dark_theme.as_deref()
        } else {
            self.config.light_theme.as_deref()
        };
        row.builtin_index == Some(plinth_theme::theme_index(row.dark, configured))
    }

    /// Applies the selected theme row and closes the quick-picker.
    pub(in crate::app) fn theme_picker_accept(&mut self) {
        let row = self
            .overlays
            .picker
            .hits
            .get(self.overlays.picker.selected)
            .copied()
            .and_then(|hit| self.overlays.picker.theme_rows.get(hit))
            .cloned();
        self.close_picker();
        let Some(row) = row else {
            return;
        };
        if let Some(index) = row.custom_index {
            self.select_custom_theme(row.dark, index);
        } else if let Some(index) = row.builtin_index {
            self.select_builtin_theme(row.dark, index);
        }
    }
}
