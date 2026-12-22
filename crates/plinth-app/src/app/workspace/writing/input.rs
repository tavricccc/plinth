//! Mouse, keyboard, and scroll event handling for the writing areas (`Calendar`, `Tasks`,
//! `DayView`, `AreaBar`, `CapturePanel`, and `WritingNotice`).

use plinth_markdown::daily::{DateKey, DayPart};
use plinth_markdown::todos::Todo;
use plinth_render::Rect;
use winit::event::MouseButton;
use winit::keyboard::{Key, NamedKey};

use super::capture::{CaptureChoice, CaptureMode, DayChipAction, NoteStart, TagChipAction};
use super::{DayPartState, WritingArea, active_diary_day, from_simple_date, local_today};
use crate::app::input::keyboard::KeyPress;
use crate::app::{App, Focus};
use crate::field::TextField;
use crate::view::writing::day_picker::{DayPickerHits, SimpleDate};

/// What the pointer is on, on a page of the writing area or one of the parts that float over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum WritingSpot {
    /// Something that can be pressed.
    Button(Rect),
    /// Text that can be written in.
    Field,
    /// Neither, and nothing underneath gets the pointer.
    Blank,
}

/// What a press did to a day picker.
enum PickerPress {
    /// The picker was not open.
    Closed,
    /// It turned a page, or closed because the press was beside it.
    Handled,
    Day(DateKey),
}

fn press_day_picker(
    showing: &mut Option<(i32, u32)>,
    hits: &DayPickerHits,
    x: f32,
    y: f32,
) -> PickerPress {
    let Some((year, month)) = *showing else {
        return PickerPress::Closed;
    };
    let first = SimpleDate::new(year, month, 1);
    if !hits.bounds.contains(x, y) {
        *showing = None;
    } else if hits.prev_month.contains(x, y) {
        *showing = Some(first.prev_month());
    } else if hits.next_month.contains(x, y) {
        *showing = Some(first.next_month());
    } else if let Some((_, day)) = hits.days.iter().find(|(rect, _)| rect.contains(x, y)) {
        *showing = None;
        if let Some(date) = from_simple_date(*day) {
            return PickerPress::Day(date);
        }
    }
    PickerPress::Handled
}

impl App {
    /// Whether something above the pages of the writing area and their floating buttons is at this
    /// point, so that presses, scrolling and the hover belong to it.
    pub(crate) fn writing_covered(&self, x: f32, y: f32) -> bool {
        self.overlay_covers(x, y)
            || self.overlays.picker.open
            || self.over_corner_card(x, y)
            || self.resize_edge_at(x, y).is_some()
            || self.layout.search.contains(x, y)
            || self.layout.doc_outline_toggle.contains(x, y)
            || (self.panels.sidebar.visible && self.layout.splitter.contains(x, y))
            || (self.panels.sidebar.peek
                && !self.sidebar_open()
                && self.layout.sidebar.contains(x, y))
    }

    /// Where the pages of the writing area see the pointer: far away while something is above them.
    pub(crate) fn page_mouse(&self) -> (f32, f32) {
        let (x, y) = self.mouse();
        if self.writing.capture.open || self.dragging() || self.writing_covered(x, y) {
            (f32::MIN, f32::MIN)
        } else {
            (x, y)
        }
    }

    /// What of the writing area is at this point; `None` when it belongs to anything else, the text
    /// of a note included.
    pub(crate) fn writing_spot(&self, x: f32, y: f32) -> Option<WritingSpot> {
        let writing = &self.writing;
        let among = |mut rects: Box<dyn Iterator<Item = Rect> + '_>| {
            rects
                .find(|rect| rect.contains(x, y))
                .map_or(WritingSpot::Blank, WritingSpot::Button)
        };
        if writing.capture.open {
            if self.overlay_covers(x, y) {
                return None;
            }
            let hits = &writing.capture.hits;
            if writing.capture.day_picker.is_some() && hits.day_picker.bounds.contains(x, y) {
                return Some(among(Box::new(hits.day_picker.buttons())));
            }
            return Some(match among(Box::new(hits.buttons())) {
                WritingSpot::Blank
                    if hits.field.contains(x, y) || hits.tag_field.contains(x, y) =>
                {
                    WritingSpot::Field
                }
                spot => spot,
            });
        }
        if !self.writing_workspace() || self.writing_covered(x, y) {
            return None;
        }
        if writing.notice.is_some() && writing.notice_hit.pill.contains(x, y) {
            return Some(among(Box::new(writing.notice_hit.undo.into_iter())));
        }
        if let spot @ WritingSpot::Button(_) = among(Box::new(writing.area_bar_hits.buttons())) {
            return Some(spot);
        }
        let in_editor = self.layout.editor.contains(x, y);
        let (picker, picker_hits) = if self.calendar_shown() {
            (
                writing.calendar.day_picker,
                &writing.calendar.day_picker_hits,
            )
        } else {
            (writing.day.day_picker, &writing.day.day_picker_hits)
        };
        if picker.is_some() && picker_hits.bounds.contains(x, y) {
            return Some(among(Box::new(picker_hits.buttons())));
        }
        if self.calendar_shown() {
            return in_editor.then(|| among(Box::new(writing.calendar.hits.buttons())));
        }
        if self.tasks_shown() {
            let hits = &writing.tasks.hits;
            return in_editor.then(|| {
                if hits.editor.contains(x, y) {
                    WritingSpot::Field
                } else {
                    among(Box::new(hits.buttons()))
                }
            });
        }
        let header = self.layout.day_header;
        if header.h > 0.0
            && (header.contains(x, y) || (in_editor && writing.day.part == DayPartState::Thoughts))
        {
            return Some(among(Box::new(writing.day.hits.buttons())));
        }
        None
    }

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
        if self.writing_covered(x, y) {
            return false;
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
                        LinkCardKind::Embed(target) => {
                            let url = format!("{}{target}", plinth_typeset::NOTE_EMBED_OPEN);
                            self.open_markdown_link_target(&url);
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

        // DayPicker popover over the panel.
        match press_day_picker(&mut self.writing.capture.day_picker, &hits.day_picker, x, y) {
            PickerPress::Closed => {}
            PickerPress::Handled => return self.request_redraw(),
            PickerPress::Day(date) => {
                self.writing.capture.day = Some(date);
                self.writing.capture.choosing = None;
                return self.request_redraw();
            }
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
                    NoteStart::Template(i) => self.start_note(i),
                    NoteStart::Typst => self.start_typst_document(),
                    NoteStart::More => self.open_context_menu(
                        crate::app::input::context_menu::MenuTarget::CaptureTemplate,
                        crate::app::input::context_menu::menu_below(rect),
                    ),
                }
                return;
            }
        }
        if hits.expand_btn.w > 0.0 && hits.expand_btn.contains(x, y) {
            self.expand_capture_to_note();
            return;
        }
        for (rect, mode) in hits.modes {
            if rect.w > 0.0 && rect.contains(x, y) {
                self.set_capture_mode(mode);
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
        if self.writing.capture.new_tag_input.is_some() {
            if !hits.tag_field.contains(x, y) {
                // Back to the text, and the click lands in it.
                self.writing.capture.new_tag_input = None;
            }
            self.click_field(x, y);
        } else if hits.field.contains(x, y) {
            self.click_field(x, y);
        }
        self.request_redraw();
    }

    fn click_calendar(&mut self, x: f32, y: f32) -> bool {
        let calendar = &mut self.writing.calendar;
        match press_day_picker(&mut calendar.day_picker, &calendar.day_picker_hits, x, y) {
            PickerPress::Closed => {}
            PickerPress::Handled => {
                self.request_redraw();
                return true;
            }
            PickerPress::Day(date) => {
                self.open_day(date, DayPart::Diary, true);
                return true;
            }
        }

        let hits = self.writing.calendar.hits.clone();
        if hits.day_picker_btn.contains(x, y) {
            let t = local_today();
            self.writing.calendar.day_picker = Some((t.year, t.month));
            self.request_redraw();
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
        if self.writing.tasks.editing.is_some() {
            if hits.editor.contains(x, y) {
                self.focus = Focus::TaskInline;
                self.click_field(x, y);
                self.request_redraw();
                return true;
            }
            self.commit_inline_task_edit();
        }
        if hits.open_inbox_btn.w > 0.0 && hits.open_inbox_btn.contains(x, y) {
            if let Some(root) = self.library_root().map(|p| p.to_path_buf()) {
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
        true
    }

    fn click_day_chrome(&mut self, x: f32, y: f32) -> bool {
        let Some(day) = active_diary_day(self) else {
            return false;
        };
        let state = &mut self.writing.day;
        match press_day_picker(&mut state.day_picker, &state.day_picker_hits, x, y) {
            PickerPress::Closed => {}
            PickerPress::Handled => {
                self.request_redraw();
                return true;
            }
            PickerPress::Day(date) => {
                self.open_day(date, self.writing.day.part.into(), false);
                return true;
            }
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
            let mode = match base {
                "1" => Some(CaptureMode::Thoughts),
                "2" => Some(CaptureMode::Task),
                "3" => Some(CaptureMode::Note),
                _ => None,
            };
            if let Some(mode) = mode {
                self.set_capture_mode(mode);
                return;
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
                if !self.close_capture_options() {
                    self.close_capture();
                }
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

    /// Keyboard handler while Calendar or Tasks is on screen and nothing in it is being written.
    pub(in crate::app) fn on_key_area_page(&mut self, event: &KeyPress) {
        let tasks = self.tasks_shown();
        let (scroll, max) = if tasks {
            let tasks = &self.writing.tasks;
            (tasks.scroll, tasks.max_scroll)
        } else {
            let calendar = &self.writing.calendar;
            (calendar.scroll, calendar.max_scroll)
        };
        let page = (self.layout.editor.h - 48.0).max(48.0);
        let to = match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                if self.writing.calendar.day_picker.take().is_some() {
                    self.request_redraw();
                }
                return;
            }
            Key::Named(NamedKey::ArrowUp) => scroll - 48.0,
            Key::Named(NamedKey::ArrowDown) => scroll + 48.0,
            Key::Named(NamedKey::PageUp) => scroll - page,
            Key::Named(NamedKey::PageDown | NamedKey::Space) => scroll + page,
            Key::Named(NamedKey::Home) => 0.0,
            Key::Named(NamedKey::End) => max,
            _ => return,
        }
        .clamp(0.0, max);
        if tasks {
            self.writing.tasks.scroll = to;
        } else {
            self.writing.calendar.scroll = to;
        }
        self.request_redraw();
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
        if self.writing.capture.open && !self.overlay_covers(x, y) {
            let capture = &mut self.writing.capture;
            if capture.hits.field.contains(x, y) {
                capture.input.view.scroll = (capture.input.view.scroll - dy).max(0.0);
                self.request_redraw();
            }
            return true;
        }
        if !self.writing_workspace() || self.writing_covered(x, y) {
            return false;
        }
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
