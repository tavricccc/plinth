//! Markup for the keys of an editor: bold, headings, lists, equations.

use std::ops::Range;

/// What a key does with the selected text. Doing it twice takes it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `*bold*`
    Bold,
    /// `_italic_`
    Italic,
    /// `` `code` ``
    Code,
    /// `$x$`
    Math,
    /// `#underline[text]`
    Underline,
    /// `#strike[text]`
    Strike,
    /// `#highlight[text]`
    Highlight,
    /// Lines that start with this many `=`; none makes them plain text.
    Heading(u8),
    /// Lines that start with `-`.
    Bullets,
    /// Lines that start with `+`.
    Numbers,
    /// The lines between two lines of three backticks.
    CodeBlock,
    /// An equation in lines of its own.
    MathBlock,
}

/// A change of a text. All places are bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The part that is replaced.
    pub range: Range<usize>,
    /// What stands there afterwards.
    pub text: String,
    /// What is selected afterwards, in the new text.
    pub selection: Range<usize>,
}

/// The change that gives the selected part of `text` the markup `format`. With nothing selected, the
/// caret ends up between the marks, or its line is changed.
pub fn format(text: &str, selection: Range<usize>, format: Format) -> Edit {
    match format {
        Format::Bold => inline(text, selection, &[("*", "*"), ("#strong[", "]")]),
        Format::Italic => inline(text, selection, &[("_", "_"), ("#emph[", "]")]),
        Format::Code => inline(text, selection, &[("`", "`")]),
        Format::Math => inline(text, selection, &[("$", "$")]),
        Format::Underline => inline(text, selection, &[("#underline[", "]")]),
        Format::Strike => inline(text, selection, &[("#strike[", "]")]),
        Format::Highlight => inline(text, selection, &[("#highlight[", "]")]),
        Format::Heading(level) => {
            let mark = match level {
                0 => String::new(),
                level => "=".repeat(level.into()) + " ",
            };
            lines(text, selection, &mark)
        }
        Format::Bullets => lines(text, selection, "- "),
        Format::Numbers => lines(text, selection, "+ "),
        Format::CodeBlock => fence(text, selection, "```\n", "\n```"),
        Format::MathBlock => fence(text, selection, "$ ", " $"),
    }
}

/// Puts the first of `marks` around the selection, or the last one where the first would not count.
fn inline(text: &str, selection: Range<usize>, marks: &[(&str, &str)]) -> Edit {
    let chosen = &text[selection.clone()];
    let start = selection.start + (chosen.len() - chosen.trim_start().len());
    let selection = start.min(selection.end)..start.max(selection.start + chosen.trim_end().len());
    let chosen = &text[selection.clone()];
    let (before, after) = (&text[..selection.start], &text[selection.end..]);

    for &(open, close) in marks {
        if before.ends_with(open) && after.starts_with(close) {
            let from = selection.start - open.len();
            return Edit {
                range: from..selection.end + close.len(),
                text: chosen.to_owned(),
                selection: from..from + chosen.len(),
            };
        }
        let inner = chosen
            .strip_prefix(open)
            .and_then(|c| c.strip_suffix(close));
        if let Some(inner) = inner {
            return Edit {
                text: inner.to_owned(),
                selection: selection.start..selection.start + inner.len(),
                range: selection,
            };
        }
    }

    // A star or an underscore inside of a word is a letter, and they do not reach over paragraphs.
    let in_word = |a: Option<char>, b: Option<char>| {
        let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() && !is_east_asian(c));
        letter(a) && letter(b)
    };
    let letters = in_word(before.chars().next_back(), chosen.chars().next())
        || in_word(chosen.chars().next_back(), after.chars().next())
        || chosen.lines().any(|line| line.trim().is_empty());
    let at = if letters { marks.len() - 1 } else { 0 };
    let (open, close) = marks[at];
    let from = selection.start + open.len();
    Edit {
        text: format!("{open}{chosen}{close}"),
        selection: from..from + chosen.len(),
        range: selection,
    }
}

/// Scripts that are written without spaces; Typst does not look for words in them.
fn is_east_asian(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x11FF | 0x2E80..=0x9FFF | 0xAC00..=0xD7FF | 0xF900..=0xFAFF
        | 0x20000..=0x3FFFF)
}

/// Whole lines that `selection` touches, without the last line break.
fn touched(text: &str, selection: &Range<usize>) -> Range<usize> {
    let start = text[..selection.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[selection.end..]
        .find('\n')
        .map_or(text.len(), |at| selection.end + at);
    let end = end - usize::from(text[start..end].ends_with('\r'));
    start..end.max(start)
}

/// A line without its mark of a heading or a list: its indentation, the mark, and the rest.
fn split_mark(line: &str) -> (&str, &str, &str) {
    let rest = line.trim_start_matches([' ', '\t']);
    let (indent, rest) = line.split_at(line.len() - rest.len());
    let len = match rest.chars().next() {
        Some('=') => rest.len() - rest.trim_start_matches('=').len(),
        Some('-' | '+') => 1,
        _ => 0,
    };
    let after = &rest[len..];
    if len == 0 || !(after.is_empty() || after.starts_with(' ')) {
        return (indent, "", rest);
    }
    let len = len + usize::from(!after.is_empty());
    (indent, &rest[..len], &rest[len..])
}

/// Gives the touched lines `mark`, or takes it away when all of them have it.
fn lines(text: &str, selection: Range<usize>, mark: &str) -> Edit {
    let range = touched(text, &selection);
    let old: Vec<_> = text[range.clone()].split('\n').collect();
    let blank = |line: &str| line.trim().is_empty() && old.len() > 1;
    let has = |line: &&str| blank(line) || split_mark(line).1.trim_end() == mark.trim_end();
    let mark = if old.iter().all(has) { "" } else { mark };

    let mut new = String::new();
    // Each end of the selection stays at its character.
    let mut ends = [selection.start, selection.end];
    let mut at = range.start;
    for (i, line) in old.iter().enumerate() {
        if i > 0 {
            new.push('\n');
        }
        let start = range.start + new.len();
        let (indent, was, rest) = split_mark(line);
        if blank(line) {
            new.push_str(line);
        } else {
            new.extend([indent, mark, rest]);
        }
        let (front, had) = (indent.len(), if blank(line) { 0 } else { was.len() });
        let has = if blank(line) { 0 } else { mark.len() };
        for (end, was) in ends.iter_mut().zip([selection.start, selection.end]) {
            if (at..=at + line.len()).contains(&was) {
                let within = was - at;
                let within = if within < front || (within == front && !selection.is_empty()) {
                    within
                } else {
                    front + has + within.saturating_sub(front + had)
                };
                *end = start + within;
            }
        }
        at += line.len() + 1;
    }
    Edit {
        range,
        text: new,
        selection: ends[0]..ends[1].max(ends[0]),
    }
}

/// Puts the touched lines between `open` and `close`.
fn fence(text: &str, selection: Range<usize>, open: &str, close: &str) -> Edit {
    let range = touched(text, &selection);
    let chosen = &text[range.clone()];
    let from = range.start + open.len();
    Edit {
        text: format!("{open}{chosen}{close}"),
        selection: from..from + chosen.len(),
        range,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Applies `format` to a text in which `⟦` and `⟧` or `|` mark the selection, and marks it again.
    fn done(marked: &str, how: Format) -> String {
        let start = marked.find(['⟦', '|']).unwrap();
        let end = marked.find('⟧').map_or(start, |at| at - '⟦'.len_utf8());
        let mut text = marked.replace(['⟦', '⟧', '|'], "");
        let edit = format(&text, start..end, how);
        text.replace_range(edit.range, &edit.text);
        if edit.selection.is_empty() {
            text.insert(edit.selection.start, '|');
        } else {
            text.insert(edit.selection.end, '⟧');
            text.insert(edit.selection.start, '⟦');
        }
        text
    }

    #[test]
    fn marks_go_around_and_come_off() {
        assert_eq!(done("a ⟦big⟧ day", Format::Bold), "a *⟦big⟧* day");
        assert_eq!(done("a *⟦big⟧* day", Format::Bold), "a ⟦big⟧ day");
        assert_eq!(done("a ⟦*big*⟧ day", Format::Bold), "a ⟦big⟧ day");
        assert_eq!(done("a ⟦big ⟧day", Format::Italic), "a _⟦big⟧_ day");
        assert_eq!(done("a | day", Format::Math), "a $|$ day");
        assert_eq!(done("a $|$ day", Format::Math), "a | day");
        assert_eq!(done("⟦ ⟧", Format::Bold).matches('*').count(), 2);
        assert_eq!(done("今天⟦很好⟧。", Format::Bold), "今天*⟦很好⟧*。");
        assert_eq!(done("w⟦or⟧d", Format::Bold), "w#strong[⟦or⟧]d");
        assert_eq!(done("w#strong[⟦or⟧]d", Format::Bold), "w⟦or⟧d");
        assert_eq!(done("⟦a\n\nb⟧", Format::Italic), "#emph[⟦a\n\nb⟧]");
        assert_eq!(done("⟦a⟧", Format::Underline), "#underline[⟦a⟧]");
    }

    #[test]
    fn marks_mean_what_they_should() {
        for text in ["今天⟦很好⟧嗎", "w⟦or⟧d", "a ⟦big⟧ day", "⟦a\n\nb⟧"] {
            let text = done(text, Format::Bold).replace(['⟦', '⟧'], "");
            let tree = typst::syntax::parse(&text);
            assert!(tree.errors_and_warnings().0.is_empty(), "{text}");
            let strong = format!("{tree:?}").contains("Strong") || text.contains("#strong[");
            assert!(strong, "{text}");
        }
    }

    #[test]
    fn lines_become_headings_and_lists() {
        assert_eq!(done("a\nbo|ld\n", Format::Heading(2)), "a\n== bo|ld\n");
        assert_eq!(done("== bo|ld", Format::Heading(1)), "= bo|ld");
        assert_eq!(done("== bo|ld", Format::Heading(2)), "bo|ld");
        assert_eq!(done("== bo|ld", Format::Heading(0)), "bo|ld");
        assert_eq!(done("|", Format::Bullets), "- |");
        assert_eq!(done("⟦a\n\n  b⟧", Format::Bullets), "⟦- a\n\n  - b⟧");
        assert_eq!(done("⟦- a\n- b⟧", Format::Numbers), "⟦+ a\n+ b⟧");
        assert_eq!(done("⟦- a\n- b⟧", Format::Bullets), "⟦a\nb⟧");
        assert_eq!(done("-a|", Format::Bullets), "- -a|");
        assert_eq!(done("a\r\nb|\r\n", Format::Bullets), "a\r\n- b|\r\n");
    }

    #[test]
    fn blocks_stand_in_their_own_lines() {
        assert_eq!(done("a\n|\nb", Format::MathBlock), "a\n$ | $\nb");
        assert_eq!(done("x⟦y⟧", Format::CodeBlock), "```\n⟦xy⟧\n```");
    }
}
