//! Workspace-wide index of tasks, daily quick thoughts, diary excerpts, and tags.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use dayleaf_markdown::daily::{DateKey, DayPart, TextFormat, Thought, day_place};
use dayleaf_markdown::todos::{TODO_INBOX, Todo, collect_tags, due_on};

/// How many of the notes changed last are kept; the side column shows as many as it has room for.
const RECENT: usize = 20;

/// Aggregated writing-mode data scanned from the active workspace root.
#[derive(Debug, Default, Clone)]
pub(crate) struct WritingIndex {
    /// All parsed tasks across the workspace (`待辦.md` first, then alphabetical by note).
    pub todos: Vec<Todo>,
    /// Quick thoughts grouped by calendar day.
    pub thoughts: BTreeMap<DateKey, Vec<Thought>>,
    /// Short plain-text excerpt of each diary note (`日記/YYYY-MM-DD.md`).
    pub diary_excerpts: BTreeMap<DateKey, String>,
    /// All dates that have either a non-empty diary or at least one quick thought.
    pub written_days: BTreeSet<DateKey>,
    /// Distinct tags sorted by frequency descending, then alphabetically.
    pub tags: Vec<String>,
    /// Number of open tasks due today or overdue (shown beside `待辦` in the sidebar).
    pub due_today_count: usize,
    /// The notes changed last, newest first; days and the inbox have places of their own.
    pub recent: Vec<PathBuf>,
    /// Whether `待辦.md` exists in the workspace root.
    pub has_inbox: bool,
    /// Monotonic revision bumped after every scan.
    pub revision: u64,
}

impl WritingIndex {
    /// Scan all non-hidden Markdown files beneath `root` and rebuild the writing index.
    pub(crate) fn scan(&mut self, root: &Path, today: DateKey) {
        let mut by_note: Vec<(String, Vec<Todo>)> = Vec::new();
        let mut thoughts: BTreeMap<DateKey, Vec<Thought>> = BTreeMap::new();
        let mut diary_excerpts: BTreeMap<DateKey, String> = BTreeMap::new();
        let mut written_days: BTreeSet<DateKey> = BTreeSet::new();
        let mut has_inbox = false;
        let mut recent: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();

        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name.starts_with('.') {
                    continue;
                }
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_dir() {
                    stack.push(path);
                    continue;
                }
                if !ft.is_file() || !crate::app::workspace::library::is_note(&path) {
                    continue;
                }
                let Ok(rel) = path.strip_prefix(root) else {
                    continue;
                };
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if rel_str != TODO_INBOX
                    && day_place(&rel_str).is_none()
                    && !dayleaf_config::templates::is_template(&rel_str)
                    && let Ok(changed) = entry.metadata().and_then(|meta| meta.modified())
                {
                    recent.push((changed, path.clone()));
                }
                if !dayleaf_markdown::is_markdown(&path) {
                    continue;
                }
                if rel_str == TODO_INBOX {
                    has_inbox = true;
                }
                let Ok(raw) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let (_, text) = TextFormat::decode(&raw);

                let note_todos = Todo::parse_all(&text, &rel_str);
                // The checkboxes of a template are no tasks yet.
                if !note_todos.is_empty() && !dayleaf_config::templates::is_template(&rel_str) {
                    by_note.push((rel_str.clone(), note_todos));
                }

                if let Some((date, part)) = day_place(&rel_str) {
                    match part {
                        DayPart::Diary => {
                            let trimmed = text.trim();
                            if !trimmed.is_empty() {
                                written_days.insert(date);
                                diary_excerpts.insert(date, extract_excerpt(trimmed));
                            }
                        }
                        DayPart::Thoughts => {
                            let parsed = Thought::parse_all(&text, &rel_str);
                            if !parsed.is_empty() {
                                written_days.insert(date);
                                thoughts.insert(date, parsed);
                            }
                        }
                    }
                }
            }
        }

        // Keep `待辦.md` first, then alphabetical by note path (matches iOS `NoteIndex.swift`).
        by_note.sort_by(|(a, _), (b, _)| {
            let a_inbox = a == TODO_INBOX;
            let b_inbox = b == TODO_INBOX;
            b_inbox.cmp(&a_inbox).then_with(|| a.cmp(b))
        });
        let todos: Vec<Todo> = by_note.into_iter().flat_map(|(_, v)| v).collect();
        let tags = collect_tags(&todos);
        let due_today_count = due_on(&todos, today, &std::collections::HashSet::new(), today)
            .into_iter()
            .filter(|t| !t.done)
            .count();

        self.todos = todos;
        self.thoughts = thoughts;
        self.diary_excerpts = diary_excerpts;
        self.written_days = written_days;
        self.tags = tags;
        self.due_today_count = due_today_count;
        self.has_inbox = has_inbox;
        recent.sort_by(|a, b| b.cmp(a));
        recent.truncate(RECENT);
        self.recent = recent.into_iter().map(|(_, path)| path).collect();
        self.revision = self.revision.wrapping_add(1);
    }

    /// Return quick thoughts for `day` (empty slice if none).
    pub(crate) fn thoughts_on(&self, day: DateKey) -> &[Thought] {
        self.thoughts.get(&day).map_or(&[], Vec::as_slice)
    }

    /// Excerpt for a past day card: diary excerpt if present, else joined quick thoughts.
    pub(crate) fn day_excerpt(&self, day: DateKey) -> String {
        if let Some(d) = self.diary_excerpts.get(&day) {
            return d.clone();
        }
        self.thoughts_on(day)
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn extract_excerpt(text: &str) -> String {
    text.lines()
        .map(plain_line)
        .filter(|l| !l.is_empty())
        .take(4)
        .collect::<Vec<_>>()
        .join("\n")
}

/// One Markdown line as the reader sees it: no heading, list, quote or task markers, emphasis
/// marks, or link syntax (`[[note|label]]` → `label`, `[text](url)` → `text`).
fn plain_line(line: &str) -> String {
    let mut s = line.trim().trim_start_matches('#').trim_start();
    for marker in ["> ", "- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ "] {
        if let Some(rest) = s.strip_prefix(marker) {
            s = rest.trim_start();
        }
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if let Some(inner) = rest.strip_prefix("[[")
            && let Some(end) = inner.find("]]")
        {
            let target = &inner[..end];
            out.push_str(target.rsplit('|').next().unwrap_or(target));
            rest = &inner[end + 2..];
        } else if let Some(inner) = rest.strip_prefix('[')
            && let Some(close) = inner.find("](")
            && let Some(end) = inner[close..].find(')')
        {
            out.push_str(&inner[..close]);
            rest = &inner[close + end + 1..];
        } else if rest.starts_with("**") || rest.starts_with("__") || rest.starts_with("~~") {
            rest = &rest[2..];
        } else if c == '`' {
            rest = &rest[1..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod excerpt_tests {
    use super::plain_line;

    #[test]
    fn strips_markdown_syntax_from_excerpt_lines() {
        assert_eq!(plain_line("## 十二月的暖灰紙張"), "十二月的暖灰紙張");
        assert_eq!(plain_line("[[產品設計草稿]]"), "產品設計草稿");
        assert_eq!(
            plain_line("見 [[notes/a|那篇]] 與 [網站](https://x.y)"),
            "見 那篇 與 網站"
        );
        assert_eq!(plain_line("- [ ] **買** `咖啡`"), "買 咖啡");
        assert_eq!(plain_line("> 引用"), "引用");
    }
}
