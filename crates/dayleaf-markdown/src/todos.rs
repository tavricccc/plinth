//! Shared task (`- [ ] ... #tag @YYYY-MM-DD`, also `📅 YYYY-MM-DD`) parsing, filtering, and safe editing rules
//! matching `ios/Dayleaf/Core/Todo.swift`.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::daily::{DateKey, append_blocks, diary_date};

/// Workspace-relative path for inbox tasks that do not belong to a specific note.
pub const TODO_INBOX: &str = "待辦.md";

/// One task line extracted from any Markdown note in the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Todo {
    /// Stable identity `"{note}#{source}#{count}"` across edits to other lines.
    pub id: String,
    /// Relative path of the containing note.
    pub note: String,
    /// Byte offset of the start of the task line (in normalized LF text).
    pub line_start: usize,
    /// Raw text after `- [ ] ` / `- [x] ` trimmed of surrounding whitespace.
    pub source: String,
    /// Task text with the tags and the due date removed (Markdown kept).
    pub body: String,
    /// Plain display text (`body` with inline Markdown markers stripped).
    pub text: String,
    /// Tags extracted in appearance order without leading `#`.
    pub tags: Vec<String>,
    /// Due date: explicit (`@YYYY-MM-DD`, `📅 YYYY-MM-DD`) or inherited from a diary note's date.
    pub day: Option<DateKey>,
    /// Whether the checkbox is checked (`[x]` / `[X]`).
    pub done: bool,
}

impl Todo {
    /// Whether this task has a due date strictly earlier than `today`.
    pub fn is_late(&self, today: DateKey) -> bool {
        self.day.is_some_and(|d| d < today)
    }

    /// Parse all tasks from `text` belonging to `note`.
    pub fn parse_all(text: &str, note: &str) -> Vec<Self> {
        if !text.contains("[ ]") && !text.contains("[x]") && !text.contains("[X]") {
            return Vec::new();
        }
        let note_day = diary_date(note);
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut out = Vec::new();

        for (marker_start, checked) in crate::task_markers(text) {
            let line_start = text[..marker_start].rfind('\n').map_or(0, |n| n + 1);
            let line_end = text[marker_start..]
                .find('\n')
                .map_or(text.len(), |n| marker_start + n);
            let after_marker = (marker_start + 3).min(line_end);
            let source = text[after_marker..line_end].trim();
            let parts = parse_parts(source);
            if parts.body.is_empty() {
                continue;
            }
            let plain = plain_inline_text(&parts.body);
            let display = if plain.is_empty() {
                parts.body.clone()
            } else {
                plain
            };
            let count = *seen
                .entry(source.to_owned())
                .and_modify(|c| *c += 1)
                .or_insert(0);
            out.push(Self {
                id: format!("{note}#{source}#{count}"),
                note: note.to_owned(),
                line_start,
                source: source.to_owned(),
                body: parts.body,
                text: display,
                tags: parts.tags,
                day: parts.day.or(note_day),
                done: checked,
            });
        }
        out
    }

    /// Format the text following `- [ ] `: `body #tag1 #tag2 @YYYY-MM-DD`.
    ///
    /// If `note_day` equals the resulting due date, `@YYYY-MM-DD` is omitted (diary convention).
    pub fn format_source(
        body: &str,
        extra_tags: &[String],
        day: Option<DateKey>,
        note_day: Option<DateKey>,
    ) -> String {
        Self::format_instead_of("", body, extra_tags, day, note_day)
    }

    /// The same for a task that was written as `old`: the date keeps its sign, and only the date changes if
    /// the rest is the same.
    fn format_instead_of(
        old: &str,
        body: &str,
        extra_tags: &[String],
        day: Option<DateKey>,
        note_day: Option<DateKey>,
    ) -> String {
        let (parts, last) = (parse_parts(body), parse_parts(old));
        let mut all_tags = parts.tags;
        for tag in extra_tags {
            if is_valid_tag(tag) && !all_tags.contains(tag) {
                all_tags.push(tag.clone());
            }
        }
        let effective_day = day.or(parts.day);
        let written_day = effective_day.filter(|&d| Some(d) != note_day);

        if let (Some(day), Some((_, stamp))) = (written_day, &last.date)
            && parts.body == last.body
            && all_tags == last.tags
        {
            let (before, after) = (&old[..stamp.start], &old[stamp.end..]);
            return format!("{before}{}{after}", day.stamp());
        }

        let mut chunks = Vec::new();
        if !parts.body.is_empty() {
            chunks.push(parts.body);
        }
        for tag in all_tags {
            chunks.push(format!("#{tag}"));
        }
        if let Some(d) = written_day {
            let sign = parts.date.or(last.date).map_or("@", |(sign, _)| sign);
            chunks.push(format!("{sign}{}", d.stamp()));
        }
        chunks.join(" ")
    }

    /// Normalize raw user input into a valid tag name, or `None` if invalid (e.g. `#12`).
    pub fn normalize_tag(raw: &str) -> Option<String> {
        let name: String = raw
            .split(|c: char| c.is_whitespace() || c == '#')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        is_valid_tag(&name).then_some(name)
    }
}

/// Check whether `name` (without `#`) is a valid task tag:
/// at least one alphabetic character, and all characters alphanumeric or `_`, `-`, `/`.
pub fn is_valid_tag(name: &str) -> bool {
    name.chars().any(char::is_alphabetic)
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '/'))
}

struct Parts<'a> {
    body: String,
    tags: Vec<String>,
    day: Option<DateKey>,
    /// What stands before the date (`@`, or a calendar with or without a space), and where the date is.
    date: Option<(&'a str, Range<usize>)>,
}

/// What follows the calendar sign that other note apps write before a due date.
fn after_calendar(word: &str) -> Option<&str> {
    let rest = word.strip_prefix('📅')?;
    Some(rest.strip_prefix('\u{fe0f}').unwrap_or(rest))
}

/// Split a task into its text, tags and due date, in whatever order they are written.
fn parse_parts(source: &str) -> Parts<'_> {
    let mut words = Vec::new();
    let mut tags = Vec::new();
    let mut date = None;
    let mut day = None;
    let mut at = 0;
    let placed = source.split(' ').map(|word| {
        let start = at;
        at += word.len() + 1;
        (start, word)
    });
    let mut rest = placed.filter(|(_, word)| !word.is_empty()).peekable();
    while let Some((start, word)) = rest.next() {
        if let Some(tag) = word.strip_prefix('#')
            && is_valid_tag(tag)
        {
            if !tags.iter().any(|known| known == tag) {
                tags.push(tag.to_owned());
            }
            continue;
        }
        let joined = word.strip_prefix('@').or_else(|| after_calendar(word));
        // The date may be the next word after a calendar, but not after an `@`.
        let apart = joined == Some("") && !word.starts_with('@');
        let stamp = if apart {
            rest.peek().copied()
        } else {
            joined.map(|stamp| (start + word.len() - stamp.len(), stamp))
        };
        if let Some((from, stamp)) = stamp
            && let Some(parsed) = DateKey::parse(stamp)
        {
            day = Some(parsed);
            date = Some((&source[start..from], from..from + stamp.len()));
            if apart {
                rest.next();
            }
            continue;
        }
        words.push(word);
    }
    Parts {
        body: words.join(" "),
        tags,
        day,
        date,
    }
}

fn plain_inline_text(markdown: &str) -> String {
    let parsed = crate::parse(markdown);
    let mut out = String::new();
    for block in &parsed.blocks {
        if let crate::Block::Paragraph(inline) = block {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(inline.text.trim());
        }
    }
    out
}

/// Sort tasks by due date ascending (undated last), preserving original order within each date.
pub fn sort_by_day(todos: &mut [Todo]) {
    let mut indexed: Vec<(usize, Todo)> = std::mem::take(&mut todos.to_vec())
        .into_iter()
        .enumerate()
        .collect();
    indexed.sort_by(|(ia, a), (ib, b)| {
        let ka = a.day.map(|d| d.to_days()).unwrap_or(i64::MAX);
        let kb = b.day.map(|d| d.to_days()).unwrap_or(i64::MAX);
        ka.cmp(&kb).then_with(|| ia.cmp(ib))
    });
    for (dst, (_, src)) in todos.iter_mut().zip(indexed) {
        *dst = src;
    }
}

/// Filter tasks due on `day`. On `today`, also includes overdue open tasks and recently `ticked` ids.
pub fn due_on(todos: &[Todo], day: DateKey, ticked: &HashSet<String>, today: DateKey) -> Vec<Todo> {
    let is_today = day == today;
    let mut matched: Vec<Todo> = todos
        .iter()
        .filter(|todo| {
            let Some(due) = todo.day else {
                return false;
            };
            due == day
                || (is_today && todo.is_late(today) && (!todo.done || ticked.contains(&todo.id)))
        })
        .cloned()
        .collect();
    sort_by_day(&mut matched);
    matched
}

/// Collect all distinct tags sorted by frequency descending, then alphabetically.
pub fn collect_tags(todos: &[Todo]) -> Vec<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for todo in todos {
        for tag in &todo.tags {
            *counts.entry(tag.as_str()).or_default() += 1;
        }
    }
    let mut tags: Vec<(&str, usize)> = counts.into_iter().collect();
    tags.sort_by(|(ta, ca), (tb, cb)| cb.cmp(ca).then_with(|| ta.cmp(tb)));
    tags.into_iter().map(|(t, _)| t.to_owned()).collect()
}

/// Append one or more task lines (from quick capture) to `待辦.md`.
pub fn append_tasks(
    existing: &str,
    raw: &str,
    tags: &[String],
    day: Option<DateKey>,
) -> Option<String> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let formatted = Todo::format_source(trimmed, tags, day, None);
        if !formatted.is_empty() {
            lines.push(format!("- [ ] {formatted}"));
        }
    }
    if lines.is_empty() {
        return None;
    }
    Some(append_blocks(existing, &lines.join("\n")))
}

/// Verify `todo` still exists at its identity in `content` and toggle `[ ]` <-> `[x]`.
pub fn toggle_todo(content: &str, todo: &Todo) -> Option<String> {
    let current = Todo::parse_all(content, &todo.note)
        .into_iter()
        .find(|t| t.id == todo.id)?;
    let line_end = content[current.line_start..]
        .find('\n')
        .map_or(content.len(), |n| current.line_start + n);
    let line = &content[current.line_start..line_end];
    let bracket_rel = line
        .find("[ ]")
        .or_else(|| line.find("[x]"))
        .or_else(|| line.find("[X]"))?;
    let mark_idx = current.line_start + bracket_rel + 1;
    let mut out = String::with_capacity(content.len());
    out.push_str(&content[..mark_idx]);
    out.push(if current.done { ' ' } else { 'x' });
    out.push_str(&content[mark_idx + 1..]);
    Some(out)
}

/// Verify `todo` still exists in `content` and rewrite its body, tags, and due date.
pub fn update_todo(
    content: &str,
    todo: &Todo,
    new_body: &str,
    new_tags: &[String],
    new_day: Option<DateKey>,
) -> Option<String> {
    let current = Todo::parse_all(content, &todo.note)
        .into_iter()
        .find(|t| t.id == todo.id)?;
    let line_end = content[current.line_start..]
        .find('\n')
        .map_or(content.len(), |n| current.line_start + n);
    let line = &content[current.line_start..line_end];
    let bracket_rel = line
        .find("[ ]")
        .or_else(|| line.find("[x]"))
        .or_else(|| line.find("[X]"))?;
    let prefix = &line[..bracket_rel + 3];
    let note_day = diary_date(&todo.note);
    let new_body = new_body.trim();
    let formatted = Todo::format_instead_of(&current.source, new_body, new_tags, new_day, note_day);
    let mut out = String::with_capacity(content.len() + formatted.len());
    out.push_str(&content[..current.line_start]);
    out.push_str(prefix);
    out.push(' ');
    out.push_str(&formatted);
    out.push_str(&content[line_end..]);
    Some(out)
}

/// Delete `todo` and any more-indented nested child lines immediately beneath it.
pub fn delete_todo(content: &str, todo: &Todo) -> Option<String> {
    let current = Todo::parse_all(content, &todo.note)
        .into_iter()
        .find(|t| t.id == todo.id)?;
    let base_indent = leading_indent(&content[current.line_start..]);
    let mut end = content[current.line_start..]
        .find('\n')
        .map_or(content.len(), |n| current.line_start + n + 1);
    while end < content.len() {
        let next_end = content[end..]
            .find('\n')
            .map_or(content.len(), |n| end + n + 1);
        let next_line = &content[end..next_end];
        if next_line.trim().is_empty() {
            break;
        }
        if leading_indent(next_line) > base_indent {
            end = next_end;
        } else {
            break;
        }
    }
    let mut out = String::with_capacity(content.len());
    out.push_str(&content[..current.line_start]);
    out.push_str(&content[end..]);
    Some(out)
}

fn leading_indent(line: &str) -> usize {
    line.bytes()
        .take_while(|&b| b == b' ' || b == b'\t')
        .map(|b| if b == b'\t' { 4 } else { 1 })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_keeps_how_the_date_is_written() {
        let edit = |line: &str, body: Option<&str>, tags: Option<&[&str]>, day: Option<&str>| {
            let content = format!("- [ ] {line}\n");
            let todo = &Todo::parse_all(&content, "a.md")[0];
            let tags = tags.map_or(todo.tags.clone(), |tags| {
                tags.iter().map(ToString::to_string).collect()
            });
            let day = day.and_then(DateKey::parse);
            let text = update_todo(&content, todo, body.unwrap_or(&todo.body), &tags, day).unwrap();
            text.trim_end().strip_prefix("- [ ] ").unwrap().to_owned()
        };
        let next = Some("2026-12-31");
        for (line, moved) in [
            ("買 📅 2026-12-24 #家務", "買 📅 2026-12-31 #家務"),
            ("📅2026-12-24 買  貓砂", "📅2026-12-31 買  貓砂"),
            ("買 @2026-12-24 #家務", "買 @2026-12-31 #家務"),
            ("買 #家務", "買 #家務 @2026-12-31"),
        ] {
            assert_eq!(edit(line, None, None, next), moved);
        }
        let line = "買 📅 2026-12-24 #家務";
        assert_eq!(edit(line, Some("賣"), None, next), "賣 #家務 📅 2026-12-31");
        assert_eq!(edit(line, None, Some(&[]), next), "買 📅 2026-12-31");
        assert_eq!(edit(line, None, None, None), "買 #家務");
    }

    #[test]
    fn tags_and_dates_are_read_in_any_order() {
        for line in [
            "買貓砂 #家務 @2026-12-24",
            "買貓砂 @2026-12-24 #家務",
            "買貓砂 #家務 📅 2026-12-24",
            "買貓砂 📅 2026-12-24 #家務",
            "📅 2026-12-24 #家務 買貓砂",
            "買貓砂 📅2026-12-24 #家務",
            "買貓砂 📅\u{fe0f} 2026-12-24 #家務",
        ] {
            let todos = Todo::parse_all(&format!("- [ ] {line}\n"), "a.md");
            assert_eq!(todos[0].body, "買貓砂", "{line}");
            assert_eq!(todos[0].tags, ["家務"], "{line}");
            assert_eq!(todos[0].day, DateKey::parse("2026-12-24"), "{line}");
        }
        // Without a date the sign is ordinary text.
        for line in ["看 📅 行事曆", "看 📅"] {
            let todos = Todo::parse_all(&format!("- [ ] {line}\n"), "a.md");
            assert_eq!((todos[0].body.as_str(), todos[0].day), (line, None));
        }
    }

    #[test]
    fn tasks_tags_dates_and_diary_inheritance_match_ios() {
        let monday = DateKey::parse("2026-12-21").unwrap();
        let friday = monday.add_days(4);

        let inbox = append_tasks(
            "",
            "買**禮物** @2026-12-25 #生活 a#b #12\n\n 讀書 ",
            &["學校".to_owned()],
            None,
        )
        .unwrap();
        assert_eq!(
            inbox,
            "- [ ] 買**禮物** a#b #12 #生活 #學校 @2026-12-25\n- [ ] 讀書 #學校\n"
        );

        let mut all = Todo::parse_all(&inbox, TODO_INBOX);
        all.extend(Todo::parse_all(
            "- [ ] 寫在日記裡\n- [x] 好了 @2026-12-21\n",
            "日記/2026-12-20.md",
        ));

        assert_eq!(collect_tags(&all), ["學校", "生活"]);
        assert_eq!(all[0].text, "買禮物 a#b #12");
        assert_eq!(all[0].day, Some(friday));

        let empty = HashSet::new();
        assert_eq!(
            due_on(&all, monday, &empty, monday)
                .into_iter()
                .map(|t| t.text)
                .collect::<Vec<_>>(),
            ["寫在日記裡", "好了"]
        );
        assert_eq!(
            due_on(&all, friday, &empty, monday)
                .into_iter()
                .map(|t| t.text)
                .collect::<Vec<_>>(),
            ["買禮物 a#b #12"]
        );

        // Editing a diary task keeping its diary date omits `@YYYY-MM-DD`.
        let diary_src = "- [ ] 寫在日記裡\n- [x] 好了 @2026-12-21\n";
        let diary_todos = Todo::parse_all(diary_src, "日記/2026-12-20.md");
        let updated = update_todo(
            diary_src,
            &diary_todos[0],
            "改過",
            &["生活".to_owned()],
            diary_todos[0].day,
        )
        .unwrap();
        assert_eq!(updated, "- [ ] 改過 #生活\n- [x] 好了 @2026-12-21\n");

        // Deleting a task removes indented nested children too.
        let nested = "- [ ] 父項目\n  - 子項目\n- [ ] 下一件\n";
        let nested_todos = Todo::parse_all(nested, TODO_INBOX);
        assert_eq!(
            delete_todo(nested, &nested_todos[0]).unwrap(),
            "- [ ] 下一件\n"
        );

        // Tag normalization matches iOS.
        assert_eq!(
            Todo::normalize_tag(" #新 專案 ").as_deref(),
            Some("新-專案")
        );
        assert_eq!(Todo::normalize_tag("#12"), None);
    }

    #[test]
    fn toggle_rejects_stale_todo_when_file_changed() {
        let src = "- [ ] 買**貓砂**\n";
        let todo = Todo::parse_all(src, "a.md").remove(0);
        let toggled = toggle_todo(src, &todo).unwrap();
        assert_eq!(toggled, "- [x] 買**貓砂**\n");
        assert_eq!(toggle_todo("全部改掉了\n", &todo), None);
    }
}
