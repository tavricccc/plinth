//! Blocks as units that are moved and deleted as a whole, with the rules of the desktop app.

use std::ops::Range;

use plinth_markdown::blocks::{
    BlockUnit, BlockUnitKind, DropTarget, extract_units_markdown, normalize_ranges,
    plan_delete_units, plan_duplicate_units, plan_move_units, scan_units,
};
use plinth_markdown::{Markdown, parse};
use serde::Serialize;

use crate::edit::Edit;
use crate::utf16::Utf16Index;

/// A block or list item in UTF-16 offsets, without its final line break.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Unit {
    /// Start of its first line.
    pub start: usize,
    /// End of its last line, nested items included.
    pub end: usize,
    /// Nesting depth of a list item.
    pub depth: usize,
    /// Whether it is an item of a list.
    pub list: bool,
}

fn is_item(unit: &BlockUnit) -> bool {
    matches!(unit.kind, BlockUnitKind::ListItem { .. })
}

/// All blocks and list items of `text` in document order.
pub fn units(text: &str) -> Vec<Unit> {
    let index = Utf16Index::new(text);
    scan_units(text, &parse(text))
        .iter()
        .map(|unit| Unit {
            start: index.utf16(unit.range.start),
            end: index.utf16(unit.range.end),
            depth: unit.list_depth,
            list: is_item(unit),
        })
        .collect()
}

/// Moves the units that start at `from` before or after the one that starts at `to`. List items
/// take on the indent and the marker of the list they end up in. The edit selects what was moved.
pub fn move_units(text: &str, from: &[usize], to: usize, after: bool) -> Option<Edit> {
    let source = Source::new(text);
    let moved = source.find_all(from)?;
    let target = source.find(to)?;
    let items = moved.iter().all(|unit| is_item(unit));
    if !items && target.list_depth > 0 {
        return None;
    }
    let drop = DropTarget {
        insert_at: if after {
            target.range.end
        } else {
            target.range.start
        },
        list_context: match target.kind {
            BlockUnitKind::ListItem { indent, marker } if items => Some((indent, marker)),
            _ => None,
        },
    };
    let ranges = ranges(&moved);
    let plan = plan_move_units(text, &source.doc, &ranges, &drop, false)?;
    Some(source.edit(plan, normalize_ranges(&ranges).len()))
}

/// Deletes the units that start at `at` together with the blank lines they leave behind.
pub fn delete_units(text: &str, at: &[usize]) -> Option<Edit> {
    let source = Source::new(text);
    let units = source.find_all(at)?;
    let plan = plan_delete_units(text, &source.doc, &ranges(&units), false)?;
    Some(source.edit(plan, 0))
}

/// Inserts a copy of the units that start at `at` after the last of them, and selects it.
pub fn duplicate_units(text: &str, at: &[usize]) -> Option<Edit> {
    let source = Source::new(text);
    let ranges = ranges(&source.find_all(at)?);
    let plan = plan_duplicate_units(text, &source.doc, &ranges, false)?;
    Some(source.edit(plan, normalize_ranges(&ranges).len()))
}

/// Puts `new` in the place of the units that start at `at`, and selects it. In a list it becomes an
/// item like the first of them.
pub fn replace_units(text: &str, at: &[usize], new: &str) -> Option<Edit> {
    let source = Source::new(text);
    let ranges = normalize_ranges(&ranges(&source.find_all(at)?));
    let (first, rest) = ranges.split_first()?;
    let in_list =
        (source.units.iter()).any(|unit| unit.range.start == first.start && is_item(unit));
    let line = text[first.clone()].lines().next().unwrap_or_default();
    let body = first.start + if in_list { item_prefix(line) } else { 0 };

    let mut next = text.to_owned();
    if !rest.is_empty() {
        // All of them come after the first, so it stays where it is.
        let (range, left, _) = plan_delete_units(text, &source.doc, rest, false)?;
        next.replace_range(range, &left);
    }
    next.replace_range(body..first.end, new);
    let head = common_prefix(text, &next).min(body);
    let tail = common_suffix(&text[head..], &next[head..]);
    let after = Utf16Index::new(&next);
    Some(Edit {
        start: source.index.utf16(head),
        end: source.index.utf16(text.len() - tail),
        text: next[head..next.len() - tail].to_owned(),
        select_start: after.utf16(body),
        select_end: after.utf16(body + new.len()),
    })
}

/// Length of the indent, the marker and the checkbox at the start of a list item.
fn item_prefix(line: &str) -> usize {
    let content = line.trim_start();
    let marker = content.find(char::is_whitespace).unwrap_or(content.len());
    let rest = content[marker..].trim_start();
    let rest = ["[ ]", "[x]", "[X]"]
        .iter()
        .find_map(|check| rest.strip_prefix(check))
        .map_or(rest, str::trim_start);
    line.len() - rest.len()
}

fn common_prefix(a: &str, b: &str) -> usize {
    let same = a.chars().zip(b.chars()).take_while(|(a, b)| a == b);
    same.map(|(c, _)| c.len_utf8()).sum()
}

fn common_suffix(a: &str, b: &str) -> usize {
    let same = a
        .chars()
        .rev()
        .zip(b.chars().rev())
        .take_while(|(a, b)| a == b);
    same.map(|(c, _)| c.len_utf8()).sum()
}

/// Markdown of the units that start at `at`, for the pasteboard.
pub fn extract_units(text: &str, at: &[usize]) -> Option<String> {
    let units = ranges(&Source::new(text).find_all(at)?);
    Some(extract_units_markdown(text, &units))
}

fn ranges(units: &[&BlockUnit]) -> Vec<Range<usize>> {
    units.iter().map(|unit| unit.range.clone()).collect()
}

/// A parsed text with its units. The app only passes texts with `\n` as line ending.
struct Source<'a> {
    text: &'a str,
    index: Utf16Index,
    doc: Markdown,
    units: Vec<BlockUnit>,
}

impl<'a> Source<'a> {
    fn new(text: &'a str) -> Self {
        let doc = parse(text);
        Self {
            text,
            index: Utf16Index::new(text),
            units: scan_units(text, &doc),
            doc,
        }
    }

    fn find(&self, at: usize) -> Option<&BlockUnit> {
        let at = self.index.byte(at);
        self.units.iter().find(|unit| unit.range.start == at)
    }

    /// `None` when there is nothing to find or when one of them is missing.
    fn find_all(&self, at: &[usize]) -> Option<Vec<&BlockUnit>> {
        let found: Option<Vec<_>> = at.iter().map(|&at| self.find(at)).collect();
        found.filter(|units| !units.is_empty())
    }

    /// The edit in UTF-16 offsets. Selects `count` units from the caret on.
    fn edit(&self, (range, new, caret): (Range<usize>, String, usize), count: usize) -> Edit {
        let next = [&self.text[..range.start], &new, &self.text[range.end..]].concat();
        let mut end = caret;
        if count > 0 {
            let units = scan_units(&next, &parse(&next));
            for _ in 0..count {
                match units.iter().find(|unit| unit.range.start >= end) {
                    Some(unit) => end = unit.range.end,
                    None => break,
                }
            }
        }
        let after = Utf16Index::new(&next);
        Edit {
            start: self.index.utf16(range.start),
            end: self.index.utf16(range.end),
            text: new,
            select_start: after.utf16(caret),
            select_end: after.utf16(end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, part: &str) -> usize {
        text[..text.find(part).expect("part")]
            .encode_utf16()
            .count()
    }

    fn apply(text: &str, edit: &Edit) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut next = units[..edit.start].to_vec();
        next.extend(edit.text.encode_utf16());
        next.extend(&units[edit.end..]);
        assert!(edit.select_start <= next.len());
        String::from_utf16(&next).expect("cut on char boundaries")
    }

    #[test]
    fn units_are_blocks_and_list_items() {
        let text = "# 題🐈\n\n段落\n第二行\n\n- 一\n  - 二\n\n![](a.png)\n";
        let found: Vec<(String, usize, bool)> = units(text)
            .iter()
            .map(|u| {
                let units: Vec<u16> = text.encode_utf16().collect();
                let part = String::from_utf16(&units[u.start..u.end]).expect("boundary");
                (part, u.depth, u.list)
            })
            .collect();
        let expected = [
            ("# 題🐈", 0, false),
            ("段落\n第二行", 0, false),
            ("- 一\n  - 二", 0, true),
            ("  - 二", 1, true),
            ("![](a.png)", 0, false),
        ];
        assert_eq!(found, expected.map(|(s, d, l)| (s.to_owned(), d, l)));
    }

    #[test]
    fn blocks_move_past_each_other() {
        let text = "甲🐈\n\n![](a.png)\n\n乙\n";
        let image = at(text, "![");
        let up = move_units(text, &[image], 0, false).expect("moves up");
        assert_eq!(apply(text, &up), "![](a.png)\n\n甲🐈\n\n乙\n");
        let down = move_units(text, &[image], at(text, "乙"), true).expect("moves down");
        assert_eq!(apply(text, &down), "甲🐈\n\n乙\n\n![](a.png)\n");
        // Where it already is.
        assert_eq!(move_units(text, &[image], 0, true), None);
    }

    #[test]
    fn list_items_adopt_the_list_they_are_dropped_in() {
        let text = "- 一\n- 二\n\n1. 甲\n2. 乙\n";
        let moved = move_units(text, &[at(text, "- 一")], at(text, "1. "), true).expect("moves");
        assert_eq!(apply(text, &moved), "- 二\n\n1. 甲\n2. 一\n3. 乙\n");
        // Other blocks do not end up inside of nested lists.
        let text = "段落\n\n- 一\n  - 二\n";
        assert_eq!(move_units(text, &[0], at(text, "  - 二"), true), None);
    }

    #[test]
    fn deleting_a_block_closes_the_gap() {
        let text = "甲\n\n![](a.png)\n\n乙\n";
        let edit = delete_units(text, &[at(text, "![")]).expect("deletes");
        assert_eq!(apply(text, &edit), "甲\n\n乙\n");
        assert_eq!(delete_units(text, &[1]), None);
    }

    /// What the edit selects in the text after it.
    fn selected(text: &str, edit: &Edit) -> String {
        let units: Vec<u16> = apply(text, edit).encode_utf16().collect();
        String::from_utf16(&units[edit.select_start..edit.select_end]).expect("boundary")
    }

    #[test]
    fn several_blocks_move_together() {
        let text = "甲🐈\n\n乙\n\n丙\n\n丁\n";
        let (first, third) = (at(text, "甲"), at(text, "丙"));
        let edit = move_units(text, &[third, first], at(text, "丁"), true).expect("moves");
        assert_eq!(apply(text, &edit), "乙\n\n丁\n\n甲🐈\n\n丙\n");
        assert_eq!(selected(text, &edit), "甲🐈\n\n丙");
        // Not into one of them, and not when one of them does not exist.
        assert_eq!(move_units(text, &[first, 1], third, true), None);
        assert_eq!(move_units(text, &[], third, true), None);
    }

    #[test]
    fn several_blocks_are_deleted_copied_and_doubled() {
        let text = "甲\n\n- 一\n  - 二\n- 三\n\n乙\n";
        let (one, two) = (at(text, "- 一"), at(text, "  - 二"));
        let edit = delete_units(text, &[at(text, "甲"), one, two]).expect("deletes");
        assert_eq!(apply(text, &edit), "- 三\n\n乙\n");
        assert_eq!(
            extract_units(text, &[0, one, two]).as_deref(),
            Some("甲\n\n- 一\n  - 二")
        );
        let edit = duplicate_units(text, &[one, two]).expect("doubles");
        assert_eq!(
            apply(text, &edit),
            "甲\n\n- 一\n  - 二\n- 一\n  - 二\n- 三\n\n乙\n"
        );
        assert_eq!(selected(text, &edit), "- 一\n  - 二");
        let edit = duplicate_units(text, &[at(text, "乙")]).expect("doubles");
        assert!(apply(text, &edit).ends_with("乙\n\n乙\n"));
        let numbers = "1. 甲\n2. 乙\n";
        let edit = duplicate_units(numbers, &[0]).expect("doubles");
        assert_eq!(apply(numbers, &edit), "1. 甲\n2. 甲\n3. 乙\n");
    }

    #[test]
    fn blocks_make_room_for_a_link() {
        let text = "甲\n\n乙🐈\n\n丙\n\n丁\n";
        let edit = replace_units(text, &[at(text, "丙"), at(text, "甲")], "[[新]]").expect("edits");
        assert_eq!(apply(text, &edit), "[[新]]\n\n乙🐈\n\n丁\n");
        assert_eq!(selected(text, &edit), "[[新]]");
        // The last one, with nothing after it.
        let edit = replace_units("甲\n\n乙", &[3], "[[新]]").expect("edits");
        assert_eq!(apply("甲\n\n乙", &edit), "甲\n\n[[新]]");
        let list = "- 一\n  - [x] 二\n    - 三\n- 四\n";
        let edit = replace_units(list, &[at(list, "  - [x]")], "[[新]]").expect("edits");
        assert_eq!(apply(list, &edit), "- 一\n  - [x] [[新]]\n- 四\n");
        assert_eq!(selected(list, &edit), "[[新]]");
        assert_eq!(replace_units(text, &[1], "x"), None);
    }
}
