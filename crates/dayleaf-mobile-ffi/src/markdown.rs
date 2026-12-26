//! Document structure for reading mode, the outline and note metadata.

use dayleaf_markdown::from_html::parse_page;
use dayleaf_markdown::note_links::{WIKI_TARGET, embed_label, embedded_note};
use dayleaf_markdown::{
    Alert, Block, IMAGE_MARK, Inline, Markdown, Style, parse_with_line_breaks, words,
};
use serde::Serialize;

use crate::utf16::Utf16Index;

/// Complete parsed Markdown payload serialized to JSON for mobile clients.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedDocument {
    /// YAML `title`, or the first heading; empty if there is neither.
    pub title: String,
    /// CJK-aware word and character count.
    pub word_count: usize,
    /// Optional YAML frontmatter range and fields.
    pub frontmatter: Option<FrontmatterInfo>,
    /// Outline headings in document order.
    pub headings: Vec<HeadingItem>,
    /// Structured blocks for native Reading Mode.
    pub blocks: Vec<RenderedBlock>,
}

/// YAML frontmatter metadata block.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontmatterInfo {
    /// Start offset in UTF-16 code units.
    pub utf16_start: usize,
    /// End offset in UTF-16 code units.
    pub utf16_end: usize,
    /// Key-value properties extracted from YAML frontmatter.
    pub fields: Vec<FrontmatterField>,
}

/// Single YAML frontmatter key-value entry.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontmatterField {
    /// Property key.
    pub key: String,
    /// Property value rendered as display text.
    pub value: String,
}

/// Outline heading entry with UTF-16 jump range.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadingItem {
    /// Heading level (`1..=6`).
    pub level: u8,
    /// Plain heading text without `#` markers.
    pub text: String,
    /// Start offset of the heading in UTF-16 code units.
    pub utf16_start: usize,
    /// End offset of the heading in UTF-16 code units.
    pub utf16_end: usize,
}

/// Structured block for native `SwiftUI` Reading Mode.
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RenderedBlock {
    /// Heading block (`1..=6`).
    Heading {
        /// Heading level.
        level: u8,
        /// Inline styled runs.
        runs: Vec<RenderedRun>,
    },
    /// Paragraph block.
    Paragraph {
        /// Inline styled runs.
        runs: Vec<RenderedRun>,
    },
    /// Fenced or indented code block.
    Code {
        /// Language info string (may be empty).
        lang: String,
        /// Raw code text.
        text: String,
    },
    /// Blockquote or GitHub-style alert callout.
    Quote {
        /// Optional alert tag (`"NOTE"`, `"TIP"`, `"IMPORTANT"`, `"WARNING"`, `"CAUTION"`).
        alert: Option<&'static str>,
        /// Nested blocks.
        blocks: Vec<RenderedBlock>,
    },
    /// Ordered or unordered list.
    List {
        /// Starting number if ordered, `None` if unordered.
        start: Option<u64>,
        /// List items.
        items: Vec<RenderedListItem>,
    },
    /// Markdown table.
    Table {
        /// Column alignments (`"left"`, `"center"`, `"right"`, `"none"`).
        alignments: Vec<&'static str>,
        /// Rows of cells (each cell is inline runs).
        rows: Vec<Vec<Vec<RenderedRun>>>,
        /// Whether the first row is a header row.
        has_header: bool,
    },
    /// Display math block.
    Math {
        /// Raw LaTeX source.
        latex: String,
    },
    /// Horizontal thematic break.
    Rule,
}

/// Single list item in Reading Mode.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedListItem {
    /// Optional task checkbox state.
    pub checked: Option<bool>,
    /// UTF-16 offset of the checkbox marker in source (for tapping to toggle in Reading Mode).
    pub task_utf16: Option<usize>,
    /// Nested blocks inside this list item.
    pub blocks: Vec<RenderedBlock>,
}

/// Styled inline text segment for Reading Mode.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedRun {
    /// Text content of this run.
    pub text: String,
    /// Bold flag.
    pub strong: bool,
    /// Italic flag.
    pub emphasis: bool,
    /// Strikethrough flag.
    pub strike: bool,
    /// Inline code flag.
    pub code: bool,
    /// Highlighted mark flag.
    pub mark: bool,
    /// Superscript flag.
    pub sup: bool,
    /// Subscript flag.
    pub sub: bool,
    /// Inline math flag.
    pub math: bool,
    /// Link destination.
    pub link: Option<String>,
    /// Image URL; `text` is then the alternative text.
    pub image: Option<String>,
    /// Target of `![[note]]`; `text` is then what its card is called.
    pub embed: Option<String>,
}

impl RenderedRun {
    /// Text without any style.
    pub(crate) fn plain(text: String) -> Self {
        Self {
            text,
            strong: false,
            emphasis: false,
            strike: false,
            code: false,
            mark: false,
            sup: false,
            sub: false,
            math: false,
            link: None,
            image: None,
            embed: None,
        }
    }
}

/// Parses `text` into the structure shown outside the live editor, with its lines as they were typed.
pub fn parse_for_mobile(text: &str) -> ParsedDocument {
    document(text, &parse_with_line_breaks(text, true))
}

/// The HTML file `html` as a static page. Its positions are not those of the source.
pub fn parse_page_for_mobile(html: &str) -> ParsedDocument {
    let (text, page) = parse_page(html, is_beside_page);
    document(&text, &page)
}

/// Whether `url` leads to a file next to the page or below it.
fn is_beside_page(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    // `%2e`, `%2f` and `%5c` are `.`, `/` and `\`.
    !url.starts_with('/')
        && ![":", "\\", "%2e", "%2f", "%5c", "%3a"]
            .iter()
            .any(|part| url.contains(part))
        && url.split('/').all(|part| part != "..")
}

fn document(text: &str, doc: &Markdown) -> ParsedDocument {
    let utf16 = Utf16Index::new(text);

    let frontmatter = doc
        .properties
        .as_ref()
        .map(|(end, fields)| FrontmatterInfo {
            utf16_start: 0,
            utf16_end: utf16.utf16(*end),
            fields: fields
                .iter()
                .map(|field| FrontmatterField {
                    key: field.name.clone(),
                    value: field.display.clone(),
                })
                .collect(),
        });
    let mut headings = Vec::new();
    let mut blocks = Vec::with_capacity(doc.blocks.len());
    for (block, range) in doc.blocks.iter().zip(&doc.ranges) {
        if let Block::Heading(level, inline) = block {
            headings.push(HeadingItem {
                level: *level,
                text: inline.text.replace(IMAGE_MARK, "").trim().to_owned(),
                utf16_start: utf16.utf16(range.start),
                utf16_end: utf16.utf16(range.end),
            });
        }
        blocks.push(convert_block(block, range.start, &utf16));
    }
    let title = frontmatter
        .iter()
        .flat_map(|info| &info.fields)
        .find(|field| field.key.eq_ignore_ascii_case("title"))
        .map(|field| field.value.trim())
        .filter(|title| !title.is_empty())
        .or_else(|| headings.first().map(|heading| heading.text.as_str()))
        .unwrap_or_default()
        .to_owned();

    ParsedDocument {
        title,
        word_count: words::count([text]),
        frontmatter,
        headings,
        blocks,
    }
}

fn convert_block(block: &Block, block_start: usize, utf16: &Utf16Index) -> RenderedBlock {
    match block {
        Block::Heading(level, inline) => RenderedBlock::Heading {
            level: *level,
            runs: convert_inline(inline),
        },
        Block::Paragraph(inline) => RenderedBlock::Paragraph {
            runs: convert_inline(inline),
        },
        Block::Code { lang, text, .. } => RenderedBlock::Code {
            lang: lang.clone(),
            text: text.clone(),
        },
        Block::Quote(alert, children) => RenderedBlock::Quote {
            alert: alert.map(Alert::tag),
            blocks: children
                .iter()
                .map(|b| convert_block(b, block_start, utf16))
                .collect(),
        },
        Block::List(start, items) => RenderedBlock::List {
            start: *start,
            items: items
                .iter()
                .map(|item| RenderedListItem {
                    checked: item.task,
                    task_utf16: item
                        .task
                        .map(|_| utf16.utf16(block_start.saturating_add(item.task_source))),
                    blocks: item
                        .blocks
                        .iter()
                        .map(|b| convert_block(b, block_start, utf16))
                        .collect(),
                })
                .collect(),
        },
        Block::Table(aligns, rows, has_header) => RenderedBlock::Table {
            alignments: aligns
                .iter()
                .map(|a| match a {
                    dayleaf_markdown::Align::Left => "left",
                    dayleaf_markdown::Align::Center => "center",
                    dayleaf_markdown::Align::Right => "right",
                    dayleaf_markdown::Align::None => "none",
                })
                .collect(),
            rows: rows
                .iter()
                .map(|row| row.iter().map(convert_inline).collect())
                .collect(),
            has_header: *has_header,
        },
        Block::Math(latex, _) => RenderedBlock::Math {
            latex: latex.clone(),
        },
        Block::Rule(_) => RenderedBlock::Rule,
        Block::Footnote(_, children) => RenderedBlock::Quote {
            alert: None,
            blocks: children
                .iter()
                .map(|b| convert_block(b, block_start, utf16))
                .collect(),
        },
        Block::Details {
            summary,
            blocks: children,
            ..
        } => {
            let mut inner = vec![RenderedBlock::Paragraph {
                runs: convert_inline(summary),
            }];
            inner.extend(
                children
                    .iter()
                    .map(|b| convert_block(b, block_start, utf16)),
            );
            RenderedBlock::Quote {
                alert: None,
                blocks: inner,
            }
        }
    }
}

fn convert_inline(inline: &Inline) -> Vec<RenderedRun> {
    let mut out: Vec<RenderedRun> = Vec::with_capacity(inline.runs.len());
    let mut images = inline.images.iter();
    for (range, style) in inline.runs() {
        let run = |text: &str| RenderedRun {
            text: text.to_owned(),
            strong: style.has(Style::STRONG),
            emphasis: style.has(Style::EMPHASIS),
            strike: style.has(Style::STRIKE),
            code: style.has(Style::CODE),
            mark: style.has(Style::MARK),
            sup: style.has(Style::SUP) || style.has(Style::NOTE),
            sub: style.has(Style::SUB),
            math: style.has(Style::MATH),
            link: usize::from(style.link)
                .checked_sub(1)
                .and_then(|i| inline.links.get(i))
                .map(|url| url.strip_prefix(WIKI_TARGET).unwrap_or(url).to_owned()),
            image: None,
            embed: None,
        };
        // Images are single placeholder characters: each becomes a run of its own.
        for (i, text) in inline.text[range].split(IMAGE_MARK).enumerate() {
            if i > 0
                && let Some(image) = images.next()
            {
                out.push(if image.wiki && embedded_note(&image.url).is_some() {
                    let is_named = !image.alt.is_empty() && image.alt != image.url;
                    RenderedRun {
                        embed: Some(image.url.clone()),
                        ..run(if is_named {
                            &image.alt
                        } else {
                            embed_label(&image.url)
                        })
                    }
                } else {
                    RenderedRun {
                        image: Some(image.url.clone()),
                        ..run(&image.alt)
                    }
                });
            }
            if !text.is_empty() {
                out.push(run(text));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_title_outline_and_word_count() {
        let doc =
            parse_for_mobile("---\ntitle: 靈感\n---\n\n# 寫作 🐈\n\n這是**粗體**。\n\n## 二\n");
        assert_eq!(doc.title, "靈感");
        assert_eq!(doc.headings.len(), 2);
        assert_eq!(doc.headings[1].utf16_start, 39);
        assert!(doc.word_count >= 7);
        assert_eq!(parse_for_mobile("## 只有標題").title, "只有標題");
        assert_eq!(parse_for_mobile("").title, "");
    }

    #[test]
    fn tasks_keep_their_source_position_and_images_their_url() {
        let text = "貓 ![圖](a.png) 尾\n\n- [x] 完成\n";
        let doc = parse_for_mobile(text);
        let RenderedBlock::Paragraph { runs } = &doc.blocks[0] else {
            panic!("expected paragraph");
        };
        assert_eq!(runs[1].image.as_deref(), Some("a.png"));
        assert_eq!(runs[1].text, "圖");
        assert_eq!(runs[2].text, " 尾");
        let RenderedBlock::List { items, .. } = &doc.blocks[1] else {
            panic!("expected list");
        };
        let at = items[0].task_utf16.expect("task position");
        assert_eq!(text.encode_utf16().nth(at), Some(u16::from(b'[')));
    }

    #[test]
    fn pages_only_show_pictures_beside_them() {
        let doc = parse_page_for_mobile(
            "<title>報告</title><p><img src='a/b.png'><img src='../c.png'><img src='%2e%2e/c.png'>\
             <img src='//a.dev/d.png'><img src='https://a.dev/e.png'></p><script>f()</script>",
        );
        assert_eq!(doc.title, "報告");
        let RenderedBlock::Paragraph { runs } = &doc.blocks[1] else {
            panic!("expected paragraph");
        };
        let images: Vec<_> = runs.iter().filter_map(|run| run.image.as_deref()).collect();
        assert_eq!(images, ["a/b.png"]);
        assert_eq!(doc.blocks.len(), 2);
    }

    #[test]
    fn links_to_notes_carry_nothing_but_their_target() {
        let doc = parse_for_mobile("[[筆記#一|別名]]\n");
        let RenderedBlock::Paragraph { runs } = &doc.blocks[0] else {
            panic!("expected paragraph");
        };
        assert_eq!(runs[0].link.as_deref(), Some("筆記#一"));
    }

    #[test]
    fn embedded_notes_are_told_from_pictures() {
        let doc = parse_for_mobile("![[a/會議#結論]] ![[二.md|別名]] ![[圖.png]] ![[v1.2 計畫]]\n");
        let RenderedBlock::Paragraph { runs } = &doc.blocks[0] else {
            panic!("expected paragraph");
        };
        let found: Vec<_> = runs
            .iter()
            .filter(|run| run.embed.is_some() || run.image.is_some())
            .map(|run| (run.text.as_str(), run.embed.as_deref()))
            .collect();
        assert_eq!(found[0], ("會議", Some("a/會議#結論")));
        assert_eq!(found[1], ("別名", Some("二.md")));
        assert_eq!(found[2].1, None);
        assert_eq!(found[3], ("v1.2 計畫", Some("v1.2 計畫")));
    }

    #[test]
    fn json_uses_the_field_names_swift_decodes() {
        let json = serde_json::to_string(&parse_for_mobile("| a |\n| - |\n| b |\n")).unwrap();
        assert!(json.contains("\"hasHeader\":true"), "{json}");
        assert!(json.contains("\"wordCount\""), "{json}");
    }
}
