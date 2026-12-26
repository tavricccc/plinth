//! Shared "Dayleaf 紙" tokens and desktop palettes: a misty green ground with paper on it.
//! `docs/design/README.md` describes them.
//!
//! Both the iOS app (`crates/dayleaf-mobile-ffi/src/theme.rs`) and the desktop
//! writing workspace derive their colors from [`PaperTokens`] so surfaces,
//! typography, callouts, and overdue highlights match across platforms.

use crate::{Accent, Hue, Palette, Rgba, Tokens, mix};

const fn hex(rgb: u32) -> Rgba {
    Rgba::hex(rgb)
}

/// Complete surface, text, border, and semantic color tokens for one appearance
/// of the "Dayleaf 紙" design language.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaperTokens {
    /// Stable mobile identifier (`"day"` or `"night"`).
    pub id: &'static str,
    /// Traditional Chinese (Taiwan) display name.
    pub name_zh_tw: &'static str,
    /// Whether this appearance is dark.
    pub dark: bool,
    /// The ground around the sheet (`#E9EEE8` light, `#171B18` dark).
    pub frame_bg: Rgba,
    /// The sheet of paper (`#FCFDFB` light, `#1F2521` dark).
    pub editor_bg: Rgba,
    /// Raised above the paper: menus, dialogs, the entry line (`#FFFFFF` light, `#29302B` dark).
    pub popup_bg: Rgba,
    /// Panels, cards and empty days: 46% of the ground over the paper.
    pub card_bg: Rgba,
    /// Primary text.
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
    /// Hover, fields and quiet chips: ink at 5% light, 6% dark.
    pub ink_wash: Rgba,
    /// Pressed or stronger than `ink_wash`.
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
        text: u32,
        muted: u32,
        dim: u32,
        late: u32,
        highlight: u32,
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
            card_bg: mix(hex(frame), hex(page), 0.46),
            text: ink,
            text_muted: hex(muted),
            text_dim: hex(dim),
            on_text: hex(page),
            border: ink_alpha(ink, dark, 0.10, 0.09),
            error: hex(alerts[4]),
            late: hex(late),
            code_inline: ink_alpha(ink, dark, 0.06, 0.05),
            code_block: ink_alpha(ink, dark, 0.06, 0.05),
            table_head: ink_alpha(ink, dark, 0.06, 0.05),
            table_frame: ink_alpha(ink, dark, 0.10, 0.09),
            table_line: ink_alpha(ink, dark, 0.10, 0.09),
            quote_bar: ink_alpha(ink, dark, 0.20, 0.16),
            rule: ink_alpha(ink, dark, 0.10, 0.09),
            highlight: hex(highlight),
            alerts: [
                hex(alerts[0]),
                hex(alerts[1]),
                hex(alerts[2]),
                hex(alerts[3]),
                hex(alerts[4]),
            ],
            ink_wash: ink_alpha(ink, dark, 0.06, 0.05),
            ink_tile: ink_alpha(ink, dark, 0.10, 0.09),
            scrim: hex(0x171E19).alpha(if dark { 0.50 } else { 0.28 }),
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

/// Light tokens shared by iOS `day` and the desktop palette.
pub static PAPER_DAY_TOKENS: PaperTokens = PaperTokens::build(
    "day",
    "淺色",
    false,
    0xE9EEE8,
    0xFCFDFB,
    0xFFFFFF,
    0x222823,
    0x667067,
    0xA0A9A1,
    0xB4512A,
    0xF3E58A,
    [0x007AFF, 0x00A838, 0xAF52DE, 0xFF7A00, 0xC2372E],
);

/// Dark tokens shared by iOS `night` and the desktop palette.
pub static PAPER_NIGHT_TOKENS: PaperTokens = PaperTokens::build(
    "night",
    "深色",
    true,
    0x171B18,
    0x1F2521,
    0x29302B,
    0xE8ECE7,
    0x9CA69E,
    0x667067,
    0xF0966A,
    0x6D6320,
    [0x0A84FF, 0x30D158, 0xBF5AF2, 0xFF9F0A, 0xFF7F74],
);

/// Built-in light "Dayleaf 紙" desktop palette.
pub static DAYLEAF_SHEET_DAY: Palette = {
    let mut p = Palette::build(Tokens {
        dark: false,
        frame: PAPER_DAY_TOKENS.frame_bg,
        card: PAPER_DAY_TOKENS.editor_bg,
        popup: PAPER_DAY_TOKENS.popup_bg,
        text: PAPER_DAY_TOKENS.text,
        text_muted: PAPER_DAY_TOKENS.text_muted,
        text_dim: PAPER_DAY_TOKENS.text_dim,
        accent: hex(0x345940),
        accent_fill: hex(0x417452),
        selection: hex(0xE1EBE3),
        gutter: [PAPER_DAY_TOKENS.text_dim, PAPER_DAY_TOKENS.text_muted],
        error: PAPER_DAY_TOKENS.error,
        warning: PAPER_DAY_TOKENS.late,
        git: [hex(0x1C51A3), hex(0x016141), hex(0xBD4B00), hex(0x8A0094)],
        syntax: [
            PAPER_DAY_TOKENS.text,
            hex(0xA43E3A),
            hex(0x005D76),
            hex(0x016141),
            hex(0x6C07DE),
            PAPER_DAY_TOKENS.text_muted,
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
    p.hover = PAPER_DAY_TOKENS.ink_wash;
    p.search_match = PAPER_DAY_TOKENS.highlight.alpha(0.55);
    p.search_current = PAPER_DAY_TOKENS.highlight;
    p.text_on_accent = PAPER_DAY_TOKENS.on_text;
    p.caret = p.accent_fill;
    p.selected = p.selection;
    p
};

/// Built-in dark "Dayleaf 紙" desktop palette.
pub static DAYLEAF_SHEET_NIGHT: Palette = {
    let mut p = Palette::build(Tokens {
        dark: true,
        frame: PAPER_NIGHT_TOKENS.frame_bg,
        card: PAPER_NIGHT_TOKENS.editor_bg,
        popup: PAPER_NIGHT_TOKENS.popup_bg,
        text: PAPER_NIGHT_TOKENS.text,
        text_muted: PAPER_NIGHT_TOKENS.text_muted,
        text_dim: PAPER_NIGHT_TOKENS.text_dim,
        accent: hex(0xB4CDBB),
        accent_fill: hex(0x72A180),
        selection: hex(0x2C3D31),
        gutter: [PAPER_NIGHT_TOKENS.text_dim, PAPER_NIGHT_TOKENS.text_muted],
        error: PAPER_NIGHT_TOKENS.error,
        warning: PAPER_NIGHT_TOKENS.late,
        git: [hex(0xAACCFF), hex(0x99D6C2), hex(0xFF9A52), hex(0xDEB8E1)],
        syntax: [
            PAPER_NIGHT_TOKENS.text,
            hex(0xFFC399),
            hex(0x99D3E3),
            hex(0x99D6C2),
            hex(0xD1B0F7),
            PAPER_NIGHT_TOKENS.text_muted,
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
    p.hover = PAPER_NIGHT_TOKENS.ink_wash;
    p.search_match = PAPER_NIGHT_TOKENS.highlight.alpha(0.55);
    p.search_current = PAPER_NIGHT_TOKENS.highlight;
    p.text_on_accent = PAPER_NIGHT_TOKENS.on_text;
    p.caret = p.accent_fill;
    p.selected = p.selection;
    p
};

impl Palette {
    /// The light or the dark palette with the default accent.
    pub const fn for_dark(dark: bool) -> &'static Self {
        if dark {
            &DAYLEAF_SHEET_NIGHT
        } else {
            &DAYLEAF_SHEET_DAY
        }
    }

    /// Apply a user-selected [`Hue`] with the shared [`Accent`] rules. Surfaces and text stay as they are.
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
    use crate::{contrast, format_hex_rgb};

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
                assert!(
                    channels[1] == max,
                    "surfaces and text lean to green: {color:?}"
                );
            }
        }
    }

    #[test]
    fn text_is_readable_on_every_surface() {
        for t in [&PAPER_DAY_TOKENS, &PAPER_NIGHT_TOKENS] {
            // Small text lies on paper and raised surfaces; the ground carries only the side column.
            for (surface, least) in [
                (t.editor_bg, 4.5),
                (t.popup_bg, 4.5),
                (t.card_bg, 4.5),
                (t.frame_bg, 4.3),
            ] {
                assert!(contrast(t.text, surface) >= 10.0, "{surface:?}");
                for text in [t.text_muted, t.late, t.error] {
                    assert!(contrast(text, surface) >= least, "{text:?} on {surface:?}");
                }
            }
        }
    }

    #[test]
    fn built_in_palettes_carry_the_default_accent() {
        for dark in [false, true] {
            let palette = Palette::for_dark(dark);
            let tinted = palette.with_hue(Hue::default());
            for (own, tinted) in [
                (palette.accent, tinted.accent),
                (palette.accent_fill, tinted.accent_fill),
                (palette.text_on_accent, tinted.text_on_accent),
                (palette.selected, tinted.selected),
                (palette.selection, tinted.selection),
                (palette.caret, tinted.caret),
            ] {
                assert_eq!(format_hex_rgb(own), format_hex_rgb(tinted));
            }
        }
    }

    #[test]
    fn with_hue_preserves_surfaces_and_applies_accent() {
        for dark in [false, true] {
            let base = if dark {
                DAYLEAF_SHEET_NIGHT
            } else {
                DAYLEAF_SHEET_DAY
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
