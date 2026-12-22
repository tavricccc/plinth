//! Notes as files for other apps, written with the exporters of the desktop.

use std::borrow::Cow;
use std::io;
use std::ops::Range;
use std::path::Path;

use plinth_markdown::properties::{self, Header};
use plinth_markdown::syntax::{MarkDelimiterKind, inspect_inline_syntax};
use plinth_markdown::{ParseOptions, parse};
use plinth_preview::export::html::{HtmlExportOptions, HtmlTheme, render_html};
use plinth_preview::export::markdown::{MarkdownExportOptions, write_markdown_bundle};
use plinth_theme::PaperTokens;

use crate::theme::hex;

const BODY_FONT: &str = "-apple-system, BlinkMacSystemFont, PingFang TC, Microsoft JhengHei, Noto Sans CJK TC, sans-serif";
const CODE_FONT: &str = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";

/// What the app shows and the page of the desktop does not have.
const STYLE: &str = "
html { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
mark { color: inherit; border-radius: 3px; padding: 0 0.15em; }
.math { font-family: var(--code-font); }
li:has(> input), li:has(> p > input) { list-style: none; }
li > input, li > p > input { margin: 0 0.5em 0 -1.4em; }
blockquote > :first-child { margin-top: 0; }
blockquote > :last-child { margin-bottom: 0; }
blockquote[class^=markdown-alert] { position: relative; padding-left: 2.7em; color: inherit; }
.alert { position: absolute; left: 0.8em; top: 0.25em; width: 1.2em; height: 1.2em; fill: none;
  stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
";
/// Names of the callouts in the app, and their icons.
const ALERTS: [(&str, &str, &str); 5] = [
    (
        "note",
        "備註",
        "<circle cx=\"12\" cy=\"12\" r=\"9.5\"/><path d=\"M12 11.5v5M12 7.7v0\"/>",
    ),
    (
        "tip",
        "提示",
        "<path d=\"M9.2 17.6 7.3 14.7a7 7 0 1 1 9.4 0l-1.9 2.9zM10.2 21.5h3.6\"/>",
    ),
    (
        "important",
        "重要",
        "<circle cx=\"12\" cy=\"12\" r=\"9.5\"/><path d=\"M12 7.2v5.4M12 16.4v0\"/>",
    ),
    (
        "warning",
        "警告",
        "<path d=\"M12 3l10 17.5H2zM12 9.5v4.1M12 17v0\"/>",
    ),
    (
        "caution",
        "注意",
        "<path d=\"M8 2.5h8l5.5 5.5v8L16 21.5H8L2.5 16V8zM12 7.2v5.4M12 16.4v0\"/>",
    ),
];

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
        theme: HtmlTheme {
            bg: "#ffffff",
            fg: &hex(colors.text),
            muted: &hex(colors.text_muted),
            accent: &hex(colors.alerts[0]),
            border: &hex(colors.border),
            code_bg: &hex(colors.code_block),
            quote_bg: &hex(colors.code_block),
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
    let source = plain_marks(&titled(text, title));
    let mut html = render_html(&source, title, &options).html;
    let style = format!("{STYLE}mark {{ background: {}; }}\n", hex(colors.highlight));
    for (id, name, icon) in ALERTS {
        let quote = format!("<blockquote class=\"markdown-alert-{id}\">");
        let icon = format!(
            "<svg class=\"alert\" role=\"img\" aria-label=\"{name}\" viewBox=\"0 0 24 24\">{icon}</svg>"
        );
        html = html.replace(&quote, &format!("{quote}\n{icon}"));
    }
    html = html.replacen("</style>", &format!("{style}</style>"), 1);
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(target, html)
}

/// Writes marks as HTML and leaves comments out: the page is made with a parser that knows neither
/// highlights nor bold text that touches Chinese punctuation, and would show comments.
fn plain_marks(text: &str) -> String {
    let mut edits: Vec<(Range<usize>, &str)> = Vec::new();
    let mut inline = |range: Range<usize>| {
        let syntax = inspect_inline_syntax(&text[range.clone()], ParseOptions::default());
        let moved = |r: &Range<usize>| range.start + r.start..range.start + r.end;
        let comments = &syntax.comments;
        for mark in &syntax.marks {
            let (open, close) = match mark.kind {
                MarkDelimiterKind::Bold => ("<strong>", "</strong>"),
                MarkDelimiterKind::Italic => ("<em>", "</em>"),
                MarkDelimiterKind::Strike => ("<del>", "</del>"),
                MarkDelimiterKind::Highlight => ("<mark>", "</mark>"),
                MarkDelimiterKind::Code => continue,
            };
            for (at, tag) in [(&mark.open, open), (&mark.close, close)] {
                if !comments.iter().any(|c| c.contains(&at.start)) {
                    edits.push((moved(at), tag));
                }
            }
        }
        edits.extend(comments.iter().map(|c| (moved(c), "")));
    };
    for leaf in parse(text).leaves {
        if leaf.prose {
            inline(leaf.range);
        } else if leaf.table {
            let mut at = leaf.range.start;
            for cell in text[leaf.range].split_inclusive(['|', '\n']) {
                inline(at..at + cell.len());
                at += cell.len();
            }
        }
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (range, tag) in edits {
        if range.start >= done {
            out.push_str(&text[done..range.start]);
            out.push_str(tag);
            done = range.end;
        }
    }
    out.push_str(&text[done..]);
    out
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
        let root = std::env::temp_dir().join(format!("plinth-export-{}", std::process::id()));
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
    fn marks_look_like_in_the_app_and_comments_stay_private() {
        assert_eq!(
            plain_marks(
                "他說**「好」**了 ==a *b*== %%my **secret**%%`==c==`\n\n```\n==d== %%e%%\n```\n"
            ),
            "他說<strong>「好」</strong>了 <mark>a <em>b</em></mark> `==c==`\n\n```\n==d== %%e%%\n```\n"
        );
        assert_eq!(
            plain_marks("| a | b |\n| - | - |\n| ==x== | %%y%% ~~z~~ |"),
            "| a | b |\n| - | - |\n| <mark>x</mark> |  <del>z</del> |"
        );
        let target = std::env::temp_dir().join(format!("plinth-alert-{}.html", std::process::id()));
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
