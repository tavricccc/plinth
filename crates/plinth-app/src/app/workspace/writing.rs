//! Writing-mode areas (Home / Calendar / Tasks), quick capture, daily page state,
//! and workspace-wide todo/thought indexing.

#![allow(
    clippy::disallowed_methods,
    reason = "writing workspace reads and updates local Markdown notes directly"
)]

pub(crate) mod capture;
pub(crate) mod index;
pub(crate) mod input;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use plinth_markdown::daily::{
    DateKey, DayPart, TextFormat, Thought, append_blocks, day_path, day_place, remove_thought,
    replace_thought,
};
use plinth_markdown::todos::{
    TODO_INBOX, Todo, append_tasks, delete_todo, toggle_todo, update_todo,
};
use plinth_render::Rect;

pub(crate) use capture::CaptureState;
pub(crate) use index::WritingIndex;

use crate::app::{App, Focus};
use crate::field::TextField;
use crate::view::writing::day_picker::{DayPickerHits, SimpleDate};
use crate::view::writing::notice::{NoticeHit, WritingNotice};

/// Top-level writing area selected in the sidebar or narrow-window bottom bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum WritingArea {
    /// Library grid/list of folders and notes.
    #[default]
    Home,
    /// Timeline of past months, Today hero cards, and upcoming days.
    Calendar,
    /// All open tasks sorted by due date with horizontal tag filters.
    Tasks,
}

impl WritingArea {
    pub(crate) const ALL: [Self; 3] = [Self::Home, Self::Calendar, Self::Tasks];

    pub(crate) const fn title_zh_tw(self) -> &'static str {
        match self {
            Self::Home => "主頁",
            Self::Calendar => "日曆",
            Self::Tasks => "待辦",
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

/// Narrow-window bottom floating area bar hits.
#[derive(Debug, Clone, Default)]
pub(crate) struct AreaBarHits {
    pub bar: Rect,
    pub tabs: [(Rect, WritingArea); 3],
    pub plus: Rect,
}

impl AreaBarHits {
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        let tabs = self.tabs.iter().map(|(rect, _)| *rect);
        std::iter::once(self.plus).chain(tabs)
    }
}

/// Calendar timeline view state and interactive hits.
#[derive(Debug, Clone, Default)]
pub(crate) struct CalendarState {
    pub scroll: f32,
    pub max_scroll: f32,
    pub needs_anchor_today: bool,
    pub today_y: f32,
    pub day_picker: Option<(i32, u32)>,
    pub day_picker_hits: DayPickerHits,
    pub hits: CalendarHits,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CalendarHits {
    pub day_picker_btn: Rect,
    pub open_days: Vec<(Rect, DateKey, DayPart)>,
    pub add_task_days: Vec<(Rect, DateKey)>,
    pub todo_boxes: Vec<(Rect, Todo)>,
    pub todo_rows: Vec<(Rect, Todo)>,
}

impl CalendarHits {
    /// Everything that can be pressed, what lies on top first.
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        std::iter::once(self.day_picker_btn)
            .chain(rects(&self.add_task_days))
            .chain(rects(&self.todo_boxes))
            .chain(rects(&self.todo_rows))
            .chain(self.open_days.iter().map(|(rect, ..)| *rect))
    }
}

/// The rectangles of a list of hits.
pub(crate) fn rects<T>(hits: &[(Rect, T)]) -> impl Iterator<Item = Rect> {
    hits.iter().map(|(rect, _)| *rect)
}

/// Tasks view state (filtering, recently ticked, inline editing, keyboard cursor).
#[derive(Debug, Default)]
pub(crate) struct TasksState {
    pub scroll: f32,
    pub max_scroll: f32,
    pub tag_filter: Option<String>,
    /// Recently ticked todo IDs kept visible until leaving Tasks view.
    pub ticked: HashSet<String>,
    /// Inline-edited todo `(todo, text_field)`.
    pub editing: Option<(Todo, TextField)>,
    pub selected: Option<usize>,
    pub hits: TasksHits,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TasksHits {
    pub open_inbox_btn: Rect,
    pub tag_chips: Vec<(Rect, Option<String>)>,
    pub todo_boxes: Vec<(Rect, Todo)>,
    pub todo_rows: Vec<(Rect, Todo)>,
    /// The text of the todo being edited in place.
    pub editor: Rect,
}

impl TasksHits {
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        std::iter::once(self.open_inbox_btn)
            .chain(rects(&self.tag_chips))
            .chain(rects(&self.todo_boxes))
            .chain(rects(&self.todo_rows))
    }
}

/// Height of the week and the date above the todos of a day.
pub(crate) const DAY_HEADER_TOP: f32 = 112.0;

/// Height of a day header without any todos: the row that adds one, and the space below it.
pub(crate) const DAY_HEADER_H: f32 = DAY_HEADER_TOP + TODO_ROW_H + 10.0;

/// Height of one compact todo row in the calendar, the task list and a day header.
pub(crate) const TODO_ROW_H: f32 = 36.0;

/// Daily page header, week strip, and quick-thoughts stream state.
#[derive(Debug, Clone, Default)]
pub(crate) struct DayViewState {
    pub part: DayPartState,
    pub week_offset: i64,
    pub todo_scroll: f32,
    pub thoughts_scroll: f32,
    pub thoughts_max_scroll: f32,
    pub ticked: HashSet<String>,
    pub day_picker: Option<(i32, u32)>,
    pub day_picker_hits: DayPickerHits,
    /// Tracks a freshly created empty diary path so leaving without writing cleans it up safely.
    pub fresh_empty_diary: Option<PathBuf>,
    pub hits: DayViewHits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum DayPartState {
    #[default]
    Diary,
    Thoughts,
}

impl From<DayPartState> for DayPart {
    fn from(value: DayPartState) -> Self {
        match value {
            DayPartState::Diary => DayPart::Diary,
            DayPartState::Thoughts => DayPart::Thoughts,
        }
    }
}

impl From<DayPart> for DayPartState {
    fn from(value: DayPart) -> Self {
        match value {
            DayPart::Diary => DayPartState::Diary,
            DayPart::Thoughts => DayPartState::Thoughts,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct DayViewHits {
    pub prev_week: Rect,
    pub next_week: Rect,
    pub week_days: Vec<(Rect, DateKey)>,
    pub day_picker_btn: Rect,
    pub add_task_btn: Rect,
    pub part_diary: Rect,
    pub part_thoughts: Rect,
    pub todo_boxes: Vec<(Rect, Todo)>,
    pub todo_rows: Vec<(Rect, Todo)>,
    pub thoughts: Vec<(Rect, Thought)>,
    pub links: Vec<(Rect, String)>,
    pub todo_clip: Rect,
    pub todo_max_scroll: f32,
}

impl DayViewHits {
    /// Everything that can be pressed, what lies on top first.
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        [
            self.prev_week,
            self.next_week,
            self.day_picker_btn,
            self.part_diary,
            self.part_thoughts,
            self.add_task_btn,
        ]
        .into_iter()
        .chain(rects(&self.week_days))
        .chain(rects(&self.todo_boxes))
        .chain(rects(&self.todo_rows))
        .chain(rects(&self.links))
        .chain(rects(&self.thoughts))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WritingPage {
    Area(WritingArea),
    Note(plinth_editor::DocumentId, DayPartState),
}

/// Unified writing-mode state owned by [`App`].
#[derive(Default)]
pub(crate) struct WritingState {
    pub area: WritingArea,
    /// Whether the active view is showing one of the three area pages (`Calendar` / `Tasks` / `Home`)
    /// rather than an open note tab.
    pub area_active: bool,
    pub index: WritingIndex,
    pub capture: CaptureState,
    pub calendar: CalendarState,
    pub tasks: TasksState,
    pub day: DayViewState,
    pub notice: Option<WritingNotice>,
    pub notice_undo: Option<WritingUndo>,
    pub notice_hit: NoticeHit,
    page: Option<WritingPage>,
    pub page_motion: Option<super::library::FolderTransition>,
    pub card_origin: Option<(f32, f32)>,
    pub card_snapshot: Option<plinth_render::Snapshot>,
    pub area_bar_hits: AreaBarHits,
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
                return Cow::Borrowed("日曆");
            }
            if self.tasks_shown() {
                return Cow::Borrowed("待辦");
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
        self.writing.tasks.ticked.clear();
        self.writing.calendar.day_picker = None;
    }

    pub(crate) fn day_header_todos(&self, day: DateKey, today: DateKey) -> Vec<Todo> {
        let diary = day_path(day, DayPart::Diary);
        let mut tasks = plinth_markdown::todos::due_on(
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
            Some(WritingPage::Area(WritingArea::Home))
        } else {
            self.editor
                .active()
                .map(|doc| WritingPage::Note(doc.id, self.writing.day.part))
        };
        if !matches!(page, Some(WritingPage::Note(..))) {
            self.writing.card_origin = None;
            self.writing.card_snapshot = None;
        }
        if self.writing.page != page {
            let previous = self.writing.page;
            self.writing.page = page;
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

    /// Switch to one of the three top-level writing areas (`主頁 / 日曆 / 待辦`).
    pub(crate) fn go_writing_area(&mut self, area: WritingArea) {
        if self.writing.area == WritingArea::Tasks && area != WritingArea::Tasks {
            self.commit_inline_task_edit();
            self.writing.tasks.ticked.clear();
        }
        self.cleanup_fresh_empty_diary();
        self.writing.area = area;
        match area {
            WritingArea::Home => {
                self.writing.area_active = false;
                if self.library_root().is_some() {
                    self.browse_library();
                }
            }
            WritingArea::Calendar => {
                self.writing.area_active = true;
                self.writing.calendar.needs_anchor_today = true;
                self.writing.calendar.day_picker = None;
                self.refresh_writing_index();
                self.focus = Focus::Editor;
            }
            WritingArea::Tasks => {
                self.writing.area_active = true;
                self.writing.tasks.scroll = 0.0;
                self.refresh_writing_index();
                self.focus = Focus::Editor;
            }
        }
        self.request_redraw();
    }

    /// Open the diary (or quick-thoughts stream) for `date`.
    pub(crate) fn open_day(&mut self, date: DateKey, part: DayPart, focus_editor: bool) {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return;
        };
        self.cleanup_fresh_empty_diary();
        self.leave_area_page();
        self.writing.day.part = part.into();
        self.writing.day.week_offset = 0;
        self.writing.day.thoughts_scroll = 0.0;
        self.writing.day.todo_scroll = 0.0;
        self.writing.day.day_picker = None;
        self.writing.day.ticked.clear();

        let diary_rel = day_path(date, DayPart::Diary);
        let diary_abs = root.join(&diary_rel);
        let existed = diary_abs.exists();
        if !existed {
            if let Some(parent) = diary_abs.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::write(&diary_abs, b"").is_ok() {
                self.writing.day.fresh_empty_diary = Some(diary_abs.clone());
            }
        }
        self.open_path(&diary_abs);
        if self.editor.active().is_some() {
            self.set_preview_mode(plinth_editor::PreviewMode::Preview);
        }
        self.refresh_writing_index();
        if focus_editor {
            self.focus = Focus::Editor;
        }
        self.request_redraw();
    }

    /// Delete a freshly created empty diary if it is still blank on disk (re-reading disk first so
    /// concurrent sync writes are never lost).
    pub(crate) fn cleanup_fresh_empty_diary(&mut self) {
        let Some(path) = self.writing.day.fresh_empty_diary.take() else {
            return;
        };
        // If still open and dirty in the editor, keep it.
        let active_is_same = self
            .editor
            .active
            .and_then(|i| self.editor.documents.get(i))
            .is_some_and(|d| d.path.as_deref() == Some(path.as_path()));
        if active_is_same {
            return;
        }
        if let Ok(text) = std::fs::read_to_string(&path)
            && text.trim().is_empty()
        {
            let _ = std::fs::remove_file(&path);
        }
    }

    /// Open today's diary ready to write (`Alt+D` / jump list `--diary`).
    pub(crate) fn open_today_diary(&mut self) {
        self.open_day(local_today(), DayPart::Diary, true);
    }

    /// Step the active daily page backward or forward by `delta` days.
    pub(crate) fn step_active_day(&mut self, delta: i64) {
        let current = active_diary_day(self).unwrap_or_else(local_today);
        let part: DayPart = self.writing.day.part.into();
        self.open_day(current.add_days(delta), part, false);
    }

    /// Toggle between Diary and Quick Thoughts on the active daily page.
    pub(crate) fn toggle_day_part(&mut self) {
        if active_diary_day(self).is_none() {
            return;
        }
        self.writing.day.part = match self.writing.day.part {
            DayPartState::Diary => DayPartState::Thoughts,
            DayPartState::Thoughts => DayPartState::Diary,
        };
        self.refresh_writing_index();
        self.request_redraw();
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
            QuickLaunch::TodayDiary => self.open_day(local_today(), DayPart::Diary, true),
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
            self.preview.markdown.memo = plinth_typeset::Memo::default();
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
            "plinth-writing-e2e-{}-{}",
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
