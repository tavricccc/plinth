//! Curated Plinth theme palettes serialized for mobile clients.

use plinth_theme::{
    PLINTH_COMPASS, PLINTH_DAY, PLINTH_LINEN, PLINTH_NIGHT, PLINTH_PAPER, PLINTH_STUDY, Palette,
    Rgba,
};
use serde::Serialize;

/// Mobile-friendly representation of a built-in palette; colors are `#RRGGBBAA`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileTheme {
    /// Stable identifier (e.g. `"linen"`, `"paper"`, `"compass"`, `"study"`).
    pub id: &'static str,
    /// Traditional Chinese (Taiwan) display name.
    pub name_zh_tw: &'static str,
    /// English display name.
    pub name_en: &'static str,
    /// Whether this theme uses a dark appearance.
    pub dark: bool,
    /// Window/chrome background.
    pub frame_bg: String,
    /// Editor surface background.
    pub editor_bg: String,
    /// Elevated card/grouped row background.
    pub card_bg: String,
    /// Menu, toolbar and sheet background.
    pub popup_bg: String,
    /// Primary body text color.
    pub text: String,
    /// Secondary muted text color.
    pub text_muted: String,
    /// Tertiary/syntax marker text color.
    pub text_dim: String,
    /// Accent color for links, headings, and interactive controls.
    pub accent: String,
    /// Solid accent fill for primary buttons and active toggles.
    pub accent_fill: String,
    /// Text and icons on `accent_fill`.
    pub text_on_accent: String,
    /// Subtle hairline border and divider color.
    pub border: String,
    /// Selection tint color.
    pub selection: String,
    /// Error tint color.
    pub error: String,
    /// Warning tint color.
    pub warning: String,
    /// Background of search fields, pressed rows and file previews.
    pub hover: String,
    /// Background of the selected row.
    pub selected: String,
    /// Background of inline code.
    pub code_inline: String,
    /// Background of code blocks.
    pub code_block: String,
    /// Background of the header row of a table.
    pub table_head: String,
    /// Frame around a table.
    pub table_frame: String,
    /// Lines between the cells of a table.
    pub table_line: String,
    /// Bar beside a quote, and thematic breaks.
    pub quote_bar: String,
    /// Background of highlighted text.
    pub highlight: String,
    /// Note, tip, important, warning and caution.
    pub alerts: Vec<String>,
}

/// Colors of callouts, the same as on the desktop.
const ALERTS_LIGHT: [u32; 5] = [0x0969da, 0x1a7f37, 0x8250df, 0x9a6700, 0xd1242f];
const ALERTS_DARK: [u32; 5] = [0x4493f8, 0x3fb950, 0xab7df8, 0xd29922, 0xf85149];

/// `#RRGGBBAA`.
fn hex(c: Rgba) -> String {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        byte(c.r),
        byte(c.g),
        byte(c.b),
        byte(c.a)
    )
}

fn from_palette(
    id: &'static str,
    name_zh_tw: &'static str,
    name_en: &'static str,
    p: &Palette,
) -> MobileTheme {
    // Documents tint with the text color, like `Colors::new` in plinth-typeset.
    let ink = |dark: f32, light: f32| hex(p.text.alpha(if p.dark { dark } else { light }));
    let alerts = if p.dark { ALERTS_DARK } else { ALERTS_LIGHT };
    MobileTheme {
        id,
        name_zh_tw,
        name_en,
        dark: p.dark,
        frame_bg: hex(p.frame_bg),
        editor_bg: hex(p.editor_bg),
        card_bg: hex(p.group_bg),
        popup_bg: hex(p.popup_bg),
        text: hex(p.text),
        text_muted: hex(p.text_muted),
        text_dim: hex(p.text_dim),
        accent: hex(p.accent),
        accent_fill: hex(p.accent_fill),
        text_on_accent: hex(p.text_on_accent),
        border: hex(p.border),
        selection: hex(p.selection),
        error: hex(p.error),
        warning: hex(p.warning),
        hover: hex(p.hover),
        selected: hex(p.selected),
        code_inline: ink(0.12, 0.06),
        code_block: ink(0.05, 0.03),
        table_head: ink(0.06, 0.03),
        table_frame: ink(0.14, 0.10),
        table_line: ink(0.09, 0.06),
        quote_bar: ink(0.2, 0.13),
        highlight: hex(if p.dark {
            Rgba::hex(0xbb8009).alpha(0.3)
        } else {
            Rgba::hex(0xfff8c5)
        }),
        alerts: alerts.map(|c| hex(Rgba::hex(c))).to_vec(),
    }
}

/// Returns the curated set of built-in Plinth themes for iOS.
pub fn mobile_themes() -> Vec<MobileTheme> {
    vec![
        from_palette("day", "晴晝", "Day", &PLINTH_DAY),
        from_palette("night", "夜航", "Night", &PLINTH_NIGHT),
        from_palette("paper", "紙白", "Paper", &PLINTH_PAPER),
        from_palette("linen", "暖麻", "Warm Linen", &PLINTH_LINEN),
        from_palette("compass", "羅盤", "Compass", &PLINTH_COMPASS),
        from_palette("study", "書房", "Study", &PLINTH_STUDY),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_curated_light_and_dark_themes() {
        let themes = mobile_themes();
        assert_eq!(themes.len(), 6);
        assert!(themes.iter().any(|t| t.id == "linen" && !t.dark));
        assert!(themes.iter().any(|t| t.id == "study" && t.dark));
        for t in &themes {
            assert_eq!(t.editor_bg.len(), 9);
            assert!(t.editor_bg.ends_with("FF"), "opaque page background");
        }
    }
}
