//! Blocks as units that are moved and deleted as a whole, with the rules of the desktop app.

use plinth_markdown::blocks::{
    BlockUnit, BlockUnitKind, DropTarget, plan_delete_units, plan_move_units, scan_units,
};
use plinth_markdown::parse;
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

/// Moves the unit that starts at `from` before or after the one that starts at `to`. List items
/// take on the indent and the marker of the list they end up in.
pub fn move_unit(text: &str, from: usize, to: usize, after: bool) -> Option<Edit> {
    let index = Utf16Index::new(text);
    let doc = parse(text);
    let units = scan_units(text, &doc);
    let find = |at: usize| {
        let at = index.byte(at);
        units.iter().find(|unit| unit.range.start == at)
    };
    let (source, target) = (find(from)?, find(to)?);
    if !is_item(source) && target.list_depth > 0 {
        return None;
    }
    let drop = DropTarget {
        insert_at: if after {
            target.range.end
        } else {
            target.range.start
        },
        list_context: match target.kind {
            BlockUnitKind::ListItem { indent, marker } if is_item(source) => Some((indent, marker)),
            _ => None,
        },
    };
    let range = source.range.clone();
    let plan = plan_move_units(text, &doc, &[range], &drop, text.contains("\r\n"))?;
    Some(in_utf16(text, &index, plan))
}

/// Deletes the unit that starts at `at` together with the blank lines it leaves behind.
pub fn delete_unit(text: &str, at: usize) -> Option<Edit> {
    let index = Utf16Index::new(text);
    let doc = parse(text);
    let start = index.byte(at);
    let unit = scan_units(text, &doc)
        .into_iter()
        .find(|unit| unit.range.start == start)?;
    let plan = plan_delete_units(text, &doc, &[unit.range], text.contains("\r\n"))?;
    Some(in_utf16(text, &index, plan))
}

fn in_utf16(
    text: &str,
    index: &Utf16Index,
    (range, new, caret): (std::ops::Range<usize>, String, usize),
) -> Edit {
    let next = [&text[..range.start], &new, &text[range.end..]].concat();
    let caret = Utf16Index::new(&next).utf16(caret);
    Edit {
        start: index.utf16(range.start),
        end: index.utf16(range.end),
        text: new,
        select_start: caret,
        select_end: caret,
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
        let up = move_unit(text, image, 0, false).expect("moves up");
        assert_eq!(apply(text, &up), "![](a.png)\n\n甲🐈\n\n乙\n");
        let down = move_unit(text, image, at(text, "乙"), true).expect("moves down");
        assert_eq!(apply(text, &down), "甲🐈\n\n乙\n\n![](a.png)\n");
        // Where it already is.
        assert_eq!(move_unit(text, image, 0, true), None);
    }

    #[test]
    fn list_items_adopt_the_list_they_are_dropped_in() {
        let text = "- 一\n- 二\n\n1. 甲\n2. 乙\n";
        let moved = move_unit(text, at(text, "- 一"), at(text, "1. "), true).expect("moves");
        assert_eq!(apply(text, &moved), "- 二\n\n1. 甲\n2. 一\n3. 乙\n");
        // Other blocks do not end up inside of nested lists.
        let text = "段落\n\n- 一\n  - 二\n";
        assert_eq!(move_unit(text, 0, at(text, "  - 二"), true), None);
    }

    #[test]
    fn deleting_a_block_closes_the_gap() {
        let text = "甲\n\n![](a.png)\n\n乙\n";
        let edit = delete_unit(text, at(text, "![")).expect("deletes");
        assert_eq!(apply(text, &edit), "甲\n\n乙\n");
        assert_eq!(delete_unit(text, 1), None);
    }
}
