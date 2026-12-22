//! Quick-capture floating panel state machine (`CapturePanel`, matching `ios/Plinth/Core/Capture.swift`).

use std::path::Path;

use plinth_markdown::daily::{DateKey, DayPart, Thought, append_blocks, day_path};
use plinth_markdown::todos::Todo;
use plinth_render::Rect;

use super::{
    WritingArea, WritingUndo, local_today, read_formatted, to_simple_date, write_with_undo,
};
use crate::app::input::context_menu::{MenuEntry, MenuTarget, menu_below};
use crate::app::workspace::templates::TemplateEntry;
use crate::app::{App, Focus};
use crate::field::TextField;
use crate::view::writing::day_picker::DayPickerHits;

/// Capture panel target mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CaptureMode {
    /// Quick thought (`日記/隨手記/YYYY-MM-DD.md`).
    #[default]
    Thoughts,
    /// Task (`待辦.md`).
    Task,
    /// New note (or append to today's diary when inside the `日記` folder).
    Note,
}

impl CaptureMode {
    pub(crate) const ALL: [Self; 3] = [Self::Thoughts, Self::Task, Self::Note];

    pub(crate) const fn title_zh_tw(self, in_diary: bool) -> &'static str {
        match self {
            Self::Thoughts => "隨手記",
            Self::Task => "待辦",
            Self::Note if in_diary => "日記",
            Self::Note => "新筆記",
        }
    }
}

/// Which inline chip-strip option picker is currently open inside the capture panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CaptureChoice {
    Day,
    Tags,
}

/// How many templates the panel shows before the rest goes into a menu.
pub(crate) const SHOWN_TEMPLATES: usize = 3;

/// What a note of its own starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoteStart {
    Blank,
    /// Index into [`CaptureState::templates`].
    Template(usize),
    /// Opens the menu with every template.
    More,
}

/// Interactive hit regions computed while painting `CapturePanel`.
#[derive(Debug, Clone, Default)]
pub(crate) struct CaptureHits {
    pub panel: Rect,
    pub field: Rect,
    pub modes: [(Rect, CaptureMode); 3],
    pub delete_btn: Rect,
    pub day_toggle: Rect,
    pub tag_toggle: Rect,
    pub expand_btn: Rect,
    pub send_btn: Rect,
    pub note_starts: Vec<(Rect, NoteStart)>,
    pub folder_btn: Rect,
    pub day_chips: Vec<(Rect, DayChipAction)>,
    pub tag_chips: Vec<(Rect, TagChipAction)>,
    pub day_picker: DayPickerHits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DayChipAction {
    Set(DateKey),
    OpenPicker,
    Clear,
    ReopenDayChoice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TagChipAction {
    Toggle(String),
    AddNew,
    ReopenTagChoice,
}

/// Persistent state of the floating Quick Capture panel.
#[derive(Default)]
pub(crate) struct CaptureState {
    pub open: bool,
    pub mode: CaptureMode,
    pub input: TextField,
    pub day: Option<DateKey>,
    pub tags: Vec<String>,
    pub editing_todo: Option<Todo>,
    pub editing_thought: Option<Thought>,
    pub thought_day: Option<DateKey>,
    pub choosing: Option<CaptureChoice>,
    pub day_picker: Option<(i32, u32)>,
    pub new_tag_input: Option<TextField>,
    pub prev_focus: Option<Focus>,
    /// Where new notes go, relative to the library; `None` is the folder on screen.
    pub folder: Option<String>,
    /// Folders offered by the location menu, the library itself first.
    pub folders: Vec<String>,
    /// Templates to start from, those used last first; read when the panel opens.
    pub templates: Vec<TemplateEntry>,
    pub hits: CaptureHits,
}

impl CaptureState {
    pub(crate) fn is_changing(&self) -> bool {
        self.editing_todo.is_some() || self.editing_thought.is_some()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.input.text().trim().is_empty()
    }
}

impl App {
    /// Folder that new notes go to, relative to the library (empty for the library itself): the one
    /// chosen in the panel, or else the one on screen in Home.
    pub(crate) fn capture_target_folder(&self) -> String {
        if let Some(folder) = &self.writing.capture.folder {
            return folder.clone();
        }
        if self.writing.area != WritingArea::Home || self.writing.area_active {
            return String::new();
        }
        let Some(root) = self.library_root() else {
            return String::new();
        };
        let Some(folder) = self.library.folder.as_deref() else {
            return String::new();
        };
        folder
            .strip_prefix(root)
            .ok()
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default()
    }

    pub(crate) fn capture_in_diary(&self) -> bool {
        self.capture_target_folder() == DayPart::Diary.folder()
    }

    fn reveal_capture(&mut self) {
        if !self.writing.capture.open {
            self.writing.capture_motion = self.clock(std::time::Duration::from_millis(190));
            self.writing.capture.templates = self.templates();
        }
        self.writing.capture.open = true;
    }

    /// Open the quick capture panel with an optional explicit mode.
    pub(crate) fn open_capture(&mut self, mode: Option<CaptureMode>) {
        if !self.writing.capture.open {
            self.writing.capture.prev_focus = Some(self.focus);
            if !self.writing.capture.is_changing()
                && self.writing.capture.input.text().is_empty()
                && !self.state.capture_draft.is_empty()
            {
                self.writing.capture.input = TextField::with_text(&self.state.capture_draft, true);
            }
        }
        self.writing.capture.mode = mode.unwrap_or(if self.tasks_shown() {
            CaptureMode::Task
        } else {
            CaptureMode::Thoughts
        });
        self.reveal_capture();
        self.writing.capture.choosing = None;
        self.writing.capture.day_picker = None;
        self.writing.capture.new_tag_input = None;
        self.focus = Focus::Capture;
        self.request_redraw();
    }

    /// Open quick capture directly in Task mode pre-filled with `day`.
    pub(crate) fn open_capture_task_for(&mut self, day: DateKey) {
        self.writing.capture.day = Some(day);
        self.open_capture(Some(CaptureMode::Task));
    }

    /// Open quick capture directly in Thoughts mode targeting `day`.
    pub(crate) fn open_capture_thought_for(&mut self, day: DateKey) {
        self.writing.capture.thought_day = Some(day);
        self.open_capture(Some(CaptureMode::Thoughts));
    }

    /// Open quick capture to edit an existing quick thought.
    pub(crate) fn open_capture_edit_thought(&mut self, thought: Thought) {
        self.writing.capture.prev_focus = Some(self.focus);
        self.writing.capture.input = TextField::with_text(&thought.text, true);
        self.writing.capture.editing_thought = Some(thought);
        self.writing.capture.editing_todo = None;
        self.writing.capture.mode = CaptureMode::Thoughts;
        self.reveal_capture();
        self.focus = Focus::Capture;
        self.request_redraw();
    }

    /// Open quick capture to edit an existing task.
    pub(crate) fn open_capture_edit_todo(&mut self, todo: Todo) {
        self.writing.capture.prev_focus = Some(self.focus);
        self.writing.capture.input = TextField::with_text(&todo.body, false);
        self.writing.capture.day = todo.day;
        self.writing.capture.tags = todo.tags.clone();
        self.writing.capture.editing_todo = Some(todo);
        self.writing.capture.editing_thought = None;
        self.writing.capture.mode = CaptureMode::Task;
        self.reveal_capture();
        self.focus = Focus::Capture;
        self.request_redraw();
    }

    /// Close the quick capture panel, preserving unsent draft text.
    pub(crate) fn close_capture(&mut self) {
        self.writing.capture_motion = None;
        let was_changing = self.writing.capture.is_changing();
        if !was_changing {
            self.persist_capture_draft();
        }
        self.writing.capture.open = false;
        self.writing.capture.folder = None;
        self.writing.capture.thought_day = None;
        self.writing.capture.choosing = None;
        self.writing.capture.day_picker = None;
        self.writing.capture.new_tag_input = None;
        if was_changing {
            self.writing.capture.editing_todo = None;
            self.writing.capture.editing_thought = None;
            self.writing.capture.day = None;
            self.writing.capture.tags.clear();
            self.writing.capture.input = TextField::with_text(&self.state.capture_draft, true);
        }
        self.focus = self
            .writing
            .capture
            .prev_focus
            .take()
            .unwrap_or(Focus::Editor);
        self.request_redraw();
    }

    /// Sync unsent draft text into `state.capture_draft`.
    pub(crate) fn persist_capture_draft(&mut self) {
        if self.writing.capture.is_changing() {
            return;
        }
        let text = self.writing.capture.input.text().to_owned();
        if self.state.capture_draft != text {
            self.update_state(|s| s.capture_draft = text);
        }
    }

    /// Submit the capture panel's current text. When `goes_on` is true (task chaining on Enter),
    /// keeps the panel open with cleared text while keeping `day` and `tags`.
    pub(crate) fn send_capture(&mut self, goes_on: bool) {
        let text = self.writing.capture.input.text().trim().to_owned();
        if text.is_empty() {
            return;
        }
        if let Some(todo) = self.writing.capture.editing_todo.clone() {
            let tags = self.writing.capture.tags.clone();
            let day = self.writing.capture.day;
            self.update_writing_todo(&todo, &text, &tags, day);
            self.close_capture();
            return;
        }
        if let Some(thought) = self.writing.capture.editing_thought.clone() {
            self.update_writing_thought(&thought, &text);
            self.close_capture();
            return;
        }

        let mode = self.writing.capture.mode;
        let in_diary = self.capture_in_diary();
        let thought_day = self.writing.capture.thought_day;
        let tags = self.writing.capture.tags.clone();
        let day = self.writing.capture.day;

        let undo: Option<WritingUndo> = match mode {
            CaptureMode::Thoughts => self.jot_thought(&text, thought_day),
            CaptureMode::Task => self.add_tasks_to_inbox(&text, &tags, day),
            CaptureMode::Note if in_diary => self.append_text_to_today_diary(&text),
            CaptureMode::Note => self.create_note_from_capture(&text).map(|(_, u)| u),
        };
        let Some(undo) = undo else {
            return;
        };

        self.writing.capture.input = TextField::default();
        self.update_state(|s| s.capture_draft.clear());

        if goes_on {
            self.request_redraw();
            return;
        }

        let is_seen = match mode {
            CaptureMode::Task => self.tasks_shown(),
            CaptureMode::Thoughts => {
                self.writing.day.part == super::DayPartState::Thoughts
                    && super::active_diary_day(self)
                        == Some(thought_day.unwrap_or_else(local_today))
            }
            CaptureMode::Note => in_diary && super::active_diary_day(self) == Some(local_today()),
        };

        self.writing.capture.day = None;
        self.writing.capture.tags.clear();
        self.close_capture();

        if !is_seen {
            let msg = match mode {
                CaptureMode::Thoughts => "已加到隨手記",
                CaptureMode::Task => "已加到待辦",
                CaptureMode::Note if in_diary => "已放進日記",
                CaptureMode::Note => "已新增筆記",
            };
            self.writing.show_notice(msg, Some(undo));
        }
        self.request_redraw();
    }

    /// Expand a Note capture into a full-screen note (or today's diary when inside `日記`).
    pub(crate) fn expand_capture_to_note(&mut self) {
        let text = self.writing.capture.input.text().trim().to_owned();
        let in_diary = self.capture_in_diary();
        self.close_capture();
        if in_diary {
            if !text.is_empty() {
                let _ = self.append_text_to_today_diary(&text);
            }
            self.open_today_diary();
        } else if let Some((path, _)) = self.create_note_from_capture(&text) {
            self.writing.area_active = false;
            self.open_path(&path);
        }
        self.writing.capture.input = TextField::default();
        self.update_state(|s| s.capture_draft.clear());
        self.request_redraw();
    }

    fn append_text_to_today_diary(&mut self, text: &str) -> Option<WritingUndo> {
        let root = self.library_root()?.to_path_buf();
        let abs = root.join(day_path(local_today(), DayPart::Diary));
        let (fmt, existing) = read_formatted(&abs);
        let next = append_blocks(&existing, text);
        let snap = write_with_undo(&abs, &fmt.encode(&next)).ok()?;
        self.reload_open_file_if_clean(&abs);
        self.refresh_writing_index();
        Some(WritingUndo { files: vec![snap] })
    }

    fn create_note_from_capture(&mut self, raw: &str) -> Option<(std::path::PathBuf, WritingUndo)> {
        let root = self.library_root()?.to_path_buf();
        let rel_folder = self.capture_target_folder();
        let dir = if rel_folder.is_empty() {
            root
        } else {
            root.join(&rel_folder)
        };
        let titled = titled_markdown(raw);
        let stem = sanitize_note_stem(first_line(raw));
        let path = unique_md_path(&dir, &stem);
        let snap = write_with_undo(&path, &titled).ok()?;
        self.refresh_writing_index();
        Some((path, WritingUndo { files: vec![snap] }))
    }

    /// Start a note of its own, blank or from the template at `index`, and open it. Unlike sending
    /// the panel, this never adds to today's diary, and what was being written stays as a draft.
    pub(crate) fn start_note(&mut self, index: Option<usize>) {
        let template = index.and_then(|i| self.writing.capture.templates.get(i).cloned());
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return;
        };
        let dir = root.join(self.capture_target_folder());
        self.close_capture();
        self.writing.area_active = false;
        let Some(template) = template else {
            self.create_note_in_dir(dir, false);
            return;
        };
        let stem = sanitize_note_stem(first_line(&template.content));
        if self.create_note_with(dir, Some(&stem), template.content.as_bytes(), false) {
            self.remember_template(&template.id);
        }
    }

    /// Open the menu with every folder of the library, below the location button.
    pub(crate) fn open_capture_folder_menu(&mut self) {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return;
        };
        self.writing.capture.folders = library_folders(&root);
        let at = menu_below(self.writing.capture.hits.folder_btn);
        self.open_context_menu(MenuTarget::CaptureFolder, at);
    }

    /// Entries of the location menu: the folders, then what can be created.
    pub(crate) fn capture_folder_menu(&self) -> Vec<MenuEntry> {
        use crate::app::input::context_menu::MenuCommand;
        (0..self.writing.capture.folders.len())
            .map(|i| MenuEntry::Item(MenuCommand::CaptureFolder(i), true))
            .chain([
                MenuEntry::Separator,
                MenuEntry::Item(MenuCommand::NewFolder, true),
                MenuEntry::Separator,
                MenuEntry::Item(MenuCommand::NewManagedWorkspace, true),
            ])
            .collect()
    }

    /// Name of the folder `rel` as shown in the panel and its menu.
    pub(crate) fn capture_folder_label(rel: &str) -> String {
        if rel.is_empty() {
            plinth_i18n::t!("workspace-library-home").to_owned()
        } else {
            rel.replace('/', " / ")
        }
    }

    /// Create the folder `name` inside the chosen location and choose it.
    pub(crate) fn create_capture_folder(&mut self, name: &str) -> std::io::Result<()> {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return Ok(());
        };
        let root = plinth_config::files::canonicalize(&root)?;
        let parent = self.capture_target_folder();
        let dir = plinth_config::files::canonicalize(&root.join(&parent))?;
        let kind = plinth_editor::EntryKind::Dir;
        let path = plinth_editor::create_at(&root, &dir, name.trim(), kind, &[])?;
        if let Some(ws) = &mut self.editor.workspace {
            ws.created(&path);
        }
        self.library_paths_changed(false, std::slice::from_ref(&path));
        let rel = path.strip_prefix(&root).unwrap_or(&path);
        self.writing.capture.folder = Some(rel.to_string_lossy().replace('\\', "/"));
        Ok(())
    }

    /// Open the graphical day picker inside the capture panel.
    pub(crate) fn open_capture_day_picker(&mut self) {
        let seed = self.writing.capture.day.unwrap_or_else(local_today);
        let simple = to_simple_date(seed);
        self.writing.capture.day_picker = Some((simple.year, simple.month));
        self.request_redraw();
    }
}

/// Turn the first line into `# Title\n\n...` if not already starting with `#`.
pub(crate) fn titled_markdown(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with('#') {
        return format!("{trimmed}\n");
    }
    match trimmed.split_once('\n') {
        Some((head, rest)) => format!("# {head}\n\n{}\n", rest.trim_start_matches('\n')),
        None => format!("# {trimmed}\n"),
    }
}

/// The first line with anything on it, without the marks of a heading.
fn first_line(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .trim_start_matches('#')
        .trim()
}

/// Every folder below `root`, relative to it and by name, after the empty path of `root` itself.
fn library_folders(root: &Path) -> Vec<String> {
    let mut found = vec![String::new()];
    let mut next = 0;
    while next < found.len() {
        let parent = found[next].clone();
        next += 1;
        let Ok(entries) = plinth_backend::fs::read_dir(&root.join(&parent)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') || !plinth_backend::fs::is_dir(&path) {
                continue;
            }
            found.push(if parent.is_empty() {
                name.to_owned()
            } else {
                format!("{parent}/{name}")
            });
        }
    }
    found.sort_by_key(|rel| rel.to_lowercase());
    found
}

fn sanitize_note_stem(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            _ => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let trimmed: String = cleaned.chars().take(60).collect();
    if trimmed.is_empty() {
        "未命名".to_owned()
    } else {
        trimmed
    }
}

fn unique_md_path(dir: &Path, stem: &str) -> std::path::PathBuf {
    let first = dir.join(format!("{stem}.md"));
    if !first.exists() {
        return first;
    }
    for n in 2..=999 {
        let candidate = dir.join(format!("{stem} {n}.md"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem} 1000.md"))
}
