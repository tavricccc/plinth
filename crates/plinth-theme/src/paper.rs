//! Shared cool-gray "Plinth Sheet" ("Plinth 紙") tokens and desktop palettes.
//!
//! Both the iOS app (`crates/plinth-mobile-ffi/src/theme.rs`) and the desktop
//! writing workspace derive their colors from [`PaperTokens`] so surfaces,
//! typography, callouts, and overdue highlights match across platforms.

use crate::{Accent, Hue, Palette, Rgba, Tokens, mix};

const fn hex(rgb: u32) -> Rgba {
    Rgba::hex(rgb)
}

/// Complete surface, text, border, and semantic color tokens for one appearance
/// of the cool-gray "Plinth 紙" design language.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaperTokens {
    /// Stable mobile identifier (`"day"` or `"night"`).
    pub id: &'static str,
    /// Traditional Chinese (Taiwan) display name.
    pub name_zh_tw: &'static str,
    /// Whether this appearance is dark.
    pub dark: bool,
    /// Window / sidebar / card backdrop (`#F6F7F9` light, `#171717` dark).
    pub frame_bg: Rgba,
    /// Note sheet / card paper surface (`#FFFFFF` light, `#242424` dark).
    pub editor_bg: Rgba,
    /// Menus, floating bars, unselected chips (`#FFFFFF` light, `#2B2B2B` dark).
    pub popup_bg: Rgba,
    /// Quiet fills and thumbnail placeholders (`#EDEEF1` light, `#333333` dark).
    pub card_bg: Rgba,
    /// Primary text and monochrome ink button background.
    pub text: Rgba,
    /// Secondary text, dates, and tag labels.
    pub text_muted: Rgba,
    /// Markdown syntax marks, finished tasks, disabled states, empty checkbox border.
    pub text_dim: Rgba,
    /// Foreground on an ink-filled button (`= editor_bg`).
    pub on_text: Rgba,
    /// Hairline borders.
    pub border: Rgba,
    /// Deletion and errors (`= alerts[4]`).
    pub error: Rgba,
    /// Overdue task dates.
    pub late: Rgba,
    /// Inline code background and fallback web-card icon box.
    pub code_inline: Rgba,
    /// Code block background and link card surface.
    pub code_block: Rgba,
    /// Table header background.
    pub table_head: Rgba,
    /// Table outer border.
    pub table_frame: Rgba,
    /// Table inner grid lines.
    pub table_line: Rgba,
    /// Bar beside a quote.
    pub quote_bar: Rgba,
    /// Thematic breaks.
    pub rule: Rgba,
    /// Text highlight fill.
    pub highlight: Rgba,
    /// Callout colors: Note, Tip, Important, Warning, Caution.
    pub alerts: [Rgba; 5],
    /// Subtle ink wash for small `+` buttons, tag pills, and subtle hovers.
    pub ink_wash: Rgba,
    /// Stronger ink tile fill for floating action bar tiles and search inputs.
    pub ink_tile: Rgba,
    /// Modal backdrop scrim behind floating capture overlays.
    pub scrim: Rgba,
}

const fn ink_alpha(ink: Rgba, dark: bool, d: f32, l: f32) -> Rgba {
    ink.alpha(if dark { d } else { l })
}

impl PaperTokens {
    #[allow(clippy::too_many_arguments)]
    const fn build(
        id: &'static str,
        name_zh_tw: &'static str,
        dark: bool,
        frame: u32,
        page: u32,
        popup: u32,
        quiet: u32,
        text: u32,
        muted: u32,
        dim: u32,
        late: u32,
        highlight: Rgba,
        alerts: [u32; 5],
    ) -> Self {
        let ink = hex(text);
        Self {
            id,
            name_zh_tw,
            dark,
            frame_bg: hex(frame),
            editor_bg: hex(page),
            popup_bg: hex(popup),
            card_bg: hex(quiet),
            text: ink,
            text_muted: hex(muted),
            text_dim: hex(dim),
            on_text: hex(page),
            border: ink_alpha(ink, dark, 0.12, 0.08),
            error: hex(alerts[4]),
            late: hex(late),
            code_inline: ink_alpha(ink, dark, 0.14, 0.07),
            code_block: ink_alpha(ink, dark, 0.07, 0.04),
            table_head: ink_alpha(ink, dark, 0.08, 0.04),
            table_frame: ink_alpha(ink, dark, 0.18, 0.14),
            table_line: ink_alpha(ink, dark, 0.12, 0.08),
            quote_bar: ink,
            rule: ink_alpha(ink, dark, 0.20, 0.13),
            highlight,
            alerts: [
                hex(alerts[0]),
                hex(alerts[1]),
                hex(alerts[2]),
                hex(alerts[3]),
                hex(alerts[4]),
            ],
            ink_wash: ink_alpha(ink, dark, 0.10, 0.055),
            ink_tile: ink_alpha(ink, dark, 0.11, 0.06),
            scrim: hex(0x000000).alpha(if dark { 0.40 } else { 0.12 }),
        }
    }

    /// Return the light or dark [`PaperTokens`].
    pub const fn for_dark(dark: bool) -> &'static Self {
        if dark {
            &PAPER_NIGHT_TOKENS
        } else {
            &PAPER_DAY_TOKENS
        }
    }
}

/// Light cool-gray tokens shared by iOS `day` and the desktop palette.
pub static PAPER_DAY_TOKENS: PaperTokens = PaperTokens::build(
    "day",
    "淺色",
    false,
    0xF6F7F9,
    0xFFFFFF,
    0xFFFFFF,
    0xEDEEF1,
    0x1A1B1D,
    0x5F646D,
    0xA0A5AE,
    0xBD4B00,
    Rgba::hex(0xFFE600).alpha(0.65),
    [0x007AFF, 0x00A838, 0xAF52DE, 0xFF7A00, 0xFF3B30],
);

/// Dark neutral-gray tokens shared by iOS `night` and the desktop palette.
pub static PAPER_NIGHT_TOKENS: PaperTokens = PaperTokens::build(
    "night",
    "深色",
    true,
    0x171717,
    0x242424,
    0x2B2B2B,
    0x333333,
    0xF4F4F4,
    0xA3A3A3,
    0x6E6E6E,
    0xFF9A52,
    Rgba::hex(0xFFD60A).alpha(0.42),
    [0x0A84FF, 0x30D158, 0xBF5AF2, 0xFF9F0A, 0xFF453A],
);

/// Built-in light "Plinth 紙" desktop palette.
///
/// White pages with a faint cool backdrop and cool secondary text, matching iOS.
pub static PLINTH_SHEET_DAY: Palette = {
    let mut p = Palette::build(Tokens {
        dark: false,
        frame: PAPER_DAY_TOKENS.frame_bg,
        card: PAPER_DAY_TOKENS.editor_bg,
        popup: PAPER_DAY_TOKENS.popup_bg,
        text: PAPER_DAY_TOKENS.text,
        text_muted: PAPER_DAY_TOKENS.text_muted,
        text_dim: PAPER_DAY_TOKENS.text_dim,
        accent: hex(0x1C51A3),
        accent_fill: hex(0x1C51A3),
        selection: hex(0xE8F1FF),
        gutter: [hex(0xA0A5AE), hex(0x5F646D)],
        error: PAPER_DAY_TOKENS.error,
        warning: PAPER_DAY_TOKENS.late,
        git: [hex(0x1C51A3), hex(0x016141), hex(0xBD4B00), hex(0x8A0094)],
        tinted_tab: false,
        syntax: [
            hex(0x1A1B1D),
            hex(0xA43E3A),
            hex(0x005D76),
            hex(0x016141),
            hex(0x6C07DE),
            hex(0x5F646D),
            hex(0x1C51A3),
            hex(0x735400),
            hex(0x8A0094),
        ],
        ansi: [
            hex(0x1A1B1D),
            hex(0xC23B3B),
            hex(0x2E7D32),
            hex(0x8A6400),
            hex(0x1C51A3),
            hex(0x8A0094),
            hex(0x005D76),
            hex(0x5F646D),
            hex(0x52525C),
            hex(0xD14B4B),
            hex(0x3C8F3F),
            hex(0x9E7400),
            hex(0x2B7FFE),
            hex(0xA052C4),
            hex(0x0091B8),
            hex(0xB0B3B8),
        ],
    });
    p.border = PAPER_DAY_TOKENS.border;
    p.popup_border = PAPER_DAY_TOKENS.border;
    p.scrim = PAPER_DAY_TOKENS.scrim;
    p.caret = hex(0x2B7FFE);
    p.selected = hex(0xE8F1FF);
    p
};

/// Built-in dark "Plinth 紙" desktop palette (neutral dark charcoal with default blue accent).
pub static PLINTH_SHEET_NIGHT: Palette = {
    let mut p = Palette::build(Tokens {
        dark: true,
        frame: PAPER_NIGHT_TOKENS.frame_bg,
        card: PAPER_NIGHT_TOKENS.editor_bg,
        popup: PAPER_NIGHT_TOKENS.popup_bg,
        text: hex(0xF4F5F6),
        text_muted: PAPER_NIGHT_TOKENS.text_muted,
        text_dim: PAPER_NIGHT_TOKENS.text_dim,
        accent: hex(0xAACCFF),
        accent_fill: hex(0x1C51A3),
        selection: hex(0x2B3F5E),
        gutter: [hex(0x6E6E6E), hex(0xA3A3A3)],
        error: PAPER_NIGHT_TOKENS.error,
        warning: PAPER_NIGHT_TOKENS.late,
        git: [hex(0xAACCFF), hex(0x99D6C2), hex(0xFF9A52), hex(0xDEB8E1)],
        tinted_tab: false,
        syntax: [
            hex(0xF4F4F4),
            hex(0xFFC399),
            hex(0x99D3E3),
            hex(0x99D6C2),
            hex(0xD1B0F7),
            hex(0xA3A3A3),
            hex(0xAACCFF),
            hex(0xF8DC8F),
            hex(0xFBADD6),
        ],
        ansi: [
            hex(0x2B2B2B),
            hex(0xFF6B63),
            hex(0x68D69B),
            hex(0xF8DC8F),
            hex(0x7AB0FF),
            hex(0xDEB8E1),
            hex(0x99D3E3),
            hex(0xD5D5D5),
            hex(0x787878),
            hex(0xFF918B),
            hex(0x99D6C2),
            hex(0xFFE7A8),
            hex(0xAACCFF),
            hex(0xE8C8EB),
            hex(0xB3E2EE),
            hex(0xF4F4F4),
        ],
    });
    p.border = PAPER_NIGHT_TOKENS.border;
    p.popup_border = PAPER_NIGHT_TOKENS.border;
    p.scrim = PAPER_NIGHT_TOKENS.scrim;
    p.caret = hex(0x2B7FFE);
    p.selected = hex(0x2B3F5E);
    p
};

/// Whether `id` identifies the cool-gray "Plinth 紙" theme (light or dark).
pub fn is_sheet_theme_id(id: &str) -> bool {
    matches!(
        id,
        "plinth-sheet-day" | "plinth.sheet-day" | "plinth-sheet-night" | "plinth.sheet-night"
    )
}

impl Palette {
    /// Apply a user-selected [`Hue`] using the exact iOS [`Accent`] rules.
    ///
    /// Keeps neutral surfaces and monochrome ink controls untouched while
    /// updating selection fills, checkboxes, carets, and active state highlights.
    pub fn with_hue(mut self, hue: Hue) -> Self {
        let a = Accent::of(hue, self.dark);
        let ink = if self.dark {
            Rgba::hex(0xFFFFFF)
        } else {
            Rgba::hex(0x000000)
        };
        self.accent = a.text;
        self.accent_fill = a.fill;
        self.text_on_accent = a.on_fill;
        self.selected = a.soft;
        self.selected_unfocused = mix(a.soft, self.editor_bg, 0.55);
        self.selection = a.soft;
        self.selection_inactive = mix(
            a.soft,
            mix(ink, self.editor_bg, if self.dark { 0.12 } else { 0.08 }),
            0.3,
        );
        self.caret = a.fill;
        self.occurrence = a.fill.alpha(if self.dark { 0.18 } else { 0.11 });
        self.drop_target = a.soft;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_surfaces_are_nearly_neutral_and_opaque() {
        for tokens in [&PAPER_DAY_TOKENS, &PAPER_NIGHT_TOKENS] {
            for color in [
                tokens.frame_bg,
                tokens.editor_bg,
                tokens.popup_bg,
                tokens.card_bg,
                tokens.text,
                tokens.text_muted,
                tokens.text_dim,
                tokens.on_text,
            ] {
                let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                let channels = [ch(color.r), ch(color.g), ch(color.b)];
                let max = *channels.iter().max().unwrap();
                let min = *channels.iter().min().unwrap();
                assert!(max - min <= 15, "non-neutral: {color:?}");
                assert_eq!(ch(color.a), 255, "must be opaque: {color:?}");
                if tokens.dark {
                    assert!(
                        channels[0] <= channels[2],
                        "dark surface should not be warm: {color:?}"
                    );
                } else {
                    assert!(
                        channels[0] <= channels[2],
                        "light surface should be cool or neutral: {color:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn with_hue_preserves_surfaces_and_applies_accent() {
        for dark in [false, true] {
            let base = if dark {
                PLINTH_SHEET_NIGHT
            } else {
                PLINTH_SHEET_DAY
            };
            for hue in Hue::ALL {
                let tinted = base.with_hue(hue);
                let expected = Accent::of(hue, dark);
                assert_eq!(tinted.frame_bg, base.frame_bg);
                assert_eq!(tinted.editor_bg, base.editor_bg);
                assert_eq!(tinted.text, base.text);
                assert_eq!(tinted.accent, expected.text);
                assert_eq!(tinted.accent_fill, expected.fill);
                assert_eq!(tinted.text_on_accent, expected.on_fill);
                assert_eq!(tinted.selected, expected.soft);
                assert_eq!(tinted.caret, expected.fill);
            }
        }
    }
}
