//! Mouse, keyboard, and scroll event handling for the writing areas (`Calendar`, `Tasks`,
//! `DayView`, `AreaBar`, `CapturePanel`, and `WritingNotice`).

use plinth_markdown::daily::DayPart;
use plinth_markdown::todos::Todo;
use winit::event::MouseButton;
use winit::keyboard::{Key, NamedKey};

use super::capture::{CaptureChoice, CaptureMode, DayChipAction, NoteStart, TagChipAction};
use super::{DayPartState, WritingArea, active_diary_day, from_simple_date, local_today};
use crate::app::input::keyboard::KeyPress;
use crate::app::{App, Focus};
use crate::field::TextField;

impl App {
    /// Intercept mouse clicks belonging to writing overlays or area views.
    ///
    /// Returns `true` when the event was handled.
    pub(crate) fn writing_mouse_down(&mut self, button: MouseButton, x: f32, y: f32) -> bool {
        if !self.writing_workspace() {
            return false;
        }

        // 1. Floating Quick Capture overlay consumes all clicks while open.
        if self.writing.capture.open {
            if button != MouseButton::Left {
                return true;
            }
            self.click_capture(x, y);
            return true;
        }

        // 2. Bottom undo toast pill (`WritingNotice`).
        if button == MouseButton::Left && self.writing.notice.is_some() {
            if let Some(undo_rect) = self.writing.notice_hit.undo
                && undo_rect.contains(x, y)
            {
                self.undo_writing_notice();
                return true;
            }
            if self.writing.notice_hit.pill.contains(x, y) {
                return true;
            }
        }

        // 3. Narrow-window bottom floating area bar.
        if button == MouseButton::Left && self.writing.area_bar_hits.bar.w > 0.0 {
            if self.writing.area_bar_hits.plus.contains(x, y) {
                self.open_capture(None);
                return true;
            }
            for (rect, area) in self.writing.area_bar_hits.tabs {
                if rect.contains(x, y) {
                    self.go_writing_area(area);
                    return true;
                }
            }
        }

        // 4. Calendar view.
        if self.calendar_shown() && self.layout.editor.contains(x, y) {
            if button == MouseButton::Left {
                return self.click_calendar(x, y);
            }
            return false;
        }

        // 5. Tasks view.
        if self.tasks_shown() && self.layout.editor.contains(x, y) {
            if button == MouseButton::Left {
                return self.click_tasks(x, y);
            }
            return false;
        }

        // 6. Daily page chrome (WeekStrip, DayHeader, ThoughtsView, DayPicker).
        if active_diary_day(self).is_some()
            && !self.library_shown()
            && (self.layout.day_header.contains(x, y) || self.layout.editor.contains(x, y))
            && button == MouseButton::Left
            && self.click_day_chrome(x, y)
        {
            return true;
        }

        // 7. Standalone note/web link cards inside Markdown preview.
        if button == MouseButton::Left
            && !self.library_shown()
            && !self.calendar_shown()
            && !self.tasks_shown()
            && self.layout.editor.contains(x, y)
        {
            let cards = self.writing.link_card_hits.clone();
            for hit in cards {
                if hit.rect.contains(x, y) {
                    use crate::view::preview::markdown::link_cards::LinkCardKind;
                    match hit.kind {
                        LinkCardKind::Note(target) => {
                            if let Some(root) =
                                self.library_root().map(std::path::Path::to_path_buf)
                            {
                                let direct = root.join(format!("{target}.md"));
                                if direct.exists() {
                                    self.open_path(&direct);
                                } else if let Some(found) = find_note_by_stem(&root, &target) {
                                    self.open_path(&found);
                                } else {
                                    let _ = std::fs::write(&direct, b"");
                                    self.refresh_library();
                                    self.open_path(&direct);
                                }
                            }
                        }
                        LinkCardKind::Web(url) => {
                            if let Err(err) = crate::system::open_url(&url) {
                                self.flash(err.to_string());
                            }
                        }
                    }
                    return true;
                }
            }
        }

        false
    }

    fn click_capture(&mut self, x: f32, y: f32) {
        let hits = self.writing.capture.hits.clone();

        // DayPicker popover inside capture panel.
        if let Some((year, month)) = self.writing.capture.day_picker {
            if hits.day_picker.bounds.contains(x, y) {
                if hits.day_picker.prev_month.contains(x, y) {
                    let prev = crate::view::writing::day_picker::SimpleDate::new(year, month, 1)
                        .prev_month();
                    self.writing.capture.day_picker = Some(prev);
                } else if hits.day_picker.next_month.contains(x, y) {
                    let next = crate::view::writing::day_picker::SimpleDate::new(year, month, 1)
                        .next_month();
                    self.writing.capture.day_picker = Some(next);
                } else {
                    for (r, d) in hits.day_picker.days {
                        if r.contains(x, y) {
                            if let Some(date) = from_simple_date(d) {
                                self.writing.capture.day = Some(date);
                            }
                            self.writing.capture.day_picker = None;
                            self.writing.capture.choosing = None;
                            break;
                        }
                    }
                }
                self.request_redraw();
                return;
            }
            self.writing.capture.day_picker = None;
            self.request_redraw();
            return;
        }

        // Clicking scrim closes the panel.
        if !hits.panel.contains(x, y) {
            self.close_capture();
            return;
        }

        if hits.send_btn.contains(x, y) {
            self.send_capture(false);
            return;
        }
        if hits.delete_btn.w > 0.0 && hits.delete_btn.contains(x, y) {
            if let Some(todo) = self.writing.capture.editing_todo.clone() {
                self.close_capture();
                self.delete_writing_todo(&todo);
            } else if let Some(thought) = self.writing.capture.editing_thought.clone() {
                self.close_capture();
                self.delete_writing_thought(&thought);
            }
            return;
        }
        for (rect, start) in hits.note_starts {
            if rect.contains(x, y) {
                match start {
                    NoteStart::Blank => self.start_note(None),
                    NoteStart::Template(i) => self.start_note(Some(i)),
                    NoteStart::More => self.open_context_menu(
                        crate::app::input::context_menu::MenuTarget::CaptureTemplate,
                        crate::app::input::context_menu::menu_below(rect),
                    ),
                }
                return;
            }
        }
        if hits.folder_btn.w > 0.0 && hits.folder_btn.contains(x, y) {
            self.open_capture_folder_menu();
            return;
        }
        if hits.expand_btn.w > 0.0 && hits.expand_btn.contains(x, y) {
            self.expand_capture_to_note();
            return;
        }
        for (rect, mode) in hits.modes {
            if rect.w > 0.0 && rect.contains(x, y) {
                self.writing.capture.mode = mode;
                self.writing.capture.choosing = None;
                self.writing.capture.new_tag_input = None;
                self.request_redraw();
                return;
            }
        }
        if hits.day_toggle.w > 0.0 && hits.day_toggle.contains(x, y) {
            self.writing.capture.new_tag_input = None;
            self.writing.capture.choosing = match self.writing.capture.choosing {
                Some(CaptureChoice::Day) => None,
                _ => Some(CaptureChoice::Day),
            };
            self.request_redraw();
            return;
        }
        if hits.tag_toggle.w > 0.0 && hits.tag_toggle.contains(x, y) {
            self.writing.capture.new_tag_input = None;
            if self.writing.index.tags.is_empty() && self.writing.capture.tags.is_empty() {
                self.writing.capture.new_tag_input = Some(TextField::default());
            } else {
                self.writing.capture.choosing = match self.writing.capture.choosing {
                    Some(CaptureChoice::Tags) => None,
                    _ => Some(CaptureChoice::Tags),
                };
            }
            self.request_redraw();
            return;
        }
        for (rect, action) in hits.day_chips {
            if rect.contains(x, y) {
                match action {
                    DayChipAction::Set(date) => {
                        self.writing.capture.day = if self.writing.capture.day == Some(date) {
                            None
                        } else {
                            Some(date)
                        };
                        self.writing.capture.choosing = None;
                    }
                    DayChipAction::OpenPicker => self.open_capture_day_picker(),
                    DayChipAction::Clear => {
                        self.writing.capture.day = None;
                        self.writing.capture.choosing = None;
                    }
                    DayChipAction::ReopenDayChoice => {
                        self.writing.capture.choosing = Some(CaptureChoice::Day);
                    }
                }
                self.request_redraw();
                return;
            }
        }
        for (rect, action) in hits.tag_chips {
            if rect.contains(x, y) {
                match action {
                    TagChipAction::Toggle(tag) => {
                        if let Some(pos) = self.writing.capture.tags.iter().position(|t| t == &tag)
                        {
                            self.writing.capture.tags.remove(pos);
                        } else {
                            self.writing.capture.tags.push(tag);
                        }
                    }
                    TagChipAction::AddNew => {
                        self.writing.capture.new_tag_input = Some(TextField::default());
                    }
                    TagChipAction::ReopenTagChoice => {
                        self.writing.capture.choosing = Some(CaptureChoice::Tags);
                    }
                }
                self.request_redraw();
                return;
            }
        }
        self.focus = Focus::Capture;
        self.request_redraw();
    }

    fn click_calendar(&mut self, x: f32, y: f32) -> bool {
        let picker_hits = self.writing.calendar.day_picker_hits.clone();
        if let Some((year, month)) = self.writing.calendar.day_picker {
            if picker_hits.bounds.contains(x, y) {
                if picker_hits.prev_month.contains(x, y) {
                    let prev = crate::view::writing::day_picker::SimpleDate::new(year, month, 1)
                        .prev_month();
                    self.writing.calendar.day_picker = Some(prev);
                } else if picker_hits.next_month.contains(x, y) {
                    let next = crate::view::writing::day_picker::SimpleDate::new(year, month, 1)
                        .next_month();
                    self.writing.calendar.day_picker = Some(next);
                } else {
                    for (r, d) in picker_hits.days {
                        if r.contains(x, y) {
                            self.writing.calendar.day_picker = None;
                            if let Some(date) = from_simple_date(d) {
                                self.open_day(date, DayPart::Diary, true);
                            }
                            return true;
                        }
                    }
                }
                self.request_redraw();
                return true;
            }
            self.writing.calendar.day_picker = None;
            self.request_redraw();
            return true;
        }

        let hits = self.writing.calendar.hits.clone();
        if hits.day_picker_btn.contains(x, y) {
            let t = local_today();
            self.writing.calendar.day_picker = Some((t.year, t.month));
            self.request_redraw();
            return true;
        }
        if hits.search_btn.contains(x, y) {
            self.open_picker();
            return true;
        }
        for (r, day) in hits.add_task_days {
            if r.contains(x, y) {
                self.open_capture_task_for(day);
                return true;
            }
        }
        for (r, todo) in hits.todo_boxes {
            if r.contains(x, y) {
                self.toggle_writing_todo(&todo);
                return true;
            }
        }
        for (r, todo) in hits.todo_rows {
            if r.contains(x, y) {
                self.open_capture_edit_todo(todo);
                return true;
            }
        }
        for (r, day, part) in hits.open_days {
            if r.contains(x, y) {
                self.open_day(day, part, part == DayPart::Diary);
                return true;
            }
        }
        true
    }

    fn click_tasks(&mut self, x: f32, y: f32) -> bool {
        let hits = self.writing.tasks.hits.clone();
        if hits.search_btn.contains(x, y) {
            self.open_picker();
            return true;
        }
        if hits.open_inbox_btn.w > 0.0 && hits.open_inbox_btn.contains(x, y) {
            if let Some(root) = self.library_root().map(|p| p.to_path_buf()) {
                self.writing.area_active = false;
                self.open_path(&root.join(plinth_markdown::todos::TODO_INBOX));
            }
            return true;
        }
        for (r, tag) in hits.tag_chips {
            if r.contains(x, y) {
                self.writing.tasks.tag_filter = if self.writing.tasks.tag_filter == tag {
                    None
                } else {
                    tag
                };
                self.writing.tasks.scroll = 0.0;
                self.request_redraw();
                return true;
            }
        }
        for (r, todo) in hits.todo_boxes {
            if r.contains(x, y) {
                if todo.done {
                    self.writing.tasks.ticked.remove(&todo.id);
                } else {
                    self.writing.tasks.ticked.insert(todo.id.clone());
                }
                self.toggle_writing_todo(&todo);
                return true;
            }
        }
        for (r, todo) in hits.todo_rows {
            if r.contains(x, y) {
                // Desktop inline editing on clicking task text (§4.4.3 & §11 Q5).
                let field = TextField::with_text(&todo.source, false);
                self.writing.tasks.editing = Some((todo, field));
                self.focus = Focus::TaskInline;
                self.request_redraw();
                return true;
            }
        }
        if self.writing.tasks.editing.is_some() {
            self.commit_inline_task_edit();
        }
        true
    }

    fn click_day_chrome(&mut self, x: f32, y: f32) -> bool {
        let Some(day) = active_diary_day(self) else {
            return false;
        };
        let picker_hits = self.writing.day.day_picker_hits.clone();
        if let Some((year, month)) = self.writing.day.day_picker {
            if picker_hits.bounds.contains(x, y) {
                if picker_hits.prev_month.contains(x, y) {
                    let prev = crate::view::writing::day_picker::SimpleDate::new(year, month, 1)
                        .prev_month();
                    self.writing.day.day_picker = Some(prev);
                } else if picker_hits.next_month.contains(x, y) {
                    let next = crate::view::writing::day_picker::SimpleDate::new(year, month, 1)
                        .next_month();
                    self.writing.day.day_picker = Some(next);
                } else {
                    for (r, d) in picker_hits.days {
                        if r.contains(x, y) {
                            self.writing.day.day_picker = None;
                            if let Some(date) = from_simple_date(d) {
                                self.open_day(date, self.writing.day.part.into(), false);
                            }
                            return true;
                        }
                    }
                }
                self.request_redraw();
                return true;
            }
            self.writing.day.day_picker = None;
            self.request_redraw();
            return true;
        }

        let hits = self.writing.day.hits.clone();
        if hits.prev_week.contains(x, y) {
            self.writing.day.week_offset = (self.writing.day.week_offset - 1).max(-260);
            self.request_redraw();
            return true;
        }
        if hits.next_week.contains(x, y) {
            self.writing.day.week_offset = (self.writing.day.week_offset + 1).min(52);
            self.request_redraw();
            return true;
        }
        if hits.day_picker_btn.contains(x, y) {
            self.writing.day.day_picker = Some((day.year, day.month));
            self.request_redraw();
            return true;
        }
        for (r, d) in hits.week_days {
            if r.contains(x, y) {
                self.open_day(d, self.writing.day.part.into(), false);
                return true;
            }
        }
        if hits.part_diary.contains(x, y) {
            self.writing.day.part = DayPartState::Diary;
            self.request_redraw();
            return true;
        }
        if hits.part_thoughts.contains(x, y) {
            self.writing.day.part = DayPartState::Thoughts;
            self.refresh_writing_index();
            self.request_redraw();
            return true;
        }
        if hits.add_task_btn.contains(x, y) {
            self.open_capture_task_for(day);
            return true;
        }
        if hits.add_thought_btn.w > 0.0 && hits.add_thought_btn.contains(x, y) {
            self.open_capture_thought_for(day);
            return true;
        }
        for (r, todo) in hits.todo_boxes {
            if r.contains(x, y) {
                if todo.done {
                    self.writing.day.ticked.remove(&todo.id);
                } else {
                    self.writing.day.ticked.insert(todo.id.clone());
                }
                self.toggle_writing_todo(&todo);
                return true;
            }
        }
        for (r, todo) in hits.todo_rows {
            if r.contains(x, y) {
                self.open_capture_edit_todo(todo);
                return true;
            }
        }
        if self.layout.day_header.contains(x, y) {
            return true;
        }
        for (r, url) in hits.links {
            if r.contains(x, y) {
                if let Err(error) = crate::system::open_url(&url) {
                    self.flash(error.to_string());
                }
                return true;
            }
        }
        for (r, thought) in hits.thoughts {
            if r.contains(x, y) {
                self.open_capture_edit_thought(thought);
                return true;
            }
        }
        self.writing.day.part == DayPartState::Thoughts
    }

    /// Keyboard handler while [`Focus::Capture`] is active.
    pub(in crate::app) fn on_key_capture(&mut self, event: &KeyPress, base: &str, cmd: bool) {
        if cmd && !self.writing.capture.is_changing() {
            match base {
                "1" => {
                    self.writing.capture.mode = CaptureMode::Thoughts;
                    self.request_redraw();
                    return;
                }
                "2" => {
                    self.writing.capture.mode = CaptureMode::Task;
                    self.request_redraw();
                    return;
                }
                "3" => {
                    self.writing.capture.mode = CaptureMode::Note;
                    self.request_redraw();
                    return;
                }
                _ => {}
            }
        }

        // New-tag inline input mode inside CapturePanel.
        if self.writing.capture.new_tag_input.is_some() {
            match &event.logical_key {
                Key::Named(NamedKey::Escape) => {
                    self.writing.capture.new_tag_input = None;
                    self.request_redraw();
                    return;
                }
                Key::Named(NamedKey::Enter) => {
                    if let Some(field) = self.writing.capture.new_tag_input.take()
                        && let Some(tag) = Todo::normalize_tag(field.text())
                        && !self.writing.capture.tags.contains(&tag)
                    {
                        self.writing.capture.tags.push(tag);
                    }
                    self.request_redraw();
                    return;
                }
                _ => {
                    self.on_key_field(event, base, cmd);
                    self.request_redraw();
                    return;
                }
            }
        }

        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                self.close_capture();
            }
            Key::Named(NamedKey::Enter) => {
                if self.pointer.modifiers.shift_key()
                    && self.writing.capture.mode != CaptureMode::Task
                {
                    self.edit_field(|field| {
                        field.insert("\n");
                        true
                    });
                } else {
                    // In Task mode (creating new tasks), Enter sends and stays open for chaining!
                    let goes_on = self.writing.capture.mode == CaptureMode::Task
                        && !self.writing.capture.is_changing();
                    self.send_capture(goes_on);
                }
            }
            _ => {
                self.on_key_field(event, base, cmd);
                self.persist_capture_draft();
            }
        }
    }

    /// Keyboard handler while [`Focus::TaskInline`] is active.
    pub(in crate::app) fn on_key_task_inline(&mut self, event: &KeyPress, base: &str, cmd: bool) {
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                self.writing.tasks.editing = None;
                self.focus = Focus::Editor;
                self.request_redraw();
            }
            Key::Named(NamedKey::Enter) => {
                self.commit_inline_task_edit();
            }
            _ => {
                self.on_key_field(event, base, cmd);
            }
        }
    }

    pub(crate) fn commit_inline_task_edit(&mut self) {
        let Some((todo, field)) = self.writing.tasks.editing.take() else {
            return;
        };
        let edited = field.text().trim().to_owned();
        self.focus = Focus::Editor;
        if !edited.is_empty() && edited != todo.source {
            // Re-parse tags & dates from the edited text itself.
            self.update_writing_todo(&todo, &edited, &[], None);
        } else {
            self.request_redraw();
        }
    }

    /// Handle vertical scroll wheel inside Calendar, Tasks, or Day Thoughts views.
    pub(crate) fn writing_scroll(&mut self, x: f32, y: f32, dy: f32) -> bool {
        let day = &mut self.writing.day;
        if self.layout.day_header.contains(x, y) && day.hits.todo_clip.contains(x, y) {
            day.todo_scroll = (day.todo_scroll - dy).clamp(0.0, day.hits.todo_max_scroll);
            self.request_redraw();
            return true;
        }
        if !self.layout.editor.contains(x, y) {
            return false;
        }
        if self.calendar_shown() {
            self.writing.calendar.scroll =
                (self.writing.calendar.scroll - dy).clamp(0.0, self.writing.calendar.max_scroll);
            self.request_redraw();
            return true;
        }
        if self.tasks_shown() {
            self.writing.tasks.scroll =
                (self.writing.tasks.scroll - dy).clamp(0.0, self.writing.tasks.max_scroll);
            self.request_redraw();
            return true;
        }
        if active_diary_day(self).is_some()
            && self.writing.day.part == DayPartState::Thoughts
            && !self.library_shown()
        {
            self.writing.day.thoughts_scroll = (self.writing.day.thoughts_scroll - dy)
                .clamp(0.0, self.writing.day.thoughts_max_scroll);
            self.request_redraw();
            return true;
        }
        false
    }

    /// Whether the current writing sidebar highlights `area`.
    pub(crate) fn writing_area_highlighted(&self, area: WritingArea) -> bool {
        if self.writing.area_active {
            self.writing.area == area
        } else if self.library_shown() {
            area == WritingArea::Home
        } else {
            false
        }
    }
}

fn find_note_by_stem(root: &std::path::Path, target: &str) -> Option<std::path::PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = plinth_backend::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.name.to_str().unwrap_or_default();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if entry.kind == plinth_backend::fs::Kind::Dir {
                stack.push(path);
            } else if path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|stem| stem == target)
            {
                return Some(path);
            }
        }
    }
    None
}
