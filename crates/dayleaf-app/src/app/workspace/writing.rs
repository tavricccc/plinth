//! Writing-mode areas (Today / Calendar / Tasks / Notes), quick capture, daily page state,
//! and workspace-wide todo/thought indexing.

#![allow(
    clippy::disallowed_methods,
    reason = "writing workspace reads and updates local Markdown notes directly"
)]

pub(crate) mod capture;
pub(crate) mod entry;
pub(crate) mod index;
pub(crate) mod input;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use dayleaf_i18n::t;
use dayleaf_markdown::daily::{
    DateKey, DayPart, TextFormat, Thought, append_blocks, day_path, day_place, remove_thought,
    replace_thought,
};
use dayleaf_markdown::todos::{
    TODO_INBOX, Todo, append_tasks, delete_todo, toggle_todo, update_todo,
};
use dayleaf_render::Rect;

pub(crate) use capture::CaptureState;
pub(crate) use entry::EntryState;
pub(crate) use index::WritingIndex;

use crate::app::{App, Focus};
use crate::field::TextField;
use crate::icons::UiIcon;
use crate::view::writing::day_picker::SimpleDate;
use crate::view::writing::notice::{NoticeHit, WritingNotice};

/// The four places of the writing window, in the side column or in the tabs of a narrow window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum WritingArea {
    /// A day: its diary on the paper, its tasks and thoughts beside it.
    #[default]
    Today,
    /// A month of days.
    Calendar,
    /// Every task.
    Tasks,
    /// Folders and notes.
    Notes,
}

impl WritingArea {
    pub(crate) const ALL: [Self; 4] = [Self::Today, Self::Calendar, Self::Tasks, Self::Notes];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Today => t!("writing-area-today"),
            Self::Calendar => t!("writing-area-calendar"),
            Self::Tasks => t!("writing-area-tasks"),
            Self::Notes => t!("writing-area-notes"),
        }
    }

    pub(crate) const fn icon(self) -> UiIcon {
        match self {
            Self::Today => UiIcon::Leaf,
            Self::Calendar => UiIcon::Calendar,
            Self::Tasks => UiIcon::SquareCheck,
            Self::Notes => UiIcon::FileText,
        }
    }
}

/// The 20 selectable folder icons (matching `FolderIcon.swift`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) enum FolderIcon {
    #[default]
    Folder,
    Diary,
    Thoughts,
    Book,
    School,
    Work,
    Idea,
    Heart,
    Star,
    Home,
    Travel,
    Camera,
    Music,
    Art,
    Game,
    Food,
    Shopping,
    Sport,
    Nature,
    Money,
}

impl FolderIcon {
    pub(crate) const ALL: [Self; 20] = [
        Self::Folder,
        Self::Diary,
        Self::Thoughts,
        Self::Book,
        Self::School,
        Self::Work,
        Self::Idea,
        Self::Heart,
        Self::Star,
        Self::Home,
        Self::Travel,
        Self::Camera,
        Self::Music,
        Self::Art,
        Self::Game,
        Self::Food,
        Self::Shopping,
        Self::Sport,
        Self::Nature,
        Self::Money,
    ];

    /// Stored string identifier matching iOS `FolderIcon.rawValue`.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Diary => "book.closed",
            Self::Thoughts => "scribble.variable",
            Self::Book => "book",
            Self::School => "graduationcap",
            Self::Work => "briefcase",
            Self::Idea => "lightbulb",
            Self::Heart => "heart",
            Self::Star => "star",
            Self::Home => "house",
            Self::Travel => "airplane",
            Self::Camera => "camera",
            Self::Music => "music.note",
            Self::Art => "paintpalette",
            Self::Game => "gamecontroller",
            Self::Food => "fork.knife",
            Self::Shopping => "cart",
            Self::Sport => "dumbbell",
            Self::Nature => "leaf",
            Self::Money => "creditcard",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|icon| icon.id() == id)
    }

    /// Default icon for a folder relative path (`日記` -> Diary, `日記/隨手記` -> Thoughts).
    pub(crate) fn default_for_path(rel_folder: &str) -> Self {
        match rel_folder {
            "日記" => Self::Diary,
            "日記/隨手記" => Self::Thoughts,
            _ => Self::Folder,
        }
    }

    /// Traditional Chinese display name for folder icon picker menus.
    pub(crate) const fn name_zh_tw(self) -> &'static str {
        match self {
            Self::Folder => "資料夾",
            Self::Diary => "日記",
            Self::Thoughts => "隨手記",
            Self::Book => "書本",
            Self::School => "學習",
            Self::Work => "工作",
            Self::Idea => "靈感",
            Self::Heart => "喜愛",
            Self::Star => "星號",
            Self::Home => "居家",
            Self::Travel => "旅行",
            Self::Camera => "攝影",
            Self::Music => "音樂",
            Self::Art => "繪畫",
            Self::Game => "遊戲",
            Self::Food => "飲食",
            Self::Shopping => "購物",
            Self::Sport => "運動",
            Self::Nature => "自然",
            Self::Money => "財務",
        }
    }

    /// Map to the closest bundled [`crate::icons::UiIcon`].
    pub(crate) const fn ui_icon(self) -> crate::icons::UiIcon {
        use crate::icons::UiIcon;
        match self {
            Self::Folder => UiIcon::Folder,
            Self::Diary => UiIcon::BookClosed,
            Self::Book => UiIcon::BookOpen,
            Self::Thoughts => UiIcon::Scribble,
            Self::School => UiIcon::School,
            Self::Work => UiIcon::Briefcase,
            Self::Idea => UiIcon::Bulb,
            Self::Heart => UiIcon::Heart,
            Self::Star => UiIcon::Star,
            Self::Home => UiIcon::Home,
            Self::Travel => UiIcon::Airplane,
            Self::Camera => UiIcon::Camera,
            Self::Music => UiIcon::Music,
            Self::Art => UiIcon::Palette,
            Self::Game => UiIcon::Game,
            Self::Food => UiIcon::ForkKnife,
            Self::Shopping => UiIcon::ShoppingCart,
            Self::Money => UiIcon::BankCard,
            Self::Sport => UiIcon::Fitness,
            Self::Nature => UiIcon::Leaf,
        }
    }
}

/// Snapshot of one or more workspace files before a writing mutation, enabling 1-click Undo.
#[derive(Debug, Clone)]
pub(crate) struct FileSnapshot {
    pub path: PathBuf,
    pub previous: Option<Vec<u8>>,
}

/// Undo payload attached to the bottom [`WritingNotice`].
#[derive(Debug, Clone)]
pub(crate) struct WritingUndo {
    pub files: Vec<FileSnapshot>,
}

/// What can be pressed on a list of todos.
#[derive(Debug, Clone, Default)]
pub(crate) struct TodoHits {
    pub boxes: Vec<(Rect, Todo)>,
    pub rows: Vec<(Rect, Todo)>,
    /// The text of the todo being edited in place.
    pub editor: Rect,
}

impl TodoHits {
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        rects(&self.boxes).chain(rects(&self.rows))
    }

    /// Keep only what of the rows shows inside `clip`.
    pub(crate) fn clip(&mut self, clip: Rect) {
        for (rect, _) in self.boxes.iter_mut().chain(&mut self.rows) {
            *rect = rect.intersect(clip);
        }
        self.editor = self.editor.intersect(clip);
    }
}

/// The month on screen and what can be pressed on it.
#[derive(Debug, Clone, Default)]
pub(crate) struct CalendarState {
    /// Months from the current one.
    pub month: i32,
    /// The day whose diary and tasks are below the month in a narrow window.
    pub chosen: Option<DateKey>,
    pub hits: CalendarHits,
}

impl CalendarState {
    /// First day of the month on screen.
    pub(crate) fn first_day(&self, today: DateKey) -> DateKey {
        let months = today.year * 12 + today.month as i32 - 1 + self.month;
        DateKey::new(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1)
            .unwrap_or_else(|| today.start_of_month())
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CalendarHits {
    pub prev: Rect,
    pub next: Rect,
    pub back_to_today: Rect,
    pub days: Vec<(Rect, DateKey)>,
    /// The chosen day below the month in a narrow window.
    pub chosen: Rect,
    pub todos: TodoHits,
}

impl CalendarHits {
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        [self.prev, self.next, self.back_to_today, self.chosen]
            .into_iter()
            .chain(self.todos.buttons())
            .chain(rects(&self.days))
    }
}

/// The rectangles of a list of hits.
pub(crate) fn rects<T>(hits: &[(Rect, T)]) -> impl Iterator<Item = Rect> {
    hits.iter().map(|(rect, _)| *rect)
}

/// Tasks view state: the filter, and whether the finished ones are shown.
#[derive(Debug, Default)]
pub(crate) struct TasksState {
    pub scroll: f32,
    pub max_scroll: f32,
    pub tag_filter: Option<String>,
    pub shows_done: bool,
    /// Finished on this visit: they stay where they were.
    pub ticked: HashSet<String>,
    pub hits: TasksHits,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TasksHits {
    pub open_inbox_btn: Rect,
    pub tag_chips: Vec<(Rect, Option<String>)>,
    pub todos: TodoHits,
    /// Shows or hides the finished todos.
    pub done_header: Rect,
}

impl TasksHits {
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        [self.open_inbox_btn, self.done_header]
            .into_iter()
            .chain(rects(&self.tag_chips))
            .chain(self.todos.buttons())
    }
}

/// The day on screen: its week, and the panel with its tasks and thoughts.
#[derive(Debug, Clone, Default)]
pub(crate) struct DayViewState {
    /// Weeks from the one of the open day.
    pub week_offset: i64,
    pub panel_scroll: f32,
    pub panel_max_scroll: f32,
    /// Finished on this visit: a late one stays on today.
    pub ticked: HashSet<String>,
    pub hits: DayViewHits,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct DayViewHits {
    pub prev_week: Rect,
    pub next_week: Rect,
    pub back_to_today: Rect,
    pub week_days: Vec<(Rect, DateKey)>,
    pub todos: TodoHits,
    pub thoughts: Vec<(Rect, Thought)>,
    pub links: Vec<(Rect, String)>,
}

impl DayViewHits {
    /// Everything that can be pressed, what lies on top first.
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        [self.prev_week, self.next_week, self.back_to_today]
            .into_iter()
            .chain(rects(&self.week_days))
            .chain(self.todos.buttons())
            .chain(rects(&self.links))
            .chain(rects(&self.thoughts))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WritingPage {
    Area(WritingArea),
    Note(dayleaf_editor::DocumentId),
}

/// Unified writing-mode state owned by [`App`].
#[derive(Default)]
pub(crate) struct WritingState {
    pub area: WritingArea,
    /// Whether Calendar or Tasks is on screen rather than a note or the library.
    pub area_active: bool,
    pub index: WritingIndex,
    pub capture: CaptureState,
    pub entry: EntryState,
    /// The todo being edited in its row, on whichever page it is.
    pub editing: Option<(Todo, TextField)>,
    pub calendar: CalendarState,
    pub tasks: TasksState,
    pub day: DayViewState,
    pub notice: Option<WritingNotice>,
    pub notice_undo: Option<WritingUndo>,
    pub notice_hit: NoticeHit,
    page: Option<WritingPage>,
    /// The task just finished, while its mark is being drawn.
    pub tick: Option<(String, crate::app::animation::Clock)>,
    pub page_motion: Option<super::library::FolderTransition>,
    pub card_origin: Option<(f32, f32)>,
    pub card_snapshot: Option<dayleaf_render::Snapshot>,
    /// The tabs at the bottom of a narrow window.
    pub tabs: Vec<(Rect, WritingArea)>,
    pub link_previews: crate::app::workspace::link_previews::LinkPreviewCache,
    pub link_card_hits: Vec<crate::view::preview::markdown::link_cards::LinkCardHit>,
}

impl WritingState {
    pub(crate) fn show_notice(&mut self, text: impl Into<String>, undo: Option<WritingUndo>) {
        self.notice = Some(WritingNotice::new(text, undo.is_some()));
        self.notice_undo = undo;
    }

    /// Let the notice go: it fades out and no longer takes clicks.
    pub(crate) fn clear_notice(&mut self) {
        if let Some(notice) = &mut self.notice {
            notice.leave();
        }
        self.notice_undo = None;
        self.notice_hit = NoticeHit::default();
    }
}

/// Current local calendar date (strictly local timezone, never UTC).
pub(crate) fn local_today() -> DateKey {
    let (y, m, d, _, _) = local_ymd_hm();
    DateKey::new(y, m, d).unwrap_or(DateKey {
        year: 2026,
        month: 12,
        day: 21,
    })
}

/// Current local time formatted as `"HH:MM"`.
pub(crate) fn local_hhmm() -> String {
    let (_, _, _, h, min) = local_ymd_hm();
    format!("{h:02}:{min:02}")
}

/// Convert [`DateKey`] to [`SimpleDate`] for the graphical day-picker popover.
pub(crate) const fn to_simple_date(d: DateKey) -> SimpleDate {
    SimpleDate::new(d.year, d.month, d.day)
}

/// Convert [`SimpleDate`] back to [`DateKey`].
pub(crate) fn from_simple_date(d: SimpleDate) -> Option<DateKey> {
    DateKey::new(d.year, d.month, d.day)
}

fn local_ymd_hm() -> (i32, u32, u32, u32, u32) {
    let (y, m, d, h, min, _) = crate::system::local_time();
    (
        y,
        m.max(1) as u32,
        d.max(1) as u32,
        h.max(0) as u32,
        min.max(0) as u32,
    )
}

/// Safely write UTF-8 text to `path`, creating parent folders and returning a snapshot for Undo.
pub(crate) fn write_with_undo(path: &Path, content: &str) -> Result<FileSnapshot, String> {
    let previous = std::fs::read(path).ok();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, content.as_bytes()).map_err(|e| e.to_string())?;
    Ok(FileSnapshot {
        path: path.to_path_buf(),
        previous,
    })
}

/// Safely remove `path` if present, returning a snapshot for Undo.
pub(crate) fn remove_with_undo(path: &Path) -> Result<FileSnapshot, String> {
    let previous = std::fs::read(path).ok();
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(FileSnapshot {
        path: path.to_path_buf(),
        previous,
    })
}

/// Read an existing workspace file preserving its [`TextFormat`].
pub(crate) fn read_formatted(path: &Path) -> (TextFormat, String) {
    match std::fs::read_to_string(path) {
        Ok(raw) => TextFormat::decode(&raw),
        Err(_) => (
            TextFormat {
                bom: false,
                crlf: false,
            },
            String::new(),
        ),
    }
}

/// Restore a [`WritingUndo`] snapshot to disk.
pub(crate) fn restore_undo(undo: &WritingUndo) -> Result<(), String> {
    for snap in undo.files.iter().rev() {
        match &snap.previous {
            Some(bytes) => {
                if let Some(parent) = snap.path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&snap.path, bytes).map_err(|e| e.to_string())?;
            }
            None => {
                if snap.path.exists() {
                    let _ = std::fs::remove_file(&snap.path);
                }
            }
        }
    }
    Ok(())
}

/// Relative workspace path of the currently active document, if it belongs to the workspace root.
pub(crate) fn active_note_rel_path(app: &App) -> Option<String> {
    let root = app.library_root()?;
    let active = app.editor.active?;
    let path = app.editor.documents.get(active)?.path.as_deref()?;
    let rel = path.strip_prefix(root).ok()?;
    Some(rel.to_string_lossy().replace('\\', "/"))
}

/// If the currently active note is a diary day (`日記/YYYY-MM-DD.md`), return its [`DateKey`].
pub(crate) fn active_diary_day(app: &App) -> Option<DateKey> {
    let rel = active_note_rel_path(app)?;
    day_place(&rel).map(|(d, _)| d)
}

/// The date of a diary note `日記/YYYY-MM-DD.md`, judged by its folder and file name.
pub(crate) fn diary_day_of(path: &Path) -> Option<DateKey> {
    let folder = path.parent()?.file_name()?.to_str()?;
    if folder != DayPart::Diary.folder() {
        return None;
    }
    DateKey::parse(path.file_stem()?.to_str()?)
}

impl App {
    /// Title of document `index` at the top of its pane: area pages take the area's name and
    /// diary notes read as dates (`12月16日`) instead of their file stamps.
    pub(crate) fn document_title(&self, index: usize) -> std::borrow::Cow<'_, str> {
        use std::borrow::Cow;
        if self.editor.active == Some(index) {
            if self.calendar_shown() {
                return Cow::Borrowed(WritingArea::Calendar.title());
            }
            if self.tasks_shown() {
                return Cow::Borrowed(WritingArea::Tasks.title());
            }
        }
        self.note_title(index)
    }

    /// Title of note `index` in lists, whatever page is open over it.
    pub(crate) fn note_title(&self, index: usize) -> std::borrow::Cow<'_, str> {
        use std::borrow::Cow;
        let Some(doc) = self.editor.documents.get(index) else {
            return Cow::Borrowed("");
        };
        if let Some(day) = doc.path.as_deref().and_then(diary_day_of) {
            return Cow::Owned(day.name_zh_tw(local_today()));
        }
        match doc.name() {
            Cow::Borrowed(name) => Cow::Borrowed(self.note_display_name(name)),
            Cow::Owned(name) => Cow::Owned(self.note_display_name(&name).to_owned()),
        }
    }

    /// Whether the Calendar area page is currently visible in the main pane.
    pub(crate) fn calendar_shown(&self) -> bool {
        self.writing_workspace()
            && self.library_root().is_some()
            && self.writing.area_active
            && self.writing.area == WritingArea::Calendar
    }

    /// Whether the Tasks area page is currently visible in the main pane.
    pub(crate) fn tasks_shown(&self) -> bool {
        self.writing_workspace()
            && self.library_root().is_some()
            && self.writing.area_active
            && self.writing.area == WritingArea::Tasks
    }

    /// Whether Calendar or Tasks covers the main pane. The document that was open before stays the
    /// active one behind it, and must not take keys, text or commands meanwhile.
    pub(crate) fn area_page_shown(&self) -> bool {
        self.calendar_shown() || self.tasks_shown()
    }

    /// Leave Calendar or Tasks for whatever is about to be shown in the main pane.
    pub(crate) fn leave_area_page(&mut self) {
        if !self.writing.area_active {
            return;
        }
        self.commit_inline_task_edit();
        self.writing.area_active = false;
    }

    /// The tasks of `day` outside its own diary, where they can be ticked anyway.
    pub(crate) fn day_todos(&self, day: DateKey, today: DateKey) -> Vec<Todo> {
        let diary = day_path(day, DayPart::Diary);
        let mut tasks = dayleaf_markdown::todos::due_on(
            &self.writing.index.todos,
            day,
            &self.writing.day.ticked,
            today,
        );
        tasks.retain(|task| task.note != diary);
        tasks
    }

    /// Refresh the workspace-wide todos/thoughts/diary index synchronously from disk.
    pub(crate) fn refresh_writing_index(&mut self) {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            self.writing.index = WritingIndex::default();
            return;
        };
        let today = local_today();
        self.writing.index.scan(&root, today);
        if let Some(tag) = &self.writing.tasks.tag_filter
            && !self.writing.index.tags.contains(tag)
        {
            self.writing.tasks.tag_filter = None;
        }
    }

    /// Start on the first rendered frame, after document loading and layout.
    pub(crate) fn track_writing_page(&mut self) {
        let page = if !self.writing_workspace() || self.library_root().is_none() {
            None
        } else if self.area_page_shown() {
            Some(WritingPage::Area(self.writing.area))
        } else if self.library_shown() {
            Some(WritingPage::Area(WritingArea::Notes))
        } else {
            self.editor.active().map(|doc| WritingPage::Note(doc.id))
        };
        if !matches!(page, Some(WritingPage::Note(..))) {
            self.writing.card_origin = None;
            self.writing.card_snapshot = None;
        }
        if self.writing.page != page {
            let previous = self.writing.page;
            self.writing.page = page;
            self.close_unwritten_days();
            self.writing.page_motion = if previous.is_some()
                && page.is_some()
                && !(self.library_shown() && self.library.transition.is_some())
            {
                use super::library::{FolderTransition, NavDirection, OutgoingLayer};
                let direction = if matches!(page, Some(WritingPage::Note(..))) {
                    NavDirection::Enter
                } else {
                    NavDirection::Switch
                };
                let origin = self.writing.card_origin.take();
                let shot = self.writing.card_snapshot.take();
                self.clock(direction.duration()).map(|clock| {
                    FolderTransition::for_page(
                        clock,
                        direction,
                        origin,
                        shot.map_or(OutgoingLayer::None, OutgoingLayer::Captured),
                    )
                })
            } else {
                None
            };
        }
    }

    /// Go to one of the four places.
    pub(crate) fn go_writing_area(&mut self, area: WritingArea) {
        self.commit_inline_task_edit();
        self.writing.area = area;
        match area {
            WritingArea::Today => self.open_day(local_today(), false),
            WritingArea::Notes => {
                self.writing.area_active = false;
                if self.library_root().is_some() {
                    self.browse_library();
                }
            }
            WritingArea::Calendar => {
                self.writing.area_active = true;
                self.writing.calendar = CalendarState::default();
                self.refresh_writing_index();
                self.focus = Focus::Editor;
            }
            WritingArea::Tasks => {
                self.writing.area_active = true;
                self.writing.tasks.scroll = 0.0;
                self.writing.tasks.ticked.clear();
                self.refresh_writing_index();
                self.focus = Focus::Editor;
            }
        }
        self.relayout();
        self.request_redraw();
    }

    /// Open the page of `date`. A day without a diary opens as an empty page, and only gets a file
    /// once something is written on it.
    pub(crate) fn open_day(&mut self, date: DateKey, focus_editor: bool) {
        let Some(root) = self.library_root() else {
            return;
        };
        let diary = dayleaf_editor::canonical_path(root).join(day_path(date, DayPart::Diary));
        self.leave_area_page();
        self.writing.area = WritingArea::Today;
        self.writing.day.week_offset = 0;
        self.writing.day.panel_scroll = 0.0;
        self.writing.day.ticked.clear();

        if dayleaf_backend::fs::is_file(&diary) {
            self.open_path(&diary);
        } else {
            self.open_unwritten(&diary);
        }
        if self.editor.active().is_some() {
            self.set_preview_mode(dayleaf_editor::PreviewMode::Preview);
        }
        self.refresh_writing_index();
        if focus_editor || !matches!(self.focus, Focus::Entry) {
            self.focus = Focus::Editor;
        }
        self.relayout();
        self.request_redraw();
    }

    /// Close the days that were only looked at: nothing was written, so there is no file to keep.
    fn close_unwritten_days(&mut self) {
        let left: Vec<_> = (self.editor.documents.iter())
            .filter(|doc| doc.is_unwritten() && !doc.is_dirty())
            .map(|doc| doc.id)
            .filter(|&id| {
                self.editor.active().map(|doc| doc.id) != Some(id)
                    && self.editor.panes.showing(id).is_none()
            })
            .collect();
        for id in left {
            if let Some(index) = self.editor.index_of(id) {
                self.editor.close(index);
                self.forget_document(id);
            }
        }
    }

    /// Open today's diary ready to write (`Alt+D` / jump list `--diary`).
    pub(crate) fn open_today_diary(&mut self) {
        self.open_day(local_today(), true);
    }

    /// Step the active daily page backward or forward by `delta` days.
    pub(crate) fn step_active_day(&mut self, delta: i64) {
        let current = active_diary_day(self).unwrap_or_else(local_today);
        self.open_day(current.add_days(delta), false);
    }

    /// Append a quick thought with current `HH:MM` timestamp to `日記/隨手記/YYYY-MM-DD.md`.
    pub(crate) fn jot_thought(&mut self, text: &str, day: Option<DateKey>) -> Option<WritingUndo> {
        let root = self.library_root()?.to_path_buf();
        let target_day = day.unwrap_or_else(local_today);
        let rel = day_path(target_day, DayPart::Thoughts);
        let abs = root.join(&rel);
        let (fmt, existing) = read_formatted(&abs);
        let entry = Thought::format_source(text.trim(), Some(&local_hhmm()));
        let next = append_blocks(&existing, &entry);
        let snap = write_with_undo(&abs, &fmt.encode(&next)).ok()?;
        self.refresh_writing_index();
        Some(WritingUndo { files: vec![snap] })
    }

    /// Append one or more tasks to `待辦.md`.
    pub(crate) fn add_tasks_to_inbox(
        &mut self,
        raw: &str,
        tags: &[String],
        day: Option<DateKey>,
    ) -> Option<WritingUndo> {
        let root = self.library_root()?.to_path_buf();
        let abs = root.join(TODO_INBOX);
        let (fmt, existing) = read_formatted(&abs);
        let next = append_tasks(&existing, raw, tags, day)?;
        let snap = write_with_undo(&abs, &fmt.encode(&next)).ok()?;
        self.reload_open_file_if_clean(&abs);
        self.refresh_writing_index();
        Some(WritingUndo { files: vec![snap] })
    }

    /// Toggle a task checkbox in its source file, verifying identity before writing.
    pub(crate) fn toggle_writing_todo(&mut self, todo: &Todo) -> bool {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return false;
        };
        let abs = root.join(&todo.note);
        let (fmt, existing) = read_formatted(&abs);
        let Some(next) = toggle_todo(&existing, todo) else {
            self.writing.show_notice("這個待辦剛剛改過了", None);
            self.refresh_writing_index();
            self.request_redraw();
            return false;
        };
        if write_with_undo(&abs, &fmt.encode(&next)).is_ok() {
            self.reload_open_file_if_clean(&abs);
            self.refresh_writing_index();
            self.request_redraw();
            true
        } else {
            false
        }
    }

    /// Update a task's body, tags, and due date in its source file.
    pub(crate) fn update_writing_todo(
        &mut self,
        todo: &Todo,
        new_body: &str,
        new_tags: &[String],
        new_day: Option<DateKey>,
    ) -> bool {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return false;
        };
        let abs = root.join(&todo.note);
        let (fmt, existing) = read_formatted(&abs);
        let Some(next) = update_todo(&existing, todo, new_body, new_tags, new_day) else {
            self.writing.show_notice("這個待辦剛剛改過了", None);
            self.refresh_writing_index();
            self.request_redraw();
            return false;
        };
        if let Ok(snap) = write_with_undo(&abs, &fmt.encode(&next)) {
            self.reload_open_file_if_clean(&abs);
            self.refresh_writing_index();
            self.writing
                .show_notice("已更新待辦", Some(WritingUndo { files: vec![snap] }));
            self.request_redraw();
            true
        } else {
            false
        }
    }

    /// Delete a task (and its nested children) from its source file with Undo support.
    pub(crate) fn delete_writing_todo(&mut self, todo: &Todo) -> bool {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return false;
        };
        let abs = root.join(&todo.note);
        let (fmt, existing) = read_formatted(&abs);
        let Some(next) = delete_todo(&existing, todo) else {
            self.writing.show_notice("這個待辦剛剛改過了", None);
            self.refresh_writing_index();
            self.request_redraw();
            return false;
        };
        if let Ok(snap) = write_with_undo(&abs, &fmt.encode(&next)) {
            self.reload_open_file_if_clean(&abs);
            self.refresh_writing_index();
            self.writing
                .show_notice("已刪除待辦", Some(WritingUndo { files: vec![snap] }));
            self.request_redraw();
            true
        } else {
            false
        }
    }

    /// Update an existing quick thought in place (preserving its `HH:MM`).
    pub(crate) fn update_writing_thought(&mut self, thought: &Thought, new_text: &str) -> bool {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return false;
        };
        let abs = root.join(&thought.note);
        let (fmt, existing) = read_formatted(&abs);
        let Some(next) = replace_thought(&existing, &thought.note, &thought.id, new_text) else {
            self.writing.show_notice("這則剛剛改過了", None);
            self.refresh_writing_index();
            self.request_redraw();
            return false;
        };
        if let Ok(snap) = write_with_undo(&abs, &fmt.encode(&next)) {
            self.refresh_writing_index();
            self.writing
                .show_notice("已更新隨手記", Some(WritingUndo { files: vec![snap] }));
            self.request_redraw();
            true
        } else {
            false
        }
    }

    /// Delete a quick thought; removes the file if it was the last entry.
    pub(crate) fn delete_writing_thought(&mut self, thought: &Thought) -> bool {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return false;
        };
        let abs = root.join(&thought.note);
        let (fmt, existing) = read_formatted(&abs);
        let Some(next) = remove_thought(&existing, &thought.note, &thought.id) else {
            self.writing.show_notice("這則剛剛改過了", None);
            self.refresh_writing_index();
            self.request_redraw();
            return false;
        };
        let snap = if next.is_empty() {
            remove_with_undo(&abs)
        } else {
            write_with_undo(&abs, &fmt.encode(&next))
        };
        if let Ok(snap) = snap {
            self.refresh_writing_index();
            self.writing
                .show_notice("已刪除隨手記", Some(WritingUndo { files: vec![snap] }));
            self.request_redraw();
            true
        } else {
            false
        }
    }

    /// Move a quick thought into that day's diary (write diary first, then remove thought).
    pub(crate) fn move_thought_to_diary(&mut self, thought: &Thought, day: DateKey) -> bool {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return false;
        };
        let diary_abs = root.join(day_path(day, DayPart::Diary));
        let thought_abs = root.join(&thought.note);
        let (t_fmt, t_existing) = read_formatted(&thought_abs);
        let Some(t_next) = remove_thought(&t_existing, &thought.note, &thought.id) else {
            self.writing.show_notice("這則剛剛改過了", None);
            self.refresh_writing_index();
            self.request_redraw();
            return false;
        };
        let (d_fmt, d_existing) = read_formatted(&diary_abs);
        let d_next = append_blocks(&d_existing, &thought.text);
        let Ok(d_snap) = write_with_undo(&diary_abs, &d_fmt.encode(&d_next)) else {
            return false;
        };
        let t_snap = if t_next.is_empty() {
            remove_with_undo(&thought_abs)
        } else {
            write_with_undo(&thought_abs, &t_fmt.encode(&t_next))
        };
        let Ok(t_snap) = t_snap else {
            return false;
        };
        self.reload_open_file_if_clean(&diary_abs);
        self.refresh_writing_index();
        self.writing.show_notice(
            "已放進日記",
            Some(WritingUndo {
                files: vec![d_snap, t_snap],
            }),
        );
        self.request_redraw();
        true
    }

    /// Convert a quick thought into a single-line task in `待辦.md` and remove the thought.
    pub(crate) fn make_task_of_thought(&mut self, thought: &Thought) -> bool {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return false;
        };
        let thought_abs = root.join(&thought.note);
        let (t_fmt, t_existing) = read_formatted(&thought_abs);
        let Some(t_next) = remove_thought(&t_existing, &thought.note, &thought.id) else {
            self.writing.show_notice("這則剛剛改過了", None);
            self.refresh_writing_index();
            self.request_redraw();
            return false;
        };
        let single_line = thought
            .text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let inbox_abs = root.join(TODO_INBOX);
        let (i_fmt, i_existing) = read_formatted(&inbox_abs);
        let Some(i_next) = append_tasks(&i_existing, &single_line, &[], None) else {
            return false;
        };
        let Ok(i_snap) = write_with_undo(&inbox_abs, &i_fmt.encode(&i_next)) else {
            return false;
        };
        let t_snap = if t_next.is_empty() {
            remove_with_undo(&thought_abs)
        } else {
            write_with_undo(&thought_abs, &t_fmt.encode(&t_next))
        };
        let Ok(t_snap) = t_snap else {
            return false;
        };
        self.reload_open_file_if_clean(&inbox_abs);
        self.refresh_writing_index();
        self.writing.show_notice(
            "已變成待辦",
            Some(WritingUndo {
                files: vec![i_snap, t_snap],
            }),
        );
        self.request_redraw();
        true
    }

    /// Execute a CLI or Windows Jump List quick-launch action (`--capture ...`, `--diary`).
    pub(crate) fn handle_quick_launch(&mut self, quick: crate::cli::QuickLaunch) {
        use crate::app::workspace::writing::capture::CaptureMode;
        use crate::cli::QuickLaunch;
        match quick {
            QuickLaunch::CaptureThought => self.open_capture(Some(CaptureMode::Thoughts)),
            QuickLaunch::CaptureTask => self.open_capture(Some(CaptureMode::Task)),
            QuickLaunch::CaptureNote => self.open_capture(Some(CaptureMode::Note)),
            QuickLaunch::TodayDiary => self.open_today_diary(),
        }
    }

    /// Execute the active notice's Undo snapshot if present.
    pub(crate) fn undo_writing_notice(&mut self) {
        let Some(undo) = self.writing.notice_undo.take() else {
            return;
        };
        self.writing.clear_notice();
        if restore_undo(&undo).is_ok() {
            for snap in &undo.files {
                self.reload_open_file_if_clean(&snap.path);
            }
            self.refresh_writing_index();
        }
        self.request_redraw();
    }

    /// If `path` is currently open in an editor tab without unsaved edits, refresh it from disk.
    pub(crate) fn reload_open_file_if_clean(&mut self, path: &Path) {
        let open_clean = self
            .editor
            .documents
            .iter()
            .any(|d| d.path.as_deref() == Some(path) && !d.is_dirty());
        if open_clean {
            self.reload_all();
            self.preview.markdown.memo = dayleaf_typeset::Memo::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::workspace::writing::capture::CaptureMode;
    use crate::field::TextField;

    #[test]
    fn quick_capture_thoughts_tasks_diary_and_undo_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "dayleaf-writing-e2e-{}-{}",
            std::process::id(),
            local_today().stamp()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut app = crate::app::snapshot::app_with(&dir, false);
        app.panels.sidebar.legacy_chrome = false;
        let today = local_today();

        // 1. Capture a quick thought -> written to 日記/隨手記/YYYY-MM-DD.md, undo removes it.
        app.open_capture(Some(CaptureMode::Thoughts));
        app.writing.capture.input = TextField::with_text("走廊的聲音", true);
        app.send_capture(false);
        let thought_path = dir.join(day_path(today, DayPart::Thoughts));
        let content = std::fs::read_to_string(&thought_path).unwrap();
        assert!(content.contains("走廊的聲音"), "{content}");
        assert!(app.writing.notice.is_some());

        app.undo_writing_notice();
        assert!(!thought_path.exists());

        // 2. Capture chained tasks -> written to 待辦.md with tags & date, indexed & toggled.
        app.go_writing_area(WritingArea::Tasks);
        assert!(app.tasks_shown());
        app.open_capture(Some(CaptureMode::Task));
        app.writing.capture.tags = vec!["學校".to_owned()];
        app.writing.capture.day = Some(today.add_days(1));
        app.writing.capture.input = TextField::with_text("交英文作業", false);
        app.send_capture(true);
        assert!(app.writing.capture.open);
        assert_eq!(app.writing.capture.input.text(), "");
        app.writing.capture.input = TextField::with_text("讀第三章", false);
        app.send_capture(false);

        let inbox = std::fs::read_to_string(dir.join(TODO_INBOX)).unwrap();
        assert!(inbox.contains("交英文作業 #學校"));
        assert!(inbox.contains("讀第三章 #學校"));
        assert_eq!(app.writing.index.todos.len(), 2);

        let first = app.writing.index.todos[0].clone();
        assert!(app.toggle_writing_todo(&first));
        let inbox2 = std::fs::read_to_string(dir.join(TODO_INBOX)).unwrap();
        assert!(inbox2.contains("- [x] 交英文作業"));

        // 3. Jot a thought and move it into today's diary, then undo.
        app.jot_thought("窗外下雨了", Some(today)).unwrap();
        let thought = app.writing.index.thoughts_on(today)[0].clone();
        assert!(app.move_thought_to_diary(&thought, today));
        let diary_path = dir.join(day_path(today, DayPart::Diary));
        assert_eq!(
            std::fs::read_to_string(&diary_path).unwrap(),
            "窗外下雨了\n"
        );
        assert!(!thought_path.exists());
        app.undo_writing_notice();
        assert!(!diary_path.exists());
        assert!(thought_path.exists());

        // 4. Switch to Calendar and confirm it anchors without panic.
        app.go_writing_area(WritingArea::Calendar);
        assert!(app.calendar_shown());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
