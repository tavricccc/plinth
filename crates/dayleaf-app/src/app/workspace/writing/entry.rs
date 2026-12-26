//! The line to write in, at the bottom of Today and Tasks: one task or one thought at a time.

use dayleaf_markdown::daily::DateKey;
use dayleaf_markdown::task_words::{TaskWords, day_name, read_task};
use dayleaf_render::Rect;
use winit::keyboard::{Key, NamedKey};

use super::{active_diary_day, local_today};
use crate::app::input::keyboard::KeyPress;
use crate::app::{App, Focus};
use crate::field::TextField;

/// What is being written, and where the line is.
#[derive(Default)]
pub(crate) struct EntryState {
    pub input: TextField,
    /// A thought rather than a task.
    pub thought: bool,
    pub hits: EntryHits,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct EntryHits {
    pub bar: Rect,
    /// Switches between task and thought.
    pub kind: Rect,
}

impl EntryState {
    /// The date found in what is written, the way people say it.
    pub(crate) fn understood_day(&self, today: DateKey) -> Option<String> {
        if self.thought {
            return None;
        }
        let day = read_task(self.input.text(), today).day?;
        Some(day_name(day, today))
    }

    pub(crate) fn switch(&mut self) {
        self.thought = !self.thought;
    }
}

impl App {
    /// Whether the page on screen ends in a line to write in.
    pub(crate) fn entry_shown(&self) -> bool {
        self.tasks_shown() || self.layout.day_panel.h > 0.0
    }

    /// Put the caret in the line, or back in the diary when it is there already.
    pub(crate) fn toggle_entry_focus(&mut self) {
        self.focus = if self.focus != Focus::Entry && self.entry_shown() {
            Focus::Entry
        } else {
            Focus::Editor
        };
        self.reset_blink();
        self.request_redraw();
    }

    /// Write something down: in the line when it is on screen, else in the panel.
    pub(crate) fn quick_capture(&mut self) {
        if self.entry_shown() && !self.writing.capture.open {
            self.focus = Focus::Entry;
            self.reset_blink();
            self.request_redraw();
        } else {
            self.open_capture(None);
        }
    }

    pub(in crate::app) fn on_key_entry(&mut self, event: &KeyPress, base: &str, cmd: bool) {
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => self.focus = Focus::Editor,
            Key::Named(NamedKey::Enter) => self.send_entry(),
            Key::Named(NamedKey::Tab) => self.writing.entry.switch(),
            _ => self.on_key_field(event, base, cmd),
        }
        self.request_redraw();
    }

    /// Press on the line at (`x`, `y`); false when it is somewhere else.
    pub(in crate::app) fn press_entry(&mut self, x: f32, y: f32) -> bool {
        let hits = self.writing.entry.hits;
        if !hits.bar.contains(x, y) {
            return false;
        }
        self.commit_inline_task_edit();
        self.focus = Focus::Entry;
        if hits.kind.contains(x, y) {
            self.writing.entry.switch();
        } else {
            self.click_field(x, y);
        }
        self.request_redraw();
        true
    }

    /// Keep what is written: on the day that is open, unless the words name another one.
    pub(crate) fn send_entry(&mut self) {
        let text = self.writing.entry.input.text().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let today = local_today();
        let open_day = active_diary_day(self).filter(|_| !self.writing.area_active);
        let undo = if self.writing.entry.thought {
            self.jot_thought(&text, open_day)
        } else {
            let TaskWords {
                body,
                day,
                mut tags,
            } = read_task(&text, today);
            // A task written while only one tag is shown would vanish without it.
            if self.tasks_shown()
                && let Some(tag) = &self.writing.tasks.tag_filter
                && !tags.contains(tag)
            {
                tags.push(tag.clone());
            }
            let body = if body.is_empty() { &text } else { &body };
            self.add_tasks_to_inbox(body, &tags, day.or(open_day))
                .inspect(|_| {
                    self.writing.day.panel_scroll = 0.0;
                })
        };
        let Some(undo) = undo else {
            return;
        };
        self.writing.entry.input.set_text("");
        if !self.entry_result_shown(&text, open_day, today) {
            let said = if self.writing.entry.thought {
                "已加到隨手記"
            } else {
                "已加到待辦"
            };
            self.writing.show_notice(said, Some(undo));
        }
        self.request_redraw();
    }

    /// Whether what was just written can be seen on this page.
    fn entry_result_shown(&self, text: &str, open_day: Option<DateKey>, today: DateKey) -> bool {
        match (self.writing.entry.thought, open_day) {
            (true, day) => day.is_some(),
            (false, None) => true,
            (false, Some(open)) => read_task(text, today).day.is_none_or(|day| day == open),
        }
    }
}
