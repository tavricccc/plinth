//! 外观页的深浅选择与强调色，与 iPhone 的外观设置相同。

use dayleaf_i18n::t;
use dayleaf_theme::Hue;

use super::*;

impl App {
    /// 选择强调色。
    pub(crate) fn set_accent_hue(&mut self, hue: Hue) {
        self.config.ui_accent_hue = Some(hue.id());
        self.select_theme(self.palette.dark);
        self.save_config();
        self.request_redraw();
    }

    /// 选择第 `index` 个强调色圆点，顺序为 [`Hue::ALL`]。
    pub(in crate::app) fn choose_accent_dot(&mut self, index: usize) {
        if let Some(&hue) = Hue::ALL.get(index) {
            self.set_accent_hue(hue);
        }
    }

    /// 选择第 `index` 张深浅卡片，顺序为 [`ThemeChoice::ALL`]。
    pub(in crate::app) fn choose_theme_card(&mut self, index: usize) {
        if let Some(&choice) = ThemeChoice::ALL.get(index) {
            self.set_theme_choice(choice);
        }
    }

    /// `←` `→` 在深浅卡片或强调色圆点之间移动并立即生效，到两端后停止。
    pub(in crate::app) fn settings_step_swatch(&mut self, setting: Setting, forward: bool) {
        let step = |current: Option<usize>, len: usize| {
            let current = current.unwrap_or(0);
            let next = if forward {
                (current + 1).min(len - 1)
            } else {
                current.saturating_sub(1)
            };
            (next != current).then_some(next)
        };
        if setting == Setting::Theme {
            let all = ThemeChoice::ALL;
            let current = all.iter().position(|&choice| choice == self.theme_choice);
            if let Some(next) = step(current, all.len()) {
                self.choose_theme_card(next);
            }
        } else {
            let hue = self.configured_accent_hue();
            let current = Hue::ALL.iter().position(|&h| h == hue);
            if let Some(next) = step(current, Hue::ALL.len()) {
                self.choose_accent_dot(next);
            }
        }
    }
}

/// 深浅卡片下方的名称。
pub(crate) fn theme_choice_label(choice: ThemeChoice) -> &'static str {
    match choice {
        ThemeChoice::Auto => t!("settings-theme-auto"),
        ThemeChoice::Light => t!("settings-theme-light"),
        ThemeChoice::Dark => t!("settings-theme-dark"),
    }
}
