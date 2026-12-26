//! Mouse, keyboard, and scroll event handling for the writing areas (`Calendar`, `Tasks`,
//! the day page, the tabs, `CapturePanel`, and `WritingNotice`).

use dayleaf_markdown::daily::DateKey;
use dayleaf_markdown::task_words::{TaskWords, read_task, write_task};
use dayleaf_markdown::todos::Todo;
use dayleaf_render::Rect;
use winit::event::MouseButton;
use winit::keyboard::{Key, NamedKey};

use super::capture::{CaptureChoice, CaptureMode, DayChipAction, NoteStart, TagChipAction};
use super::{TodoHits, WritingArea, active_diary_day, from_simple_date, local_today, rects};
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
        if let spot @ WritingSpot::Button(_) = among(Box::new(rects(&writing.tabs))) {
            return Some(spot);
        }
        if self.entry_shown() && writing.entry.hits.bar.contains(x, y) {
            return Some(if writing.entry.hits.kind.contains(x, y) {
                WritingSpot::Button(writing.entry.hits.kind)
            } else {
                WritingSpot::Field
            });
        }
        if writing.editing.is_some() && self.shown_todo_hits().editor.contains(x, y) {
            return Some(WritingSpot::Field);
        }
        if self.area_page_shown() {
            return self.layout.editor.contains(x, y).then(|| {
                if self.calendar_shown() {
                    among(Box::new(writing.calendar.hits.buttons()))
                } else {
                    among(Box::new(writing.tasks.hits.buttons()))
                }
            });
        }
        (self.layout.day_header.contains(x, y) || self.layout.day_panel.contains(x, y))
            .then(|| among(Box::new(writing.day.hits.buttons())))
    }

    /// The todos on screen, whichever page they are on.
    pub(in crate::app) fn shown_todo_hits(&self) -> &TodoHits {
        if self.tasks_shown() {
            &self.writing.tasks.hits.todos
        } else if self.calendar_shown() {
            &self.writing.calendar.hits.todos
        } else {
            &self.writing.day.hits.todos
        }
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

        // 3. The tabs of a narrow window, and the line to write in.
        if button == MouseButton::Left {
            let tab = self.writing.tabs.iter().find(|(r, _)| r.contains(x, y));
            if let Some(&(_, area)) = tab {
                self.go_writing_area(area);
                return true;
            }
            if self.entry_shown() && self.press_entry(x, y) {
                return true;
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

        // 6. The week above an open day, and the panel beside it.
        if button == MouseButton::Left
            && (self.layout.day_header.contains(x, y) || self.layout.day_panel.contains(x, y))
        {
            self.click_day(x, y);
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
                            let url = format!("{}{target}", dayleaf_typeset::NOTE_EMBED_OPEN);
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
        let hits = self.writing.calendar.hits.clone();
        if self.press_todos(&hits.todos, x, y) {
            return true;
        }
        if hits.prev.contains(x, y) {
            self.turn_month(-1);
        } else if hits.next.contains(x, y) {
            self.turn_month(1);
        } else if hits.back_to_today.contains(x, y) {
            self.turn_month(-self.writing.calendar.month);
        } else if hits.chosen.contains(x, y)
            && let Some(day) = self.writing.calendar.chosen
        {
            self.open_day(day, false);
        } else if let Some(&(_, day)) = hits.days.iter().find(|(r, _)| r.contains(x, y)) {
            // In a narrow window the first press shows the day below the month.
            if hits.chosen.h > 0.0 && self.writing.calendar.chosen != Some(day) {
                self.writing.calendar.chosen = Some(day);
                self.request_redraw();
            } else {
                self.open_day(day, false);
            }
        }
        true
    }

    fn turn_month(&mut self, by: i32) {
        let calendar = &mut self.writing.calendar;
        calendar.month = (calendar.month + by).clamp(-1200, 1200);
        calendar.chosen = None;
        self.request_redraw();
    }

    /// Press on a list of todos: tick one, or write in it. False when nothing of them was hit.
    fn press_todos(&mut self, hits: &TodoHits, x: f32, y: f32) -> bool {
        if self.writing.editing.is_some() {
            if hits.editor.contains(x, y) {
                self.focus = Focus::TaskInline;
                self.click_field(x, y);
                self.request_redraw();
                return true;
            }
            self.commit_inline_task_edit();
        }
        if let Some((_, todo)) = hits.boxes.iter().find(|(r, _)| r.contains(x, y)) {
            self.tick_todo(todo);
            return true;
        }
        if let Some((_, todo)) = hits.rows.iter().find(|(r, _)| r.contains(x, y)) {
            let field = TextField::with_text(&todo_words(todo), false);
            self.writing.editing = Some((todo.clone(), field));
            self.focus = Focus::TaskInline;
            self.request_redraw();
            return true;
        }
        false
    }

    /// Finish a todo or take that back. The row stays where it is until the page is left.
    fn tick_todo(&mut self, todo: &Todo) {
        let ticked = if self.tasks_shown() {
            &mut self.writing.tasks.ticked
        } else {
            &mut self.writing.day.ticked
        };
        if todo.done {
            ticked.remove(&todo.id);
        } else {
            ticked.insert(todo.id.clone());
            self.writing.tick = (self.clock(std::time::Duration::from_millis(220)))
                .map(|clock| (todo.id.clone(), clock));
        }
        self.toggle_writing_todo(todo);
    }

    /// How much of the mark of the todo `id` is drawn.
    pub(crate) fn tick_share(&self, id: &str) -> f32 {
        (self.writing.tick.as_ref())
            .filter(|(ticked, _)| ticked == id)
            .map_or(1.0, |(_, clock)| clock.progress())
    }

    fn click_tasks(&mut self, x: f32, y: f32) -> bool {
        let hits = self.writing.tasks.hits.clone();
        if self.press_todos(&hits.todos, x, y) {
            return true;
        }
        if hits.open_inbox_btn.contains(x, y) {
            if let Some(root) = self.library_root().map(|p| p.to_path_buf()) {
                self.open_path(&root.join(dayleaf_markdown::todos::TODO_INBOX));
            }
        } else if let Some((_, tag)) = hits.tag_chips.iter().find(|(r, _)| r.contains(x, y)) {
            let tasks = &mut self.writing.tasks;
            tasks.tag_filter = if tasks.tag_filter == *tag {
                None
            } else {
                tag.clone()
            };
            tasks.scroll = 0.0;
        } else if hits.done_header.contains(x, y) {
            self.writing.tasks.shows_done ^= true;
        }
        self.request_redraw();
        true
    }

    /// Press on the week above an open day or on the panel beside it.
    fn click_day(&mut self, x: f32, y: f32) {
        let hits = self.writing.day.hits.clone();
        if self.press_todos(&hits.todos, x, y) {
            return;
        }
        let day = &mut self.writing.day;
        if hits.prev_week.contains(x, y) {
            day.week_offset = (day.week_offset - 1).max(-5200);
        } else if hits.next_week.contains(x, y) {
            day.week_offset = (day.week_offset + 1).min(5200);
        } else if hits.back_to_today.contains(x, y) {
            self.open_day(local_today(), false);
        } else if let Some(&(_, day)) = hits.week_days.iter().find(|(r, _)| r.contains(x, y)) {
            self.open_day(day, false);
        } else if let Some((_, url)) = hits.links.iter().find(|(r, _)| r.contains(x, y)) {
            if let Err(error) = crate::system::open_url(url) {
                self.flash(error.to_string());
            }
        } else if let Some((_, thought)) = hits.thoughts.iter().find(|(r, _)| r.contains(x, y)) {
            self.open_capture_edit_thought(thought.clone());
        }
        self.request_redraw();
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
                self.writing.editing = None;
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
        if self.calendar_shown() {
            match &event.logical_key {
                Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => self.turn_month(-1),
                Key::Named(NamedKey::ArrowRight | NamedKey::PageDown) => self.turn_month(1),
                Key::Named(NamedKey::Home) => self.turn_month(-self.writing.calendar.month),
                _ => {}
            }
            return;
        }
        let (scroll, max) = (self.writing.tasks.scroll, self.writing.tasks.max_scroll);
        let page = (self.layout.editor.h - 48.0).max(48.0);
        let to = match &event.logical_key {
            Key::Named(NamedKey::ArrowUp) => scroll - 48.0,
            Key::Named(NamedKey::ArrowDown) => scroll + 48.0,
            Key::Named(NamedKey::PageUp) => scroll - page,
            Key::Named(NamedKey::PageDown | NamedKey::Space) => scroll + page,
            Key::Named(NamedKey::Home) => 0.0,
            Key::Named(NamedKey::End) => max,
            _ => return,
        };
        self.writing.tasks.scroll = to.clamp(0.0, max);
        self.request_redraw();
    }

    /// Keep what was written in a todo; one left without words is deleted.
    pub(crate) fn commit_inline_task_edit(&mut self) {
        let Some((todo, field)) = self.writing.editing.take() else {
            return;
        };
        let edited = field.text().trim().to_owned();
        if self.focus == Focus::TaskInline {
            self.focus = Focus::Editor;
        }
        if edited.is_empty() {
            self.delete_writing_todo(&todo);
        } else if edited != todo_words(&todo) {
            // A date in the form of the file is kept by it; one in words is read here.
            let written = edited.contains('@') || edited.contains('📅');
            let TaskWords { body, day, tags } = if written {
                TaskWords {
                    body: edited,
                    ..TaskWords::default()
                }
            } else {
                read_task(&edited, local_today())
            };
            self.update_writing_todo(&todo, &body, &tags, day);
        } else {
            self.request_redraw();
        }
    }

    /// Handle the scroll wheel over Tasks and the panel of a day.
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
        if self.layout.day_panel.contains(x, y) {
            let day = &mut self.writing.day;
            day.panel_scroll = (day.panel_scroll - dy).clamp(0.0, day.panel_max_scroll);
            self.request_redraw();
            return true;
        }
        if self.layout.day_header.contains(x, y) {
            return true;
        }
        if !self.area_page_shown() || !self.layout.editor.contains(x, y) {
            return false;
        }
        if self.tasks_shown() {
            let tasks = &mut self.writing.tasks;
            tasks.scroll = (tasks.scroll - dy).clamp(0.0, tasks.max_scroll);
            self.request_redraw();
        }
        true
    }

    /// The place that what is on screen belongs to.
    pub(crate) fn writing_place(&self) -> WritingArea {
        if self.writing.area_active {
            self.writing.area
        } else if active_diary_day(self).is_some() {
            WritingArea::Today
        } else {
            WritingArea::Notes
        }
    }
}

/// A todo as it is shown for editing: the way it would be typed.
fn todo_words(todo: &Todo) -> String {
    let words = TaskWords {
        body: todo.body.clone(),
        day: todo.day,
        tags: todo.tags.clone(),
    };
    write_task(&words, local_today()).unwrap_or_else(|| todo.source.clone())
}

fn find_note_by_stem(root: &std::path::Path, target: &str) -> Option<std::path::PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = dayleaf_backend::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.name.to_str().unwrap_or_default();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if entry.kind == dayleaf_backend::fs::Kind::Dir {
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
