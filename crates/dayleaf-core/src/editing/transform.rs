//! 整理文字的命令：改大小写、排序行、合并行、删行尾空白、转换缩进和行尾，以及跳到配对的括号、
//! 扩大选区。
//!
//! 每个命令只生成 [`Transaction`]，不直接修改文本。

use crate::editing::edit::{Change, EditKind, Transaction, selected_lines, shift_selection};
use crate::editing::movement;
use crate::editing::selection::Selection;
use crate::text::Lines;

/// 大小写转换的目标形式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    /// 全部大写。
    Upper,
    /// 全部小写。
    Lower,
    /// 每个词的首字母大写，其余小写。
    Title,
}

impl Case {
    /// 返回 `s` 转换为该大小写形式后的字符串。
    pub fn apply(self, s: &str) -> String {
        match self {
            Case::Upper => s.to_uppercase(),
            Case::Lower => s.to_lowercase(),
            Case::Title => title_case(s),
        }
    }
}

/// 把 `s` 转为每个词首字母大写、其余小写的形式。
///
/// 字母的前一个字符不是字母、数字、撇号时，该字母是词首。撇号之前不是字母时，撇号也算分隔符，
/// 因此 `'hello'` 中的 `h` 大写，而 `don't` 不会变成 `Don'T`。
fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let (mut prev, mut before) = (None::<char>, None::<char>);
    for c in s.chars() {
        let starts = match prev {
            None => true,
            Some('\'') => !before.is_some_and(char::is_alphabetic),
            Some(p) => !p.is_alphanumeric(),
        };
        if c.is_alphabetic() && starts {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        before = prev;
        prev = Some(c);
    }
    out
}

/// 返回改变大小写的事务；没有内容需要改变时返回 `None`。
///
/// 有选区时转换选区；没有选区时转换光标所在的词，光标位置不变，转换成更短的文本时夹取到词尾。
pub fn change_case(text: &impl Lines, selection: Selection, case: Case) -> Option<Transaction> {
    let (from, to) = if selection.is_empty() {
        let (start, end) = movement::word_at(text, selection.head);
        let word = text.substring(start, end);
        if !word.chars().any(char::is_alphanumeric) {
            return None;
        }
        (start, end)
    } else {
        (selection.from(), selection.to())
    };

    let old = text.substring(from, to);
    let new = case.apply(&old);
    if new == old {
        return None;
    }

    // 转换后长度可能变化（如 `ß` → `SS`），选区随新文本调整。
    let len = new.chars().count();
    let after = if selection.is_empty() {
        Selection::point(selection.head.min(from + len))
    } else if selection.anchor <= selection.head {
        Selection::new(from, from + len)
    } else {
        Selection::new(from + len, from)
    };
    Some(Transaction::new(
        vec![Change {
            start: from,
            removed: old,
            inserted: new,
        }],
        selection,
        after,
        EditKind::Other,
    ))
}

/// 全角 ASCII（含全角空格 `\u{3000}`）与半角 ASCII（含半角空格 `0x20`）互转。
fn convert_width_str(s: &str, to_half: bool) -> String {
    s.chars()
        .map(|c| {
            if to_half {
                match c {
                    '\u{3000}' => ' ',
                    '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
                    _ => c,
                }
            } else {
                match c {
                    ' ' => '\u{3000}',
                    '!'..='~' => char::from_u32(c as u32 + 0xFEE0).unwrap_or(c),
                    _ => c,
                }
            }
        })
        .collect()
}

/// 在全角与半角 ASCII（含空格）之间智能互转：
/// 若范围中含全角 ASCII 字符或全角空格则转为半角，否则将半角 ASCII 转为全角。
/// 有选区时转换选区，无选区时转换光标所在整行。
pub fn convert_full_half_width(text: &impl Lines, selection: Selection) -> Option<Transaction> {
    let (from, to) = if selection.is_empty() {
        let (line, _) = text.pos_to_line_col(selection.head);
        let start = text.line_start(line);
        let end = text.line_end(line);
        if start == end {
            return None;
        }
        (start, end)
    } else {
        (selection.from(), selection.to())
    };

    let old = text.substring(from, to);
    let has_full = old
        .chars()
        .any(|c| matches!(c, '\u{3000}' | '\u{FF01}'..='\u{FF5E}'));
    let new = convert_width_str(&old, has_full);
    if new == old {
        return None;
    }

    let len = new.chars().count();
    let after = if selection.is_empty() {
        Selection::point(selection.head.min(from + len))
    } else if selection.anchor <= selection.head {
        Selection::new(from, from + len)
    } else {
        Selection::new(from + len, from)
    };
    Some(Transaction::new(
        vec![Change {
            start: from,
            removed: old,
            inserted: new,
        }],
        selection,
        after,
        EditKind::Other,
    ))
}

/// 返回排序涉及的行范围（起止行号，含两端）。
///
/// 选区覆盖多行时取这些行；选区在一行之内时取整个文件。
fn lines_to_sort(text: &impl Lines, selection: Selection) -> (usize, usize) {
    if sorts_whole_file(text, selection) {
        (0, text.line_count() - 1)
    } else {
        selected_lines(text, selection)
    }
}

/// 是否排序会作用于整个文件，即选区是否在一行之内。
///
/// 调用方据此在文件过大时先拦截，不执行排序。
pub fn sorts_whole_file(text: &impl Lines, selection: Selection) -> bool {
    let (first, last) = selected_lines(text, selection);
    first == last
}

/// 返回按 `descending` 排序选中行的事务；顺序已符合要求时返回 `None`。
///
/// 选区在一行之内时排整个文件。行与行之间的换行符留在原处，只调换行的内容。比较时先忽略大小写，
/// 相同时小写在前。
pub fn sort_lines(
    text: &impl Lines,
    selection: Selection,
    descending: bool,
) -> Option<Transaction> {
    let (first, mut last) = lines_to_sort(text, selection);
    // 文件以换行符结尾时，末尾的空行不参加排序，否则该空行会排到最前面。
    if last > first && last + 1 == text.line_count() && text.line_len(last) == 0 {
        last -= 1;
    }
    if first >= last {
        return None;
    }

    let lines: Vec<String> = (first..=last)
        .map(|l| text.line_content(l).slice().to_string())
        .collect();
    // 每行的小写形式只算一次。若每次比较都重新计算，n 行约需 2·n·log₂n 次字符串分配
    // （估算，10 万行约 330 万次）。
    let mut sorted: Vec<(String, &str)> = lines
        .iter()
        .map(|line| (line.to_lowercase(), line.as_str()))
        .collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(a.1)));
    if descending {
        sorted.reverse();
    }
    if sorted
        .iter()
        .map(|&(_, line)| line)
        .eq(lines.iter().map(String::as_str))
    {
        return None;
    }

    let (start, end) = (text.line_start(first), text.line_end(last));
    let mut inserted = String::new();
    // 排序后各行的（开头位置，字符数），用于换算选区的新位置。
    let mut placed = Vec::with_capacity(sorted.len());
    let mut at = start;
    for (i, &(_, line)) in sorted.iter().enumerate() {
        let len = line.chars().count();
        placed.push((at, len));
        inserted.push_str(line);
        at += len;
        if i + first < last {
            let l = first + i;
            let separator = text.substring(text.line_end(l), text.line_start(l + 1));
            at += separator.chars().count();
            inserted.push_str(&separator);
        }
    }
    // 各行长短变了，但总长度不变：选区两端留在原来的行号和列上，列不超过该行新的长度。
    // 直接沿用原来的位置可能落进 CRLF 的两个字符之间。
    let keep = |pos: usize| {
        let (line, col) = text.pos_to_line_col(pos);
        match line.checked_sub(first).and_then(|i| placed.get(i)) {
            Some(&(line_start, len)) => line_start + col.min(len),
            None => pos,
        }
    };
    let after = Selection::new(keep(selection.anchor), keep(selection.head));
    Some(Transaction::new(
        vec![Change {
            start,
            removed: text.substring(start, end),
            inserted,
        }],
        selection,
        after,
        EditKind::Other,
    ))
}

/// 返回删除每一行末尾空格和制表符的事务；没有可删内容时返回 `None`。
///
/// 全角空格视为内容，不删除。选区随文本调整。
pub fn trim_trailing_whitespace(text: &impl Lines, selection: Selection) -> Option<Transaction> {
    let mut changes = Vec::new();
    let mut removed_total = 0;
    for line in 0..text.line_count() {
        let content = text.line_content(line);
        let slice = content.slice();
        let len = slice.len_chars();
        let blank = slice
            .chars_at(len)
            .reversed()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .count();
        if blank == 0 {
            continue;
        }
        changes.push(Change {
            start: text.line_start(line) + len - blank - removed_total,
            removed: slice.slice(len - blank..).to_string(),
            inserted: String::new(),
        });
        removed_total += blank;
    }
    if changes.is_empty() {
        return None;
    }
    let after = shift_selection(selection, &changes);
    Some(Transaction::new(changes, selection, after, EditKind::Other))
}

/// 返回转换每行缩进的事务；缩进已符合要求时返回 `None`。
///
/// 默认把缩进全部换成空格；`to_tabs` 为真时尽量换成制表符，凑不满一个制表符的空格保留。制表符按
/// `tab_width` 个显示列折算，`tab_width` 小于 1 时按 1 处理。
pub fn convert_indentation(
    text: &impl Lines,
    selection: Selection,
    to_tabs: bool,
    tab_width: usize,
) -> Option<Transaction> {
    let tab_width = tab_width.max(1);
    let mut changes = Vec::new();
    let mut shift: isize = 0;
    for line in 0..text.line_count() {
        let content = text.line_content(line);
        let slice = content.slice();
        let lead = crate::text::leading_whitespace(slice);
        if lead == 0 {
            continue;
        }
        // 缩进已是目标写法时跳过，不必先拼出新旧两份缩进再比较。缩进只含空格和制表符：转成空格
        // 时没有制表符即可；转成制表符时，应是若干制表符之后跟凑不满一个制表符的空格。
        let done = if to_tabs {
            let tabs = slice.chars().take_while(|&c| c == '\t').count();
            lead - tabs < tab_width && slice.chars().skip(tabs).take(lead - tabs).all(|c| c == ' ')
        } else {
            slice.chars().take(lead).all(|c| c == ' ')
        };
        if done {
            continue;
        }
        let cells = crate::text::indent_cells(slice, tab_width);
        let new = if to_tabs {
            "\t".repeat(cells / tab_width) + &" ".repeat(cells % tab_width)
        } else {
            " ".repeat(cells)
        };
        let delta = new.chars().count() as isize - lead as isize;
        changes.push(Change {
            start: text.line_start(line).saturating_add_signed(shift),
            removed: slice.slice(..lead).to_string(),
            inserted: new,
        });
        shift += delta;
    }
    if changes.is_empty() {
        return None;
    }
    let after = shift_selection(selection, &changes);
    Some(Transaction::new(changes, selection, after, EditKind::Other))
}

/// 返回把所有换行符替换为 `ending` 的事务；换行符已全部是 `ending` 时返回 `None`。
///
/// `ending` 取 `"\n"`、`"\r\n"` 或 `"\r"` 之一。
pub fn change_line_endings(
    text: &impl Lines,
    selection: Selection,
    ending: &str,
) -> Option<Transaction> {
    let mut changes = Vec::new();
    let mut shift: isize = 0;
    let target = ending.chars().count();
    for line in 0..text.line_count().saturating_sub(1) {
        let (end, next) = (text.line_end(line), text.line_start(line + 1));
        let len = next - end;
        // 换行符只有 LF、CRLF、CR 三种：两个字符的一定是 CRLF，不必取出原文比较；都是一个字符
        // 时必须取出来才分得清 LF 和 CR（`char_at` 的默认实现把换行符一律报告为 `\n`）。
        let old = match (len, target) {
            (2, 2) => continue,
            (1, 1) => match text.substring(end, next) {
                old if old == ending => continue,
                old => old,
            },
            _ => text.substring(end, next),
        };
        let delta = target as isize - len as isize;
        changes.push(Change {
            start: end.saturating_add_signed(shift),
            removed: old,
            inserted: ending.to_owned(),
        });
        shift += delta;
    }
    if changes.is_empty() {
        return None;
    }
    let after = shift_selection(selection, &changes);
    Some(Transaction::new(changes, selection, after, EditKind::Other))
}

#[cfg(test)]
mod tests;
