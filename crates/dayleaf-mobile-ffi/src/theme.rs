//! Colors of the mobile app.
//!
//! Derived directly from [`dayleaf_theme::PaperTokens`] so iOS and desktop
//! always share the exact same surfaces and semantic colors.

use dayleaf_theme::{Palette, PaperTokens, Rgba};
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
    /// Bar beside a quote.
    pub quote_bar: String,
    /// Thematic breaks.
    pub rule: String,
    /// Background of highlighted text.
    pub highlight: String,
    /// Note, tip, important, warning and caution.
    pub alerts: Vec<String>,
    /// Source code: plain, keyword, builtin, string, number, comment, function, heading, property.
    /// The kinds of [`crate::typst::Colour`] count from 0 in this order.
    pub syntax: Vec<String>,
}

/// `#RRGGBBAA`.
pub(crate) fn hex(c: Rgba) -> String {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        byte(c.r),
        byte(c.g),
        byte(c.b),
        byte(c.a)
    )
}

fn from_tokens(t: &PaperTokens) -> MobileTheme {
    let code = Palette::for_dark(t.dark);
    MobileTheme {
        id: t.id,
        name_zh_tw: t.name_zh_tw,
        dark: t.dark,
        frame_bg: hex(t.frame_bg),
        editor_bg: hex(t.editor_bg),
        popup_bg: hex(t.popup_bg),
        card_bg: hex(t.card_bg),
        text: hex(t.text),
        text_muted: hex(t.text_muted),
        text_dim: hex(t.text_dim),
        on_text: hex(t.on_text),
        border: hex(t.border),
        error: hex(t.error),
        late: hex(t.late),
        code_inline: hex(t.code_inline),
        code_block: hex(t.code_block),
        table_head: hex(t.table_head),
        table_frame: hex(t.table_frame),
        table_line: hex(t.table_line),
        quote_bar: hex(t.quote_bar),
        rule: hex(t.rule),
        highlight: hex(t.highlight),
        alerts: t.alerts.map(hex).to_vec(),
        syntax: [
            code.syntax_text,
            code.syntax_keyword,
            code.syntax_builtin,
            code.syntax_string,
            code.syntax_number,
            code.syntax_comment,
            code.syntax_function,
            code.syntax_decorator,
            code.syntax_property,
        ]
        .map(hex)
        .to_vec(),
    }
}

/// The light and the dark appearance.
pub fn mobile_themes() -> Vec<MobileTheme> {
    vec![
        from_tokens(PaperTokens::for_dark(false)),
        from_tokens(PaperTokens::for_dark(true)),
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
                assert!(spread.is_some_and(|(a, b)| a - b <= 15), "{color}");
                assert!(
                    channels[1] >= channels[0].max(channels[2]),
                    "leans to green: {color}"
                );
                assert!(color.ends_with("FF"), "opaque: {color}");
            }
        }
    }
}
