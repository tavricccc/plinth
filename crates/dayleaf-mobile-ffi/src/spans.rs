//! Styling for the live editor: which ranges are styled, and which Markdown markers are hidden
//! until the caret touches the construct they belong to.

use std::ops::Range;

use dayleaf_markdown::note_links::{embed_label, embedded_note};
use dayleaf_markdown::syntax::{MarkDelimiterKind, RawInlineSyntax};
use dayleaf_markdown::{Alert, Block, LeafRange, Markdown, enter};

use crate::last::{self, Note};
use crate::utf16::Utf16Index;

/// What a [`Span`] means. The numeric values are part of the C ABI (see `dayleaf_mobile.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Kind {
    /// Heading line; `a` is the level.
    Heading = 1,
    /// Bold text.
    Strong = 2,
    /// Italic text.
    Emphasis = 3,
    /// Struck-through text.
    Strike = 4,
    /// Highlighted text.
    Highlight = 5,
    /// Inline code.
    Code = 6,
    /// Link text.
    Link = 7,
    /// Inline or display math source.
    Math = 8,
    /// Image syntax; `a..b` is the URL.
    Image = 9,
    /// Code block, including its fence lines.
    CodeBlock = 10,
    /// Quoted line; `a` is the nesting depth.
    Quote = 11,
    /// YAML front matter.
    FrontMatter = 12,
    /// Thematic break.
    Rule = 13,
    /// Table source.
    Table = 14,
    /// Text of a completed task.
    TaskDone = 15,
    /// Blank line that only separates two blocks.
    Separator = 16,
    /// Line of a callout; `a` is its kind (note, tip, important, warning, caution), `b` is 1 for
    /// the line with the `[!NOTE]` tag.
    Alert = 17,
    /// Marker hidden until the caret touches `a..b`.
    Marker = 20,
    /// Quote or heading prefix, always hidden: the line shows it by its looks, and Backspace at the
    /// start of the text removes it.
    Hidden = 21,
    /// Bullet marker with its spacing; `a` is the indent in columns.
    Bullet = 22,
    /// Ordered list marker with its spacing; `a` is the indent in columns.
    Ordered = 23,
    /// Task marker through the space after the checkbox; `a` is the indent in columns, `b` is 1
    /// when checked.
    Task = 24,
    /// What the card of `![[note]]` is called; `a..b` is the target.
    Embed = 25,
    /// Part of the source of a Typst document; `a` is its colour, see [`crate::typst::Colour`].
    Token = 26,
}

/// One styled range in UTF-16 code units; the meaning of `a` and `b` depends on `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// Meaning of the range.
    pub kind: Kind,
    /// Start offset.
    pub start: usize,
    /// End offset (exclusive).
    pub end: usize,
    /// First extra value.
    pub a: usize,
    /// Second extra value.
    pub b: usize,
}

struct Collector<'a> {
    text: &'a str,
    index: Utf16Index,
    out: Vec<Span>,
}

impl Collector<'_> {
    fn push(&mut self, kind: Kind, range: Range<usize>, a: usize, b: usize) {
        let (start, end) = (self.index.utf16(range.start), self.index.utf16(range.end));
        if start < end {
            self.out.push(Span {
                kind,
                start,
                end,
                a,
                b,
            });
        }
    }

    fn marker(&mut self, range: Range<usize>, construct: &Range<usize>) {
        let (a, b) = (
            self.index.utf16(construct.start),
            self.index.utf16(construct.end),
        );
        self.push(Kind::Marker, range, a, b);
    }

    fn inline(&mut self, syntax: &RawInlineSyntax, base: usize) {
        let at = |r: &Range<usize>| base + r.start..base + r.end;
        for mark in &syntax.marks {
            let construct = base + mark.open.start..base + mark.close.end;
            let kind = match mark.kind {
                MarkDelimiterKind::Bold => Kind::Strong,
                MarkDelimiterKind::Italic => Kind::Emphasis,
                MarkDelimiterKind::Strike => Kind::Strike,
                MarkDelimiterKind::Highlight => Kind::Highlight,
                MarkDelimiterKind::Code => Kind::Code,
            };
            self.push(kind, base + mark.open.end..base + mark.close.start, 0, 0);
            self.marker(at(&mark.open), &construct);
            self.marker(at(&mark.close), &construct);
        }
        for link in &syntax.links {
            let full = at(&link.full);
            let label = if link.editable {
                at(&link.text)
            } else {
                wiki_label(self.text, &full).unwrap_or_else(|| full.clone())
            };
            self.push(Kind::Link, label.clone(), 0, 0);
            self.marker(full.start..label.start, &full);
            self.marker(label.end..full.end, &full);
        }
        for math in &syntax.maths {
            let (full, tex) = (at(&math.full), at(&math.tex));
            self.push(Kind::Math, tex.clone(), 0, 0);
            self.marker(full.start..tex.start, &full);
            self.marker(tex.end..full.end, &full);
        }
        for image in &syntax.images {
            let full = at(&image.full);
            if let Some((label, target)) = embed_parts(self.text, &full) {
                let (a, b) = (self.index.utf16(target.start), self.index.utf16(target.end));
                self.push(Kind::Embed, label.clone(), a, b);
                self.marker(full.start..label.start, &full);
                self.marker(label.end..full.end, &full);
                continue;
            }
            let Some((alt, url)) = image_parts(self.text, &full) else {
                continue;
            };
            let (a, b) = (self.index.utf16(url.start), self.index.utf16(url.end));
            self.push(Kind::Image, full.clone(), a, b);
            self.marker(full.start..alt.start, &full);
            self.marker(alt.end..full.end, &full);
        }
    }

    /// Block markers of one line outside code, math, tables and front matter.
    fn line(&mut self, line: &str, start: usize) {
        let (quote, _) = enter::margins(line);
        if quote > 0 {
            let depth = line[..quote].matches('>').count();
            self.push(Kind::Quote, start..start + line.len(), depth, 0);
            self.push(Kind::Hidden, start..start + quote, 0, 0);
        }
        let body = enter::body_start(line);
        if let Some(prefix) = enter::list_prefix(line) {
            let (_, indent) = enter::margin_columns(line);
            let marker = start + quote..start + body;
            if enter::task_body_start(line).is_some() {
                let checked = line[..body].contains(['x', 'X']);
                self.push(Kind::Task, marker, indent, usize::from(checked));
                if checked {
                    self.push(Kind::TaskDone, start + body..start + line.len(), 0, 0);
                }
            } else if line[prefix.start..].starts_with(|c: char| c.is_ascii_digit()) {
                self.push(Kind::Ordered, marker, indent, 0);
            } else {
                self.push(Kind::Bullet, marker, indent, 0);
            }
        }
        if let Some(len) = enter::atx_heading_prefix_len(&line[body..]) {
            let level = line[body..body + len].matches('#').count();
            let heading = start + body;
            self.push(Kind::Heading, heading..start + line.len(), level, 0);
            self.push(Kind::Hidden, heading..heading + len, 0, 0);
        }
    }

    /// Lines of the callouts at the top level.
    fn alerts(&mut self, doc: &Markdown) {
        for (block, range) in doc.blocks.iter().zip(&doc.ranges) {
            let Block::Quote(Some(alert), _) = block else {
                continue;
            };
            let Some(source) = self.text.get(range.clone()) else {
                continue;
            };
            let kind = Alert::ALL.iter().position(|a| a == alert).unwrap_or(0);
            let mut start = range.start;
            for (i, raw) in source.split_inclusive('\n').enumerate() {
                let end = start + raw.trim_end().len();
                self.push(Kind::Alert, start..end, kind, usize::from(i == 0));
                if i == 0 {
                    let tag = start + enter::margins(raw).0;
                    self.marker(tag..end, &(start..end));
                }
                start += raw.len();
            }
        }
    }

    /// A leaf that is not prose: code, math, rule, table or HTML.
    fn verbatim(&mut self, leaf: &LeafRange) {
        let source = &self.text[leaf.range.clone()];
        let trimmed = source.trim_end();
        let range = leaf.range.start..leaf.range.start + trimmed.len();
        if leaf.table {
            self.push(Kind::Table, range, 0, 0);
        } else if trimmed.starts_with("$$") {
            self.push(Kind::Math, range, 0, 0);
        } else if is_rule(trimmed) {
            self.push(Kind::Rule, range.clone(), 0, 0);
            self.marker(range.clone(), &range);
        } else {
            self.push(Kind::CodeBlock, range.clone(), 0, 0);
            let fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
            if let (true, Some(first)) = (fence, trimmed.find('\n')) {
                self.marker(range.start..range.start + first, &range);
                let last = trimmed.rfind('\n').map_or(0, |i| i + 1);
                let closing = trimmed[last..].trim_start();
                if closing.starts_with("```") || closing.starts_with("~~~") {
                    self.marker(range.start + last..range.end, &range);
                }
            }
        }
    }
}

/// Computes all styled ranges of `text`, sorted by start.
pub fn spans(text: &str) -> Vec<Span> {
    last::with(text, |note| spans_of(text, note))
}

fn spans_of(text: &str, note: &mut Note) -> Vec<Span> {
    let doc = &note.doc;
    let body = doc.properties.as_ref().map_or(0, |(end, _)| *end);
    let mut c = Collector {
        text,
        index: Utf16Index::new(text),
        out: Vec::new(),
    };
    c.push(Kind::FrontMatter, 0..body, 0, 0);

    for (range, syntax) in note.inline(body) {
        c.inline(syntax, range.start);
    }
    let doc = &note.doc;
    for leaf in &doc.leaves {
        if !leaf.prose && leaf.range.start >= body {
            c.verbatim(leaf);
        }
    }

    c.alerts(doc);

    let mut verbatim = doc.leaves.iter().filter(|leaf| !leaf.prose).peekable();
    let mut start = 0;
    let mut blanks = 0;
    for raw in text.split_inclusive('\n') {
        let end = start + raw.len();
        while verbatim.next_if(|leaf| leaf.range.end <= start).is_some() {}
        let inside = start < body || verbatim.peek().is_some_and(|leaf| leaf.range.start < end);
        let line = raw.trim_end_matches(['\n', '\r']);
        if inside {
            blanks = 0;
        } else if line.trim().is_empty() {
            // Enter opens a paragraph with a blank line in between: only every other line of a
            // blank run is a paragraph of its own.
            if blanks % 2 == 0 && start > 0 {
                c.push(Kind::Separator, start..end, 0, 0);
            }
            blanks += 1;
        } else {
            blanks = 0;
            c.line(line, start);
        }
        start = end;
    }

    let mut out = c.out;
    out.sort_by_key(|s| (s.start, std::cmp::Reverse(s.end), s.kind as u32));
    out
}

fn is_rule(text: &str) -> bool {
    text.chars().filter(|c| !c.is_whitespace()).count() >= 3
        && ['-', '*', '_'].iter().any(|&mark| {
            text.chars()
                .filter(|c| !c.is_whitespace())
                .all(|c| c == mark)
        })
}

/// Visible part of `[[target]]` or `[[target|label]]`.
fn wiki_label(text: &str, full: &Range<usize>) -> Option<Range<usize>> {
    let inner = text
        .get(full.clone())?
        .strip_prefix("[[")?
        .strip_suffix("]]")?;
    let label = inner.rfind('|').map_or(0, |at| at + 1);
    (label < inner.len()).then(|| full.start + 2 + label..full.end - 2)
}

/// Label and target of `![[target]]` or `![[target|label]]` that names a note.
fn embed_parts(text: &str, full: &Range<usize>) -> Option<(Range<usize>, Range<usize>)> {
    let inner = text
        .get(full.clone())?
        .strip_prefix("![[")?
        .strip_suffix("]]")?;
    let start = full.start + 3;
    let target = inner.split('|').next().unwrap_or_default();
    embedded_note(target)?;
    let label = embed_label(inner);
    let at = start + (label.as_ptr() as usize - inner.as_ptr() as usize);
    Some((at..at + label.len(), start..start + target.len()))
}

/// Alt text and URL of `![alt](url "title")`.
fn image_parts(text: &str, full: &Range<usize>) -> Option<(Range<usize>, Range<usize>)> {
    let source = text.get(full.clone())?;
    let inner = source.strip_prefix("![")?.strip_suffix(')')?;
    let split = inner.rfind("](")?;
    let url = &inner[split + 2..];
    let url_len = url.find([' ', '\t', '\n']).unwrap_or(url.len());
    let base = full.start + 2;
    Some((
        base..base + split,
        base + split + 2..base + split + 2 + url_len,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `kind: source text` of every span, for readable assertions.
    fn dump(text: &str) -> Vec<(Kind, String)> {
        let units: Vec<u16> = text.encode_utf16().collect();
        spans(text)
            .into_iter()
            .map(|s| {
                (
                    s.kind,
                    String::from_utf16(&units[s.start..s.end]).expect("span on char boundary"),
                )
            })
            .collect()
    }

    fn of(text: &str, kind: Kind) -> Vec<String> {
        dump(text)
            .into_iter()
            .filter(|(k, _)| *k == kind)
            .map(|(_, s)| s)
            .collect()
    }

    #[test]
    fn inline_markers_carry_their_construct() {
        let text = "貓🐈 **粗體** 和 [連結](https://a.tw) `碼`\n";
        assert_eq!(of(text, Kind::Strong), ["粗體"]);
        assert_eq!(of(text, Kind::Link), ["連結"]);
        assert_eq!(of(text, Kind::Code), ["碼"]);
        assert_eq!(
            of(text, Kind::Marker),
            ["**", "**", "[", "](https://a.tw)", "`", "`"]
        );
        let first = spans(text)
            .into_iter()
            .find(|s| s.kind == Kind::Marker)
            .expect("marker");
        assert_eq!((first.a, first.b), (4, 10));
    }

    #[test]
    fn block_markers_are_found_per_line() {
        let text = "# 標題\n\n- 一\n  - [x] 二\n1. 三\n\n> 引用\n> # 內\n";
        assert_eq!(of(text, Kind::Heading), ["# 標題", "# 內"]);
        assert_eq!(of(text, Kind::Bullet), ["- "]);
        assert_eq!(of(text, Kind::Task), ["  - [x] "]);
        assert_eq!(of(text, Kind::TaskDone), ["二"]);
        assert_eq!(of(text, Kind::Ordered), ["1. "]);
        assert_eq!(of(text, Kind::Hidden), ["# ", "> ", "> ", "# "]);
    }

    #[test]
    fn code_math_and_front_matter_are_not_parsed_as_prose() {
        let text = "---\ntitle: a\n---\n\n```rs\n- **x**\n# y\n```\n\n---\n\n$$\n- a\n$$\n\n| a | b |\n| - | - |\n";
        for kind in [Kind::Bullet, Kind::Heading, Kind::Strong] {
            assert!(of(text, kind).is_empty(), "{kind:?}");
        }
        assert_eq!(of(text, Kind::CodeBlock), ["```rs\n- **x**\n# y\n```"]);
        assert_eq!(of(text, Kind::Marker), ["```rs", "```", "---"]);
        assert_eq!(of(text, Kind::Rule).len(), 1);
        assert_eq!(of(text, Kind::Table).len(), 1);
        assert_eq!(of(text, Kind::FrontMatter).len(), 1);
    }

    #[test]
    fn images_and_wiki_links_expose_their_parts() {
        let text = "![圖](assets/a.png)\n\n[[筆記|別名]] [[單純]]\n";
        let image = spans(text)
            .into_iter()
            .find(|s| s.kind == Kind::Image)
            .expect("image");
        let units: Vec<u16> = text.encode_utf16().collect();
        assert_eq!(
            String::from_utf16_lossy(&units[image.a..image.b]),
            "assets/a.png"
        );
        assert_eq!(of(text, Kind::Link), ["別名", "單純"]);
    }

    #[test]
    fn embedded_notes_expose_label_and_target() {
        let text = "貓 ![[專案/會議.md#結論]] ![[二|別名]] ![[圖.png]]\n";
        let units: Vec<u16> = text.encode_utf16().collect();
        let targets: Vec<_> = spans(text)
            .into_iter()
            .filter(|s| s.kind == Kind::Embed)
            .map(|s| String::from_utf16_lossy(&units[s.a..s.b]))
            .collect();
        assert_eq!(of(text, Kind::Embed), ["會議", "別名"]);
        assert_eq!(targets, ["專案/會議.md#結論", "二"]);
        assert_eq!(
            of(text, Kind::Marker),
            ["![[專案/", ".md#結論]]", "![[二|", "]]"]
        );
    }

    #[test]
    fn callouts_are_marked_line_by_line() {
        let text = "> 引\n\n> [!WARNING]\n> 小心\n\n尾\n";
        let found: Vec<_> = spans(text)
            .into_iter()
            .filter(|s| s.kind == Kind::Alert)
            .map(|s| (s.start, s.end, s.a, s.b))
            .collect();
        assert_eq!(found, [(5, 17, 3, 1), (18, 22, 3, 0)]);
        assert_eq!(of(text, Kind::Marker), ["[!WARNING]"]);
    }

    #[test]
    fn only_separating_blank_lines_are_marked() {
        let starts: Vec<usize> = spans("a\n\nb\n\n\n\nc")
            .into_iter()
            .filter(|s| s.kind == Kind::Separator)
            .map(|s| s.start)
            .collect();
        assert_eq!(starts, [2, 5, 7]);
    }

    #[test]
    fn unfinished_input_never_panics() {
        let text = "# \n- \n- [ ]\n> \n```\n**a\n[b](\n![](\n$$\n|a|\n\u{FFFC}🐈‍⬛\r\n[[|]]\n---";
        let ends: Vec<usize> = text
            .char_indices()
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect();
        for &end in &ends {
            spans(&text[..end]);
            spans(&text[end..]);
        }
    }
}
