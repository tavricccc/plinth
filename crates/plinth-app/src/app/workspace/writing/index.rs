//! Workspace-wide index of tasks, daily quick thoughts, diary excerpts, and tags.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use plinth_markdown::daily::{DateKey, DayPart, TextFormat, Thought, day_place};
use plinth_markdown::todos::{TODO_INBOX, Todo, collect_tags, due_on};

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
                if !ft.is_file() || !plinth_markdown::is_markdown(&path) {
                    continue;
                }
                let Ok(rel) = path.strip_prefix(root) else {
                    continue;
                };
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if rel_str == TODO_INBOX {
                    has_inbox = true;
                }
                let Ok(raw) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let (_, text) = TextFormat::decode(&raw);

                let note_todos = Todo::parse_all(&text, &rel_str);
                if !note_todos.is_empty() {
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
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| l.trim_start_matches('#').trim())
        .take(4)
        .collect::<Vec<_>>()
        .join("\n")
}
