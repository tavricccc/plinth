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
}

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
    }
}

/// Returns the curated set of built-in Plinth themes for iOS.
pub fn mobile_themes() -> Vec<MobileTheme> {
    vec![
        from_palette("linen", "暖麻", "Warm Linen", &PLINTH_LINEN),
        from_palette("paper", "紙白", "Paper", &PLINTH_PAPER),
        from_palette("compass", "羅盤", "Compass", &PLINTH_COMPASS),
        from_palette("day", "晴晝", "Day", &PLINTH_DAY),
        from_palette("study", "書房", "Study", &PLINTH_STUDY),
        from_palette("night", "夜航", "Night", &PLINTH_NIGHT),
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
