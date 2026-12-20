//! Colors of the mobile app.
//!
//! The surfaces are grays with a trace of warmth and the controls black or white; color is left to
//! what means something by it (callouts, highlights, errors). The accent is the choice of the user
//! and is added by the app.

use plinth_theme::Rgba;
use serde::Serialize;

/// Colors of one appearance as `#RRGGBBAA`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileTheme {
    /// Stable identifier.
    pub id: &'static str,
    /// Traditional Chinese (Taiwan) display name.
    pub name_zh_tw: &'static str,
    /// Whether this theme uses a dark appearance.
    pub dark: bool,
    /// Behind cards and pages.
    pub frame_bg: String,
    /// Page of a note.
    pub editor_bg: String,
    /// Cards, menus and bars.
    pub popup_bg: String,
    /// Placeholders and other quiet fills.
    pub card_bg: String,
    /// Text, and controls.
    pub text: String,
    /// Secondary text.
    pub text_muted: String,
    /// Visible Markdown marks and finished tasks.
    pub text_dim: String,
    /// Text and icons on a button that is filled with the color of text.
    pub on_text: String,
    /// Hairlines.
    pub border: String,
    /// Errors and deletion.
    pub error: String,
    /// Dates that have passed.
    pub late: String,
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

/// What differs between light and dark.
struct Base {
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
}

fn theme(base: Base) -> MobileTheme {
    let solid = |c: u32| hex(Rgba::hex(c));
    let ink = |dark: f32, light: f32| {
        hex(Rgba::hex(base.text).alpha(if base.dark { dark } else { light }))
    };
    MobileTheme {
        id: base.id,
        name_zh_tw: base.name_zh_tw,
        dark: base.dark,
        frame_bg: solid(base.frame),
        editor_bg: solid(base.page),
        popup_bg: solid(base.popup),
        card_bg: solid(base.quiet),
        text: solid(base.text),
        text_muted: solid(base.muted),
        text_dim: solid(base.dim),
        on_text: solid(base.page),
        border: ink(0.12, 0.08),
        error: solid(base.alerts[4]),
        late: solid(base.late),
        code_inline: ink(0.14, 0.07),
        code_block: ink(0.07, 0.04),
        table_head: ink(0.08, 0.04),
        table_frame: ink(0.18, 0.14),
        table_line: ink(0.12, 0.08),
        quote_bar: ink(0.28, 0.2),
        highlight: hex(base.highlight),
        alerts: base.alerts.map(solid).to_vec(),
    }
}

/// The light and the dark appearance.
pub fn mobile_themes() -> Vec<MobileTheme> {
    vec![
        theme(Base {
            id: "day",
            name_zh_tw: "淺色",
            dark: false,
            frame: 0xf8f7f6,
            page: 0xffffff,
            popup: 0xffffff,
            quiet: 0xf1f0ef,
            text: 0x1a1b1d,
            muted: 0x6c6b69,
            dim: 0xaaa8a5,
            late: 0xbd4b00,
            highlight: Rgba::hex(0xffe600).alpha(0.65),
            alerts: [0x007aff, 0x00a838, 0xaf52de, 0xff7a00, 0xff3b30],
        }),
        theme(Base {
            id: "night",
            name_zh_tw: "深色",
            dark: true,
            frame: 0x171717,
            page: 0x242424,
            popup: 0x2b2b2b,
            quiet: 0x333332,
            text: 0xf5f4f3,
            muted: 0xa3a3a3,
            dim: 0x6e6e6e,
            late: 0xff9a52,
            highlight: Rgba::hex(0xffd60a).alpha(0.42),
            alerts: [0x0a84ff, 0x30d158, 0xbf5af2, 0xff9f0a, 0xff453a],
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_and_controls_are_nearly_neutral() {
        let themes = mobile_themes();
        assert_eq!(
            themes.iter().map(|t| t.dark).collect::<Vec<_>>(),
            [false, true]
        );
        for t in &themes {
            let neutral = [
                &t.frame_bg,
                &t.editor_bg,
                &t.popup_bg,
                &t.card_bg,
                &t.text,
                &t.text_muted,
                &t.text_dim,
                &t.on_text,
            ];
            for color in neutral {
                let channel = |at| u8::from_str_radix(&color[at..at + 2], 16).expect("hex");
                let channels = [channel(1), channel(3), channel(5)];
                let spread = channels.iter().max().zip(channels.iter().min());
                assert!(spread.is_some_and(|(a, b)| a - b <= 5), "{color}");
                assert!(color.ends_with("FF"), "opaque: {color}");
            }
        }
    }
}
