//! Notes as files for other apps, written with the exporters of the desktop.

use std::borrow::Cow;
use std::io;
use std::path::Path;

use dayleaf_markdown::ParseOptions;
use dayleaf_markdown::properties::{self, Header};
use dayleaf_preview::export::html::{HtmlExportOptions, HtmlTheme, render_html};
use dayleaf_preview::export::markdown::{MarkdownExportOptions, write_markdown_bundle};
use dayleaf_theme::PaperTokens;

use crate::theme::hex;

const BODY_FONT: &str = "-apple-system, BlinkMacSystemFont, PingFang TC, Microsoft JhengHei, Noto Sans CJK TC, sans-serif";
const CODE_FONT: &str = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";

/// Names of the callouts in the app.
const ALERT_NAMES: [&str; 5] = ["備註", "提示", "重要", "警告", "注意"];

/// Writes `text` to `target`: a page with its pictures inside for the extension `html`, otherwise
/// Markdown with the pictures in a folder beside it. `folder` is where the note is.
///
/// # Errors
///
/// Returns the error of a picture that cannot be copied or a file that cannot be written.
pub fn write(text: &str, title: &str, folder: &Path, target: &Path) -> io::Result<()> {
    if target.extension().is_some_and(|e| e == "html") {
        write_html(text, title, folder, target)
    } else {
        write_markdown_bundle(
            text,
            target,
            &MarkdownExportOptions {
                source_dir: Some(folder),
                strip_front_matter: false,
                rewrite_wikilinks: false,
                assets_dir_name: "assets",
            },
        )
        .map(drop)
    }
}

/// Always in the light colors, because what is shared is mostly printed or read elsewhere.
fn write_html(text: &str, title: &str, folder: &Path, target: &Path) -> io::Result<()> {
    let colors = PaperTokens::for_dark(false);
    let options = HtmlExportOptions {
        title,
        source_dir: Some(folder),
        inline_assets: true,
        // The app shows lines as they were typed.
        preserve_line_breaks: true,
        parse_options: ParseOptions::default(),
        alert_names: ALERT_NAMES,
        theme: HtmlTheme {
            bg: "#ffffff",
            fg: &hex(colors.text),
            muted: &hex(colors.text_muted),
            accent: &hex(colors.alerts[0]),
            border: &hex(colors.border),
            code_bg: &hex(colors.code_block),
            highlight: &hex(colors.highlight),
            body_font: BODY_FONT,
            code_font: CODE_FONT,
            base_size: 16.0,
            line_height: 1.7,
            letter_spacing: 0.0,
            first_line_indent: 0,
            text_direction: "auto",
            content_width: 720.0,
            page_size_css: "A4",
        },
    };
    let html = render_html(&titled(text, title), title, &options).html;
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(target, html)
}

/// Puts the name of the note on top, unless the note starts with a title of its own.
fn titled<'a>(text: &'a str, title: &str) -> Cow<'a, str> {
    let start = match properties::header(text) {
        Header::Valid { end, .. } => end,
        Header::Absent | Header::Unsupported => 0,
    };
    let (header, body) = text.split_at(start);
    if body.trim_start().starts_with("# ") {
        return text.into();
    }
    let mut escaped = String::with_capacity(title.len());
    for c in title.chars() {
        if c.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    format!("{header}# {escaped}\n\n{body}").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_along_and_the_note_gets_a_title() {
        let root = std::env::temp_dir().join(format!("dayleaf-export-{}", std::process::id()));
        let note = root.join("note");
        std::fs::create_dir_all(&note).unwrap();
        std::fs::write(note.join("a.png"), b"png").unwrap();
        let text = "---\nday: 1\n---\n\none\ntwo\n\n![](a.png)\n";

        let page = root.join("out/page.html");
        write(text, "a*b*", &note, &page).unwrap();
        let html = std::fs::read_to_string(&page).unwrap();
        assert!(html.contains("<h1>a*b*</h1>"), "{html}");
        assert!(html.contains("one<br />\ntwo"));
        assert!(html.contains("data:image/png;base64,cG5n"));
        assert!(!html.contains("day: 1"));

        let copy = root.join("out/note.md");
        write(text, "note", &note, &copy).unwrap();
        let markdown = std::fs::read_to_string(&copy).unwrap();
        assert!(markdown.starts_with("---\nday: 1\n---\n\none\ntwo\n"));
        assert!(markdown.contains("assets/a.png"), "{markdown}");
        assert_eq!(
            std::fs::read(root.join("out/assets/a.png")).unwrap(),
            b"png"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn callouts_are_named_in_the_language_of_the_app() {
        let target =
            std::env::temp_dir().join(format!("dayleaf-alert-{}.html", std::process::id()));
        write("> [!TIP]\n> x", "t", Path::new("."), &target).unwrap();
        let html = std::fs::read_to_string(&target).unwrap();
        std::fs::remove_file(&target).unwrap();
        assert!(html.contains("aria-label=\"提示\""), "{html}");
        assert!(html.contains("</svg>\n<p>x</p>"), "{html}");
    }

    #[test]
    fn a_title_of_its_own_stays_the_only_one() {
        assert_eq!(titled("\n# x", "y"), "\n# x");
        assert_eq!(titled("#tag", "y"), "# y\n\n#tag");
        assert_eq!(titled("---\na: 1\n---\n# x", "y"), "---\na: 1\n---\n# x");
    }
}
