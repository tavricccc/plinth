//! The start of a document as plain text, for lists that show many documents: much cheaper than its
//! first page, because nothing is typeset.

use typst::syntax::{SyntaxKind, SyntaxNode, ast};

/// One paragraph of an [`excerpt`], without markup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Excerpt {
    /// A heading of any level.
    Heading(String),
    /// A paragraph, or its part before something else.
    Text(String),
    /// An item of a list.
    Item(String),
    /// A line of code, or an equation of its own.
    Code(String),
}

/// How deep content inside of content is read.
const DEPTH: usize = 16;

/// The first `lines` paragraphs of `text` without their markup. `text` may be cut off anywhere.
///
/// What the document computes is left out; only the text that stands in it is there.
pub fn excerpt(text: &str, lines: usize) -> Vec<Excerpt> {
    // Parsing nests like the document does.
    super::on_large_stack(|| {
        let mut out = Collector {
            lines,
            ..Collector::default()
        };
        out.content(&typst::syntax::parse(text), DEPTH);
        out.end(Excerpt::Text);
        out.done.truncate(lines);
        out.done
    })
    .unwrap_or_default()
}

/// All strings in the code of `text`: whatever files it uses are among them.
pub fn strings(text: &str) -> Vec<String> {
    super::on_large_stack(|| {
        let root = typst::syntax::parse(text);
        let (mut open, mut found) = (vec![&root], Vec::new());
        while let Some(node) = open.pop() {
            found.extend(node.cast::<ast::Str>().map(|text| text.get().to_string()));
            open.extend(node.children());
        }
        found
    })
    .unwrap_or_default()
}

#[derive(Default)]
struct Collector {
    done: Vec<Excerpt>,
    line: String,
    lines: usize,
}

impl Collector {
    fn end(&mut self, kind: fn(String) -> Excerpt) {
        let line = std::mem::take(&mut self.line);
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() {
            self.done.push(kind(line));
        }
    }

    /// A part that is a paragraph of its own.
    fn block(&mut self, node: &SyntaxNode, depth: usize, kind: fn(String) -> Excerpt) {
        self.end(Excerpt::Text);
        self.content(node, depth);
        self.end(kind);
    }

    fn content(&mut self, node: &SyntaxNode, depth: usize) {
        if depth == 0 {
            return;
        }
        for child in node.children() {
            if self.done.len() >= self.lines {
                return;
            }
            self.element(child, depth - 1);
        }
    }

    fn element(&mut self, node: &SyntaxNode, depth: usize) {
        match node.kind() {
            SyntaxKind::Text | SyntaxKind::Link | SyntaxKind::SmartQuote => {
                self.line.push_str(node.leaf_text());
            }
            SyntaxKind::Space | SyntaxKind::Linebreak => self.line.push(' '),
            SyntaxKind::Parbreak => self.end(Excerpt::Text),
            SyntaxKind::Escape => {
                self.line
                    .extend(node.cast::<ast::Escape>().map(|c| c.get()));
            }
            SyntaxKind::Shorthand => {
                self.line
                    .extend(node.cast::<ast::Shorthand>().map(|c| c.get()));
            }
            SyntaxKind::Heading => self.block(node, depth, Excerpt::Heading),
            SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem => {
                self.block(node, depth, Excerpt::Item);
            }
            SyntaxKind::Markup
            | SyntaxKind::Strong
            | SyntaxKind::Emph
            | SyntaxKind::ContentBlock => self.content(node, depth),
            SyntaxKind::Raw => {
                let Some(raw) = node.cast::<ast::Raw>() else {
                    return;
                };
                if raw.block() {
                    self.end(Excerpt::Text);
                }
                for line in raw.lines() {
                    self.line.push_str(line.get());
                    if raw.block() {
                        self.end(Excerpt::Code);
                    }
                }
            }
            SyntaxKind::Equation => {
                let own = node.cast::<ast::Equation>().is_some_and(|e| e.block());
                if own {
                    self.end(Excerpt::Text);
                }
                let source = node.full_text();
                self.line.push_str(source.trim_matches('$').trim());
                if own {
                    self.end(Excerpt::Code);
                }
            }
            // The content behind a call: `#link("…")[this]`.
            SyntaxKind::FuncCall => {
                if let Some(args) = node.children().find(|n| n.kind() == SyntaxKind::Args) {
                    let end = SyntaxKind::RightParen;
                    let inside = args.children().position(|part| part.kind() == end);
                    for part in args.children().skip(inside.map_or(0, |end| end + 1)) {
                        self.content(part, depth);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Excerpt::{Code, Heading, Item, Text};
    use super::*;

    #[test]
    fn leaves_only_what_is_read() {
        let text = "#set page(paper: \"a5\")\n#let x = [no]\n= *Big* day <day>\n\nA _soft_ #link(\"https://a.b\")[place]\nwith $x + 1$ and \\# --- yes. #x\n\n- one\n- two #footnote[more]\n\n$ a / b $\n\n```rs\nfn a() {}\n```\n#align(center)[\n  == Inside\n]\n#table([cell])";
        let line = |s: &str| s.to_owned();
        assert_eq!(
            excerpt(text, 20),
            [
                Heading(line("Big day")),
                Text(line("A soft place with x + 1 and # — yes.")),
                Item(line("one")),
                Item(line("two more")),
                Code(line("a / b")),
                Code(line("fn a() {}")),
                Heading(line("Inside")),
            ]
        );
        assert_eq!(excerpt(text, 2).len(), 2);
    }

    #[test]
    fn strings_are_found_wherever_they_stand() {
        let mut found =
            strings("\"no\" #figure(image(\"a/b.png\")) #let x = [#image(\"/c \\\"d.png\")]");
        found.sort();
        assert_eq!(found, ["/c \"d.png", "a/b.png"]);
    }

    #[test]
    fn cut_and_deep_texts_are_no_problem() {
        assert_eq!(excerpt("= 標題\n#text(", 5)[0], Heading("標題".to_owned()));
        assert_eq!(excerpt(&"*[".repeat(50_000), 5).len(), 1);
        let _ = excerpt(&"#[".repeat(50_000), 5);
    }
}
