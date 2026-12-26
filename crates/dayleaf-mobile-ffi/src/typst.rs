//! Typst documents: their source in the editor, and the pages that are made of it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use dayleaf_markdown::words;
use dayleaf_syntax::{Language, LineState, Token, TokenKind, highlight_line};
use dayleaf_typst::{Engine, Excerpt, Fonts, Format, Place, Reason, Spot, Target};
use serde::Serialize;

use crate::edit::{Edit, Plan};
use crate::markdown::{HeadingItem, ParsedDocument, RenderedBlock, RenderedListItem, RenderedRun};
use crate::spans::{Kind, Span};
use crate::utf16::Utf16Index;

/// Longer lines are not coloured, as on the desktop.
const LONGEST_LINE: usize = 10_000;

/// The colours of a [`Kind::Token`]; their numbers are places in `MobileTheme::syntax`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Colour {
    /// Keywords, and the marks of lists.
    Keyword = 1,
    /// Names that Typst brings along.
    Builtin = 2,
    /// Strings and raw text.
    Text = 3,
    /// Numbers and escaped characters.
    Number = 4,
    /// Comments.
    Comment = 5,
    /// Calls.
    Function = 6,
    /// Names of arguments, variables and labels.
    Property = 8,
}

fn language() -> &'static Language {
    static TYPST: OnceLock<&'static Language> = OnceLock::new();
    TYPST.get_or_init(|| dayleaf_syntax::detect("main.typ"))
}

/// Goes through the lines of `text`: calls `line` with where each begins in bytes, its text and its
/// tokens. Those in raw text of another language, which may be Typst again, are of that language.
fn lex<'a>(text: &'a str, mut line: impl FnMut(usize, &'a str, &[Token], bool)) {
    let (mut state, mut start) = (LineState::Normal, 0);
    let (mut chars, mut tokens) = (Vec::new(), Vec::new());
    for content in text.split('\n') {
        chars.clear();
        chars.extend(content.chars());
        tokens.clear();
        let is_raw = matches!(state, LineState::Fence { .. });
        if chars.len() <= LONGEST_LINE {
            state = highlight_line(language(), &chars, state, &mut tokens);
        }
        line(start, content, &tokens, is_raw);
        start += content.len() + 1;
    }
}

/// How the source `text` is drawn.
pub fn spans(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut before = 0;
    lex(text, |_, content, tokens, _| {
        let (mut chars, mut at, mut utf16) = (content.chars(), 0, before);
        let mut to = |char: usize| {
            while at < char {
                let Some(c) = chars.next() else { break };
                utf16 += c.len_utf16();
                at += 1;
            }
            utf16
        };
        for token in tokens {
            let (kind, a) = match token.kind {
                TokenKind::Heading => (Kind::Heading, 0),
                TokenKind::Strong => (Kind::Strong, 0),
                TokenKind::Emphasis => (Kind::Emphasis, 0),
                TokenKind::Link => (Kind::Link, 0),
                kind => match colour(kind) {
                    Some(colour) => (Kind::Token, colour as usize),
                    None => continue,
                },
            };
            let (start, end) = (to(token.start), to(token.end));
            if start < end {
                out.push(Span {
                    kind,
                    start,
                    end,
                    a,
                    b: 0,
                });
            }
        }
        before = to(content.len()) + 1;
    });
    out
}

fn colour(kind: TokenKind) -> Option<Colour> {
    Some(match kind {
        TokenKind::Keyword | TokenKind::Tag => Colour::Keyword,
        TokenKind::Builtin | TokenKind::Type => Colour::Builtin,
        TokenKind::String => Colour::Text,
        TokenKind::Number | TokenKind::Escape => Colour::Number,
        TokenKind::Comment => Colour::Comment,
        TokenKind::Function => Colour::Function,
        TokenKind::Property | TokenKind::Variable | TokenKind::Attribute => Colour::Property,
        _ => return None,
    })
}

/// The outline of `text`, its words, and its first `lines` paragraphs in the form of a note.
pub fn parse(text: &str, lines: usize) -> ParsedDocument {
    let utf16 = Utf16Index::new(text);
    let mut headings = Vec::new();
    lex(text, |start, content, tokens, is_raw| {
        let marks = content.trim_start();
        let level = marks.bytes().take_while(|&b| b == b'=').count();
        let is_heading = tokens.first().is_some_and(|token| {
            token.kind == TokenKind::Heading && marks[level..].starts_with([' ', '\t'])
        });
        if level == 0 || !is_heading || is_raw {
            return;
        }
        let shown = dayleaf_typst::excerpt(content, 1).into_iter().next();
        if let Some(Excerpt::Heading(text)) = shown {
            let at = start + content.len() - marks.len();
            headings.push(HeadingItem {
                level: u8::try_from(level.min(6)).unwrap_or(6),
                text,
                utf16_start: utf16.utf16(at),
                utf16_end: utf16.utf16(start + content.len()),
            });
        }
    });
    let found = dayleaf_typst::excerpt(text, lines);
    let words = words::count(found.iter().flat_map(|part| {
        let (Excerpt::Heading(text)
        | Excerpt::Text(text)
        | Excerpt::Item(text)
        | Excerpt::Code(text)) = part;
        [text.as_str(), "\n"]
    }));
    ParsedDocument {
        title: (headings.first()).map_or_else(String::new, |heading| heading.text.clone()),
        word_count: words,
        frontmatter: None,
        headings,
        blocks: blocks(found),
    }
}

fn blocks(found: Vec<Excerpt>) -> Vec<RenderedBlock> {
    let mut out: Vec<RenderedBlock> = Vec::new();
    for part in found {
        match part {
            Excerpt::Heading(text) => out.push(RenderedBlock::Heading {
                level: 1,
                runs: vec![RenderedRun::plain(text)],
            }),
            Excerpt::Text(text) => out.push(RenderedBlock::Paragraph {
                runs: vec![RenderedRun::plain(text)],
            }),
            Excerpt::Code(text) => out.push(RenderedBlock::Code {
                lang: String::new(),
                text,
            }),
            Excerpt::Item(text) => {
                let item = RenderedListItem {
                    checked: None,
                    task_utf16: None,
                    blocks: vec![RenderedBlock::Paragraph {
                        runs: vec![RenderedRun::plain(text)],
                    }],
                };
                if let Some(RenderedBlock::List { items, .. }) = out.last_mut() {
                    items.push(item);
                } else {
                    out.push(RenderedBlock::List {
                        start: None,
                        items: vec![item],
                    });
                }
            }
        }
    }
    out
}

/// Plans `command` for the UTF-16 selection `start..end`; `None` means that the text view does what it
/// does by default. The names are those of [`crate::edit::edit`].
pub fn edit(text: &str, start: usize, end: usize, command: &str) -> Option<Edit> {
    let index = Utf16Index::new(text);
    let from = index.byte(start);
    let selection = from..index.byte(end).max(from);
    let format = match command {
        "bold" => Format::Bold,
        "italic" => Format::Italic,
        "underline" => Format::Underline,
        "strike" => Format::Strike,
        "highlight" => Format::Highlight,
        "code" => Format::Code,
        "math" => Format::Math,
        "heading1" => Format::Heading(1),
        "heading2" => Format::Heading(2),
        "heading3" => Format::Heading(3),
        "body" => Format::Heading(0),
        "bullet" => Format::Bullets,
        "ordered" => Format::Numbers,
        "codeBlock" => Format::CodeBlock,
        "mathBlock" => Format::MathBlock,
        "return" => return line_break(text, selection).map(|plan| plan.resolve(&index)),
        "indent" => return Some(shift(text, selection, false).resolve(&index)),
        "outdent" => return Some(shift(text, selection, true).resolve(&index)),
        _ => return None,
    };
    let edit = dayleaf_typst::format(text, selection, format);
    let plan = Plan {
        range: edit.range,
        text: edit.text,
        select: edit.selection,
    };
    Some(plan.resolve(&index))
}

/// What one step to the right is made of.
const INDENT: &str = "  ";

/// A new line goes on like the one before it: as far to the right, with the mark of a list, and one step
/// further in after an open bracket. A list ends with an empty item.
fn line_break(text: &str, selection: std::ops::Range<usize>) -> Option<Plan> {
    let start = text[..selection.start].rfind('\n').map_or(0, |at| at + 1);
    let before = &text[start..selection.start];
    let rest = before.trim_start_matches([' ', '\t']);
    let indent = &before[..before.len() - rest.len()];
    let mark = ["- ", "+ "].into_iter().find(|mark| rest.starts_with(mark));
    let after = &text[selection.end..];
    if let Some(mark) = mark {
        if rest.trim_end().len() < mark.len() && after.split('\n').next()?.trim().is_empty() {
            let end = selection.end;
            return Some(Plan::caret_after(start..end, String::new()));
        }
        return Some(Plan::caret_after(selection, format!("\n{indent}{mark}")));
    }
    let close = match rest.trim_end().chars().last() {
        Some('(') => ')',
        Some('[') => ']',
        Some('{') => '}',
        _ if indent.is_empty() => return None,
        _ => return Some(Plan::caret_after(selection, format!("\n{indent}"))),
    };
    let mut plan = Plan::caret_after(selection, format!("\n{indent}{INDENT}"));
    if after.starts_with(close) {
        plan.text.push_str(&format!("\n{indent}"));
    }
    Some(plan)
}

/// Moves the lines of the selection one step in or out. Without a selection the step is made at the caret.
fn shift(text: &str, selection: std::ops::Range<usize>, out: bool) -> Plan {
    if selection.is_empty() && !out {
        let start = text[..selection.start].rfind('\n').map_or(0, |at| at + 1);
        let rest = text[start..selection.start].trim_start();
        if !["- ", "+ "].iter().any(|mark| rest.starts_with(mark)) {
            return Plan::caret_after(selection, INDENT.to_owned());
        }
    }
    let start = text[..selection.start].rfind('\n').map_or(0, |at| at + 1);
    let mut last = selection.end;
    // A selection that stops at the start of a line does not include that line.
    if last > selection.start && text[..last].ends_with('\n') {
        last -= 1;
    }
    let end = text[last..].find('\n').map_or(text.len(), |at| last + at);
    let lines = text[start..end].split('\n').map(|line| {
        if out {
            let step = line
                .strip_prefix('\t')
                .or_else(|| line.strip_prefix(INDENT));
            step.unwrap_or_else(|| line.trim_start_matches(' '))
                .to_owned()
        } else if line.trim().is_empty() {
            line.to_owned()
        } else {
            format!("{INDENT}{line}")
        }
    });
    let new = lines.collect::<Vec<_>>().join("\n");
    let select = if selection.is_empty() {
        let caret = (start + new.len())
            .saturating_sub(end - selection.end)
            .max(start);
        caret..caret
    } else {
        start..start + new.len()
    };
    Plan {
        range: start..end,
        text: new,
        select,
    }
}

/// The bundled fonts in the order of the desktop app, which is that of their importance.
const FONTS: [&str; 14] = [
    "LibertinusSerif-Regular.otf",
    "LibertinusSerif-Italic.otf",
    "LibertinusSerif-Semibold.otf",
    "LibertinusSerif-SemiboldItalic.otf",
    "LibertinusSerif-Bold.otf",
    "LibertinusSerif-BoldItalic.otf",
    "NewCMMath-Book.otf",
    "NewCMMath-Bold.otf",
    "DejaVuSansMono.ttf",
    "DejaVuSansMono-Oblique.ttf",
    "DejaVuSansMono-Bold.ttf",
    "DejaVuSansMono-BoldOblique.ttf",
    "DayleafHanRounded-Regular.ttc",
    "DayleafHanRounded-Bold.ttc",
];
/// The face in the last two that only the interface of the app uses; see `scripts/ios-font.py`.
const INTERFACE: &str = "Dayleaf Han Rounded";

/// The fonts in `folder`, read once for all documents.
fn fonts(folder: &Path) -> Arc<Fonts> {
    static ALL: OnceLock<Arc<Fonts>> = OnceLock::new();
    let load = || {
        let files: Vec<PathBuf> = FONTS.iter().map(|name| folder.join(name)).collect();
        Arc::new(Fonts::new(&files).without(INTERFACE))
    };
    Arc::clone(ALL.get_or_init(load))
}

/// An open document. All calls block.
pub struct Document {
    engine: Engine,
    root: PathBuf,
    /// Places in the text that was typeset last.
    index: Utf16Index,
}

/// The result of one run.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Typeset {
    /// Whether the pages are those of this text; after an error they are the last good ones.
    pub typeset: bool,
    /// Whether the document uses other files.
    pub files: bool,
    /// The pages.
    pub pages: Vec<PageInfo>,
    /// Errors first, then warnings.
    pub messages: Vec<MessageInfo>,
}

/// A page in points.
#[derive(Debug, Serialize)]
pub struct PageInfo {
    /// Its width.
    pub width: f64,
    /// Its height.
    pub height: f64,
    /// Changes whenever the page looks different.
    pub print: String,
}

/// A message about the text.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageInfo {
    /// Whether it is an error; otherwise a warning.
    pub error: bool,
    /// The place in UTF-16 units, at least one character; absent if none is known.
    pub start: Option<usize>,
    /// Its end.
    pub end: Option<usize>,
    /// The other file the problem is in, and the line.
    pub file: Option<String>,
    /// What Typst says, in one line.
    pub text: String,
    /// Its advice.
    pub hints: Vec<String>,
    /// `package` or `crash`; the app has its own words for these.
    pub reason: Option<&'static str>,
}

/// Where a tap leads.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Goal {
    /// A place in the document.
    Text {
        /// In UTF-16 units.
        at: usize,
    },
    /// A place in another file.
    File {
        /// Path in the library.
        path: String,
        /// In UTF-16 units of its text as the app shows it.
        at: usize,
    },
    /// A place on a page.
    Page(PagePlace),
    /// An address outside of the library.
    Url {
        /// The address.
        url: String,
    },
}

/// A place on a page in points; pages count from 0.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PagePlace {
    /// The page.
    pub page: usize,
    /// From the left edge.
    pub x: f64,
    /// From the upper edge.
    pub y: f64,
}

impl From<Spot> for PagePlace {
    fn from(Spot { page, x, y }: Spot) -> Self {
        Self { page, x, y }
    }
}

impl Document {
    /// The document `file` in the library `root`, of which it may read files. An empty `root` stands for a
    /// document that belongs to no library. The bundled fonts are in the folder `fonts_in`.
    pub fn new(root: &str, file: &str, fonts_in: &str) -> Self {
        let place = Place {
            root: (!root.is_empty()).then(|| root.into()),
            file: (!root.is_empty()).then(|| file.into()),
        };
        Self {
            engine: Engine::new(fonts(Path::new(fonts_in)), &place),
            root: root.into(),
            index: Utf16Index::new(""),
        }
    }

    /// Typesets `text`; the local time is `utc_offset` minutes ahead of UTC.
    pub fn typeset(&mut self, text: &str, utc_offset: i32) -> Typeset {
        self.engine.set_utc_offset(utc_offset);
        let outcome = self.engine.typeset(text);
        self.index = Utf16Index::new(text);
        let messages = outcome.messages.into_iter().map(|message| {
            let range = message.range.map(|range| {
                let start = self.index.utf16(range.start);
                let end = self.index.utf16(range.end);
                if start < end {
                    return (start, end);
                }
                // Nothing would be there to see: the character after it is marked, or else the one before.
                match text[range.start.min(text.len())..].chars().next() {
                    Some(c) if c != '\n' => (start, start + c.len_utf16()),
                    _ => (start.saturating_sub(1), start),
                }
            });
            let hints = if message.reason.is_some() {
                Vec::new()
            } else {
                message.hints
            };
            MessageInfo {
                error: message.error,
                start: range.map(|(start, _)| start),
                end: range.map(|(_, end)| end),
                file: message.file.map(|(name, line)| format!("{name}:{line}")),
                text: one_line(&message.text),
                hints: hints.iter().map(|hint| one_line(hint)).collect(),
                reason: message.reason.map(|reason| match reason {
                    Reason::Package => "package",
                    Reason::Crash => "crash",
                }),
            }
        });
        let messages = messages.collect();
        let pages = self.engine.pages();
        let pages = pages.iter().map(|page| PageInfo {
            width: page.width,
            height: page.height,
            print: format!("{:x}", page.print),
        });
        Typeset {
            typeset: outcome.typeset,
            files: !self.engine.files().is_empty(),
            pages: pages.collect(),
            messages,
        }
    }

    /// The pixels of a part of a page; see [`Engine::part`].
    pub fn picture(
        &self,
        page: usize,
        at: (f64, f64),
        scale: f64,
        width: u32,
        height: u32,
    ) -> Option<Vec<u8>> {
        let picture = self.engine.part(page, at, scale, width, height)?;
        Some(picture.rgba)
    }

    /// Where a tap on a page leads.
    pub fn click(&self, page: usize, x: f64, y: f64) -> Option<Goal> {
        Some(match self.engine.click(Spot { page, x, y })? {
            Target::Text(at) => Goal::Text {
                at: self.index.utf16(at),
            },
            Target::Page(spot) => Goal::Page(spot.into()),
            Target::Url(url) => Goal::Url { url },
            Target::File(path, at) => {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                // The app shows a file without the mark at its start and with one character for each new line.
                let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                let before = &text[..text.floor_char_boundary(at)];
                Goal::File {
                    path: path
                        .strip_prefix(&self.root)
                        .ok()?
                        .to_str()?
                        .replace('\\', "/"),
                    at: before.encode_utf16().count() - before.matches("\r\n").count(),
                }
            }
        })
    }

    /// The place on the pages of the text at `at` in UTF-16 units.
    pub fn find(&self, at: usize) -> Option<PagePlace> {
        self.engine.find(self.index.byte(at)).map(Into::into)
    }

    /// The document as PDF, or why there is none.
    ///
    /// # Errors
    /// See [`Engine::pdf`].
    pub fn pdf(&self) -> Result<Vec<u8>, String> {
        self.engine.pdf()
    }

    /// Page `page` as PNG with `scale` pixels per point.
    pub fn png(&self, page: usize, scale: f64) -> Option<Vec<u8>> {
        self.engine.png(page, scale)
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// All tests use these, because they are read once.
    pub(crate) const FONTS_OF_WINDOWS: &str =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../release/windows/fonts");

    fn units(text: &str, part: &str) -> usize {
        text[..text.find(part).unwrap()].encode_utf16().count()
    }

    #[test]
    fn spans_are_in_order_and_count_like_the_text_view() {
        let text = "= 標題🐈\n#let a = 12 // 註\n*粗* _斜_ `x`\n$ x $";
        let found = spans(text);
        assert!(found.windows(2).all(|pair| pair[0].end <= pair[1].start));
        let kind_at = |part: &str| {
            let at = units(text, part);
            let span = found.iter().find(|s| s.start <= at && at < s.end);
            span.map(|span| (span.kind, span.a))
        };
        assert_eq!(kind_at("題"), Some((Kind::Heading, 0)));
        assert_eq!(
            kind_at("let"),
            Some((Kind::Token, Colour::Keyword as usize))
        );
        assert_eq!(kind_at("12"), Some((Kind::Token, Colour::Number as usize)));
        assert_eq!(kind_at("註"), Some((Kind::Token, Colour::Comment as usize)));
        assert_eq!(kind_at("粗"), Some((Kind::Strong, 0)));
        assert_eq!(kind_at("斜"), Some((Kind::Emphasis, 0)));
        assert_eq!(spans(""), []);
    }

    #[test]
    fn a_document_has_an_outline_and_a_beginning() {
        let text = "#set page(paper: \"a5\")\n= 旅行 🐈 <trip>\n第一段，*很*長。\n\n- 一\n- 二\n```typ\n= no\n```\n== Day *one* // note\n";
        let found = parse(text, usize::MAX);
        let headings: Vec<_> = (found.headings.iter())
            .map(|h| (h.level, h.text.as_str(), h.utf16_start))
            .collect();
        assert_eq!(
            headings,
            [
                (1, "旅行 🐈", units(text, "= 旅")),
                (2, "Day one", units(text, "== Day"))
            ]
        );
        assert_eq!(found.title, "旅行 🐈");
        assert!(
            matches!(&found.blocks[1], RenderedBlock::Paragraph { runs } if runs[0].text == "第一段，很長。")
        );
        assert!(matches!(&found.blocks[2], RenderedBlock::List { items, .. } if items.len() == 2));
        assert_eq!(parse(text, 1).blocks.len(), 1);
        assert!(found.word_count > 10);
    }

    /// Runs `command` on text where `|` marks the caret or both ends of the selection.
    fn run(marked: &str, command: &str) -> String {
        let parts: Vec<&str> = marked.split('|').collect();
        let text = parts.concat();
        let count = |s: &str| s.encode_utf16().count();
        let start = count(parts[0]);
        let end = start + if parts.len() > 2 { count(parts[1]) } else { 0 };
        let Some(edit) = edit(&text, start, end, command) else {
            return "default".to_owned();
        };
        let mut out: Vec<u16> = text.encode_utf16().collect();
        out.splice(edit.start..edit.end, edit.text.encode_utf16());
        if edit.select_end != edit.select_start {
            out.insert(edit.select_end, u16::from(b'|'));
        }
        out.insert(edit.select_start, u16::from(b'|'));
        String::from_utf16(&out).unwrap()
    }

    #[test]
    fn commands_write_typst() {
        assert_eq!(run("貓🐈|粗|字", "bold"), "貓🐈*|粗|*字");
        assert_eq!(run("un|bold|ed", "bold"), "un#strong[|bold|]ed");
        assert_eq!(run("a |b| c", "bold"), "a *|b|* c");
        assert_eq!(run("a |", "italic"), "a _|_");
        assert_eq!(run("標|題", "heading2"), "== 標|題");
        assert_eq!(run("|a\nb|", "bullet"), "|- a\n- b|");
        assert_eq!(run("a", "task"), "default");
        assert_eq!(run("a", "delete"), "default");
    }

    #[test]
    fn a_new_line_goes_on_like_the_last_one() {
        assert_eq!(run("text|", "return"), "default");
        assert_eq!(run("  text|", "return"), "  text\n  |");
        assert_eq!(run("- 一|", "return"), "- 一\n- |");
        assert_eq!(run("  + a|b", "return"), "  + a\n  + |b");
        assert_eq!(run("- 一\n- |", "return"), "- 一\n|");
        assert_eq!(run("#table(|)", "return"), "#table(\n  |\n)");
        assert_eq!(run("#f[|", "return"), "#f[\n  |");
    }

    #[test]
    fn lines_move_in_and_out() {
        assert_eq!(run("a|b", "indent"), "a  |b");
        assert_eq!(run("- a|", "indent"), "  - a|");
        assert_eq!(run("  - a|", "outdent"), "- a|");
        assert_eq!(run("|a\n\nb|", "indent"), "|  a\n\n  b|");
        assert_eq!(run("|  a\n\tb\nc|", "outdent"), "|a\nb\nc|");
    }

    fn open(name: &str, files: &[(&str, &str)]) -> (PathBuf, Document) {
        let root = std::env::temp_dir().join(format!("dayleaf-ffi-{name}-{}", std::process::id()));
        for (file, text) in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let file = root.join("main.typ");
        let document = Document::new(
            root.to_str().unwrap(),
            file.to_str().unwrap(),
            FONTS_OF_WINDOWS,
        );
        (root, document)
    }

    #[test]
    fn places_are_those_of_the_text_view() {
        let (_, mut document) = open("places", &[]);
        let text = "= 🐈 Title\n\nFirst #pagebreak() 🐈 Later";
        let made = document.typeset(text, 480);
        assert!(made.typeset && made.messages.is_empty() && !made.files);
        assert_eq!(made.pages.len(), 2);
        let at = units(text, "Later");
        let spot = document.find(at + 1).unwrap();
        assert_eq!(spot.page, 1);
        let goal = document.click(1, spot.x + 1.0, spot.y - 2.0);
        assert_eq!(goal, Some(Goal::Text { at: at - 3 }));
        let pixels = document.picture(0, (0.0, 0.0), 1.0, 30, 20).unwrap();
        assert_eq!(pixels.len(), 30 * 20 * 4);
        assert!(document.pdf().unwrap().starts_with(b"%PDF"));

        let wrong = "🐈 #oops";
        let made = document.typeset(wrong, 480);
        assert!(!made.typeset && made.pages.len() == 2);
        assert_eq!(
            (made.messages[0].start, made.messages[0].end),
            (Some(4), Some(8))
        );
        // An empty place is made visible.
        let made = document.typeset("#(1 + )", 480);
        assert!(made.messages[0].start < made.messages[0].end, "{made:?}");
        let made = document.typeset("#import \"@preview/a:1.0.0\": b", 480);
        assert_eq!(made.messages[0].reason, Some("package"));
    }

    #[test]
    fn a_tap_leads_into_another_file() {
        let part = "\u{feff}一\r\n\r\n🐈 part\r\n";
        let (root, mut document) = open("file", &[("parts/a.typ", part)]);
        let made = document.typeset("#include \"parts/a.typ\"", 0);
        assert!(made.typeset && made.files, "{made:?}");
        let goals = (0..842).filter_map(|y| document.click(0, 75.0, f64::from(y)));
        let goals: Vec<_> = goals.collect();
        let file = |at| Goal::File {
            path: "parts/a.typ".to_owned(),
            at,
        };
        assert!(goals.contains(&file(0)), "{goals:?}");
        assert!(
            goals
                .iter()
                .any(|goal| matches!(goal, Goal::File { at: 3.., .. })),
            "{goals:?}"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
