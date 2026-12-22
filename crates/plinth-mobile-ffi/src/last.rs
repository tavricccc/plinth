//! The note that was parsed last. The app sends the whole text on every keystroke; when it differs
//! from the last one in a few characters, only the paragraph around them is parsed again.

use std::ops::Range;
use std::sync::Mutex;

use plinth_markdown::syntax::{RawInlineSyntax, inspect_inline_syntax};
use plinth_markdown::{Markdown, ParseOptions, parse, reparse_local_in_place};

static LAST: Mutex<Option<Note>> = Mutex::new(None);

/// Syntax in which a character far away can change what a paragraph means.
const FAR_REACHING: [&str; 5] = ["$$", "[^", "]:", "<", "\r"];

/// A parsed text.
pub struct Note {
    text: String,
    /// Structure of the text, equal to a full [`parse`].
    pub doc: Markdown,
    /// Inline syntax of the prose leaves seen by [`Self::inline`], by their range.
    inline: Vec<(Range<usize>, RawInlineSyntax)>,
    /// Whether the text is free of syntax that reaches beyond its paragraph.
    local: bool,
}

/// Calls `f` with the parsed `text`. Another thread that comes at the same time parses for itself.
pub fn with<R>(text: &str, f: impl FnOnce(&mut Note) -> R) -> R {
    let Ok(mut last) = LAST.try_lock() else {
        return f(&mut Note::new(text));
    };
    if let Some(note) = last.as_mut() {
        note.update(text);
        return f(note);
    }
    f(last.insert(Note::new(text)))
}

impl Note {
    fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            doc: parse(text),
            inline: Vec::new(),
            local: is_local(text),
        }
    }

    fn update(&mut self, text: &str) {
        if self.text == text {
            return;
        }
        let (old, new) = changed(&self.text, text);
        let local = self.local
            && [line(&self.text, &old), line(text, &new)]
                .iter()
                .all(|line| {
                    !line.contains(['\n'])
                        && !line.trim().is_empty()
                        && !["```", "~~~", "---"].iter().any(|mark| line.contains(mark))
                        && is_local(line)
                });

        self.inline.retain_mut(|(range, _)| {
            if range.end <= old.start {
                return true;
            }
            let after = range.start >= old.end;
            if after {
                *range = range.start - old.end + new.end..range.end - old.end + new.end;
            }
            after
        });
        self.text.replace_range(old.clone(), &text[new.clone()]);

        let updated = local
            && reparse_local_in_place(
                &mut self.doc,
                old,
                new,
                text.len(),
                |at| {
                    text.as_bytes()[..at]
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count()
                },
                |range| text[range].to_owned(),
            );
        if !updated {
            self.doc = parse(text);
            self.local = is_local(text);
        }
    }

    /// Inline syntax of each prose leaf that starts at `from` or later, with the start of the leaf.
    pub fn inline(&mut self, from: usize) -> &[(Range<usize>, RawInlineSyntax)] {
        let mut known = std::mem::take(&mut self.inline).into_iter().peekable();
        for leaf in &self.doc.leaves {
            if !leaf.prose || leaf.range.start < from {
                continue;
            }
            while known
                .next_if(|(range, _)| range.start < leaf.range.start)
                .is_some()
            {}
            let syntax = match known.next_if(|(range, _)| *range == leaf.range) {
                Some((_, syntax)) => syntax,
                None => {
                    inspect_inline_syntax(&self.text[leaf.range.clone()], ParseOptions::default())
                }
            };
            self.inline.push((leaf.range.clone(), syntax));
        }
        &self.inline
    }
}

/// Whether `text` has none of the [`FAR_REACHING`] syntax and no metadata inside a quote or a list.
fn is_local(text: &str) -> bool {
    !FAR_REACHING.iter().any(|mark| text.contains(mark))
        && !text.match_indices("---").any(|(at, _)| {
            let line = line(text, &(at..at));
            !line.starts_with("---") && !line.contains('|')
        })
}

/// The lines that `range` touches.
fn line<'a>(text: &'a str, range: &Range<usize>) -> &'a str {
    let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[range.end..]
        .find('\n')
        .map_or(text.len(), |at| range.end + at);
    &text[start..end]
}

/// The smallest ranges of `old` and `new` outside of which both are equal.
fn changed(old: &str, new: &str) -> (Range<usize>, Range<usize>) {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let mut start = common(a.iter().zip(b), a.chunks(64).zip(b.chunks(64)));
    while !old.is_char_boundary(start) {
        start -= 1;
    }
    let (a, b) = (&a[start..], &b[start..]);
    let mut same = common(
        a.iter().rev().zip(b.iter().rev()),
        a.rchunks(64).zip(b.rchunks(64)),
    );
    while !old.is_char_boundary(old.len() - same) {
        same -= 1;
    }
    (start..old.len() - same, start..new.len() - same)
}

/// How many leading `bytes` are equal; `chunks` are the same bytes 64 at a time, to be fast.
fn common<'a>(
    bytes: impl Iterator<Item = (&'a u8, &'a u8)>,
    chunks: impl Iterator<Item = (&'a [u8], &'a [u8])>,
) -> usize {
    let skip = 64 * chunks.take_while(|(a, b)| a.len() == 64 && a == b).count();
    skip + bytes.skip(skip).take_while(|(a, b)| a == b).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_ranges_are_minimal_and_on_char_boundaries() {
        let long = "字".repeat(100);
        for (old, new, want) in [
            ("abc", "abXc", (2..2, 2..3)),
            ("aaa", "aa", (2..3, 2..2)),
            // 一 and 丁 share their first two bytes, 一 and 倀 the last one.
            ("一", "丁", (0..3, 0..3)),
            ("一", "倀", (0..3, 0..3)),
            ("", "a", (0..0, 0..1)),
        ] {
            assert_eq!(changed(old, new), want, "{old} {new}");
            let ((a, b), by) = (want, long.len());
            let around = |text: &str| format!("{long}{text}{long}");
            let want = (a.start + by..a.end + by, b.start + by..b.end + by);
            assert_eq!(changed(&around(old), &around(new)), want);
        }
    }

    /// Random edits of random documents: every step equals a parse from scratch.
    #[test]
    fn updates_equal_a_full_parse() {
        const PARTS: &str = "# 標題 🐈\n|\n|\n\n|段落**粗**與`碼`\n|- 一\n|  - 內\n|1. 甲\n|> 引\n|\
            > [!TIP]\n|- [ ] 做\n|```rs\nlet a;\n```\n|```\n|$$\nx\n$$\n|---\n|> ---\n|    code\n|\
            \ttab\n|[a](b) ![c](d.png)\n|[[n#x]]\n|[^1]\n|[^1]: 註\n|- [r]: http://x.y\n|[r]\n|\
            [TOC]\n|<div>\n|<s>|==h== *i*\n|a  \nb\n|尾|-|- |1.|#|>|*|`|[|]|(|)| |\t|字|x|7|<|\u{3000}";
        let mut parts: Vec<&str> = PARTS.split('|').collect();
        parts.push("| a | b |\n| - | - |\n| 1 | 2 |\n");
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as usize % below
        };
        for _ in 0..400 {
            let mut text = String::new();
            for _ in 0..3 + random(12) {
                text.push_str(parts[random(parts.len())]);
                text.push_str(["", "\n"][random(2)]);
            }
            let mut note = Note::new(&text);
            for _ in 0..12 {
                let mut at = random(text.len() + 1);
                while !text.is_char_boundary(at) {
                    at -= 1;
                }
                let mut end = (at + [0, 0, 3][random(3)]).min(text.len());
                while !text.is_char_boundary(end) {
                    end += 1;
                }
                let before = text.clone();
                text.replace_range(at..end, parts[random(parts.len())]);
                note.update(&text);
                assert_eq!(note.doc, parse(&text), "{before:?} -> {text:?}");
                let mut fresh = Note::new(&text);
                assert_eq!(note.inline(0), fresh.inline(0), "{before:?} -> {text:?}");
            }
        }
    }
}
