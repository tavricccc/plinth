//! 本地笔记库：浏览真实目录，在后台读取卡片的摘要，不导入或改写文件。

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};

use dayleaf_editor::{DirEntry, EntryKind, list_dir};
use dayleaf_preview::markdown::{self, Align, Block, IMAGE_MARK, is_markdown};
use unicode_segmentation::UnicodeSegmentation;

use super::*;
use crate::app::scroll::ScrollTarget;

mod attachment;
pub(crate) mod drag;
mod motion;
pub(crate) use attachment::{AttachmentKind, AttachmentPreview, JsonExcerpt};
use motion::CardMotion;
pub(crate) use motion::{
    FolderTransition, IncomingLayer, NavDirection, OutgoingLayer, OutgoingLibrary,
};

pub(in crate::app) const HOME_ROW: f32 = 34.0;
const SCAN_BATCH_SIZE: usize = 8;
const CACHED_FOLDERS: usize = 6;
const CACHED_CARDS_PER_FOLDER: usize = 4096;
const CACHED_PREVIEW_BYTES_PER_FOLDER: usize = 8 * 1024 * 1024;
const PREVIEW_BYTES: u64 = 4096;
const DOCXML_PREVIEW_BYTES: u64 = 256 * 1024;
const PREVIEW_LINES: usize = 14;
const LINE_CHARS: usize = 200;
const PREVIEW_TABLE_ROWS: usize = 3;
const PREVIEW_TABLE_COLUMNS: usize = 6;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum LibraryTarget {
    CreateNote,
    Root,
    /// The folder that holds the one on screen.
    Parent,
    Card(usize),
}

/// Height of a note card and of a folder chip, and the space between two of them.
const CARD_H: f32 = 172.0;
const CARD_MIN_W: f32 = 210.0;
const CARD_GAP: f32 = 14.0;
const CHIP_H: f32 = 40.0;
const CHIP_GAP: f32 = 8.0;

/// Where the folders and the notes of a page are: the folders as chips in rows, the notes as
/// cards below them. Drawing, scrolling and dragging share it.
pub(crate) struct Grid {
    pub(crate) body: Rect,
    /// The place of each card before scrolling, in the order of the cards.
    places: Vec<Rect>,
    height: f32,
}

impl Grid {
    pub(crate) fn new(area: Rect, cards: &[Card]) -> Self {
        let chips = |card: &Card| card.is_folder().then_some(card.chip_w);
        Self::place(area, cards.iter().map(chips))
    }

    /// Lay out a page with only `count` notes.
    pub(crate) fn of_notes(area: Rect, count: usize) -> Self {
        Self::place(area, (0..count).map(|_| None))
    }

    /// Lay out chips as wide as given, and a card for each `None`.
    fn place(area: Rect, items: impl Iterator<Item = Option<f32>>) -> Self {
        use crate::view::writing::page::{HEAD_H, margin};
        let inset = margin(area).min(area.w * 0.25);
        let body = Rect::new(
            area.x + inset,
            area.y + HEAD_H,
            (area.w - 2.0 * inset).max(1.0),
            (area.h - HEAD_H).max(0.0),
        );
        let cols = ((body.w + CARD_GAP) / (CARD_MIN_W + CARD_GAP))
            .floor()
            .max(1.0);
        let width = ((body.w - CARD_GAP * (cols - 1.0)) / cols).floor();
        let cols = cols as usize;

        let items: Vec<Option<f32>> = items.collect();
        let (mut x, mut y) = (0.0, 6.0);
        let mut places = vec![Rect::default(); items.len()];
        for (place, w) in places.iter_mut().zip(&items) {
            let Some(w) = w.map(|w| w.clamp(1.0, body.w)) else {
                continue;
            };
            if x > 0.0 && x + w > body.w {
                (x, y) = (0.0, y + CHIP_H + CHIP_GAP);
            }
            *place = Rect::new(body.x + x, body.y + y, w, CHIP_H);
            x += w + CHIP_GAP;
        }
        let top = if x > 0.0 { y + CHIP_H + 22.0 } else { y };
        let mut bottom = if x > 0.0 { y + CHIP_H } else { 0.0 };
        let notes = (places.iter_mut().zip(&items)).filter(|(_, w)| w.is_none());
        for (n, (place, _)) in notes.enumerate() {
            let y = top + (n / cols) as f32 * (CARD_H + CARD_GAP);
            let x = (n % cols) as f32 * (width + CARD_GAP);
            *place = Rect::new(body.x + x, body.y + y, width, CARD_H);
            bottom = y + CARD_H;
        }
        Self {
            body,
            places,
            height: bottom + 28.0,
        }
    }

    pub(crate) fn card(&self, index: usize, scroll: f32) -> Rect {
        let place = self.places[index];
        Rect::new(place.x, place.y - scroll, place.w, place.h)
    }

    /// The cards that can be seen, in order.
    pub(crate) fn visible(&self, scroll: f32) -> impl Iterator<Item = usize> + '_ {
        let (top, bottom) = (self.body.y + scroll, self.body.bottom() + scroll);
        (self.places.iter().enumerate())
            .filter(move |(_, place)| place.bottom() > top && place.y < bottom)
            .map(|(index, _)| index)
    }

    pub(crate) fn content_height(&self) -> f32 {
        self.height
    }

    pub(crate) fn max_scroll(&self) -> f32 {
        (self.height - self.body.h).max(0.0)
    }

    /// Covers the same vertical span as the cards but hugs the editor edge.
    pub(crate) fn scroll_track(&self, editor: Rect) -> Rect {
        Rect::new(editor.x, self.body.y, editor.w, self.body.h)
    }
}

#[derive(Clone)]
pub(crate) struct Card {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) content: CardContent,
    /// Last modification time in Unix seconds, shown under note cards.
    pub(crate) modified: Option<i64>,
    /// Width of the chip of a folder, measured when it is drawn.
    pub(crate) chip_w: f32,
}

impl Card {
    pub(crate) fn is_folder(&self) -> bool {
        matches!(self.content, CardContent::Folder(_))
    }

    fn attachment(&self) -> Option<(&Path, AttachmentKind)> {
        match &self.content {
            CardContent::Attachment(kind) => Some((&self.path, *kind)),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub(crate) enum CardContent {
    Note(Vec<PreviewLine>),
    /// 渐进加载第一阶段：已拿到笔记标题，正等待后台读取正文摘要。
    PendingNote,
    /// Virtual "Today" card prepended inside the `日記` folder when today's diary does not yet exist.
    TodayDiary(dayleaf_markdown::daily::DateKey),
    Attachment(AttachmentKind),
    File,
    /// A folder and how many things are in it, once counted.
    Folder(Option<usize>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PreviewLine {
    Text(String),
    Heading(String),
    List(String),
    /// 待办项和它是否已完成。
    Task(String, bool),
    Quote(String),
    Code(String),
    Table(Box<PreviewTable>),
    Rule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewTable {
    pub(crate) aligns: Vec<Align>,
    pub(crate) rows: Vec<Vec<String>>,
    pub(crate) header: bool,
    pub(crate) more_rows: bool,
    pub(crate) more_columns: bool,
}

pub(crate) type Attachments = HashMap<PathBuf, Arc<AttachmentPreview>>;

#[derive(Default)]
struct Snapshot {
    cards: Vec<Card>,
    attachments: Attachments,
}

#[derive(Clone, PartialEq, Eq)]
struct ListingOptions {
    show_hidden: bool,
    reverse: bool,
    manual: Option<Vec<String>>,
}

struct CachedFolder {
    path: PathBuf,
    options: ListingOptions,
    snapshot: Snapshot,
}

enum ScanUpdate {
    /// 第一阶段：拿到当前目录的条目列表后立刻上屏，用户可马上浏览和点击。
    Listing(Vec<Card>),
    /// 渐进批次：将第 `start` 项起已就绪的摘要、文件夹封面与缩略图原地填回卡片网格。
    Batch {
        start: usize,
        cards: Vec<Card>,
        attachments: Attachments,
    },
    /// 渐进扫描全部完成。
    Done,
    /// 非渐进刷新完成或发生错误：一次性替换整份快照，刷新途中保留旧网格。
    Complete(io::Result<Snapshot>),
}

type Scan = (u64, ListingOptions, ScanUpdate);

pub(crate) struct Library {
    pub(crate) folder: Option<PathBuf>,
    pub(crate) cards: Vec<Card>,
    pub(crate) attachments: Attachments,
    listing: Option<ListingOptions>,
    recent: VecDeque<CachedFolder>,
    pub(crate) error: Option<String>,
    pub(crate) scroll: f32,
    motion: CardMotion,
    pub(crate) card_drag: Option<drag::LibraryCardDrag>,
    /// 进入、退出或切换文件夹时的双快照焦点缩放过渡；结束时立即释放快照内存。
    pub(crate) transition: Option<FolderTransition>,
    /// 鼠标按下文件夹卡片瞬间顺手保存的画面快照，松开进入时直接复用，免去首帧重绘 9-12 张文件夹卡片。
    pub(crate) press_shot: Option<(Rect, dayleaf_render::Snapshot)>,
    pub(crate) pressed: Option<PathBuf>,
    /// Changes only on navigation. Same-directory refreshes are queued without canceling the scan.
    generation: Arc<AtomicU64>,
    queued: bool,
    running: bool,
    loading_since: Option<std::time::Instant>,
    scans: (mpsc::Sender<Scan>, mpsc::Receiver<Scan>),
}

impl Default for Library {
    fn default() -> Self {
        Self {
            folder: None,
            cards: Vec::new(),
            attachments: HashMap::new(),
            listing: None,
            recent: VecDeque::new(),
            error: None,
            scroll: 0.0,
            motion: CardMotion::default(),
            card_drag: None,
            transition: None,
            press_shot: None,
            pressed: None,
            generation: Arc::default(),
            queued: false,
            running: false,
            loading_since: None,
            scans: mpsc::channel(),
        }
    }
}

impl Library {
    pub(crate) fn loading(&self) -> bool {
        self.running || self.queued
    }

    /// 当前是否处于需要显示骨架/加载指示的状态（空网格等待目录，或卡片仍在补齐摘要）。
    pub(crate) fn loading_visual(&self) -> bool {
        self.loading()
            && (self.listing.is_none()
                || self
                    .cards
                    .iter()
                    .any(|card| matches!(card.content, CardContent::PendingNote)))
    }

    /// 骨架呼吸动画的已运行秒数。
    pub(crate) fn loading_phase(&self) -> f32 {
        self.loading_since
            .map_or(0.0, |since| since.elapsed().as_secs_f32())
    }

    pub(crate) fn card_offset(&self, path: &Path) -> [f32; 2] {
        self.motion.offset(path)
    }

    pub(in crate::app) fn animating(&self) -> bool {
        self.motion.moving()
            || self.card_drag.as_ref().is_some_and(|d| d.started)
            || self.transition.is_some()
    }

    pub(in crate::app) fn settle_animations(&mut self) {
        if self.transition.as_ref().is_some_and(FolderTransition::done) {
            self.transition = None;
        }
    }

    /// 出现目录项即可开始过渡。缩略图与摘要在自己的卡片内补齐。
    pub(crate) fn incoming_ready(&self) -> bool {
        self.listing.is_some() || !self.loading()
    }

    fn cache_folder(
        &mut self,
        path: PathBuf,
        options: ListingOptions,
        cards: &[Card],
        attachments: &Attachments,
    ) {
        if cards.len() > CACHED_CARDS_PER_FOLDER {
            return;
        }

        // 从前向后保留缩略图，使返回时先恢复网格上方。原像素由 Arc 共用。
        let mut bytes = 0;
        let attachments = cards
            .iter()
            .filter_map(|card| {
                let (path, _) = card.attachment()?;
                let preview = attachments.get(path)?;
                let size = preview.cache_bytes();
                if bytes + size > CACHED_PREVIEW_BYTES_PER_FOLDER {
                    return None;
                }
                bytes += size;
                Some((path.to_path_buf(), Arc::clone(preview)))
            })
            .collect();
        self.recent
            .retain(|entry| entry.path != path || entry.options != options);
        self.recent.push_back(CachedFolder {
            path,
            options,
            snapshot: Snapshot {
                cards: cards.to_vec(),
                attachments,
            },
        });
        if self.recent.len() > CACHED_FOLDERS {
            self.recent.pop_front();
        }
    }

    fn take_cached(&mut self, path: &Path, options: &ListingOptions) -> Option<Snapshot> {
        let index = self
            .recent
            .iter()
            .position(|entry| entry.path == path && &entry.options == options)?;
        self.recent.remove(index).map(|entry| entry.snapshot)
    }
}

impl App {
    /// Move the cards that make room for a dragged one, and the dragged one itself.
    pub(crate) fn track_library_motion(&mut self) {
        let animate = self.library_shown() && self.window.handle.is_some() && self.animations_on();
        let now = std::time::Instant::now();
        self.sync_library_drag_motion(now, animate);
        self.library.motion.update(animate, now);
    }

    pub(crate) fn library_root(&self) -> Option<&Path> {
        self.editor.root()
    }

    pub(crate) fn library_shown(&self) -> bool {
        self.library_root().is_some() && self.editor.active().is_none()
    }

    pub(crate) fn library_home_button(&self) -> Rect {
        if self.writing_workspace()
            || self.library_root().is_none()
            || self.panels.sidebar.view != SidebarView::Files
        {
            return Rect::default();
        }
        let r = self.layout.sidebar_header;
        Rect::new(
            r.x + 8.0,
            r.bottom() + 2.0,
            (r.w - 16.0).max(0.0),
            HOME_ROW - 6.0,
        )
        .intersect(self.layout.sidebar)
    }

    /// 回到笔记库根目录，当前笔记先保存，留在后台。
    pub(in crate::app) fn browse_library(&mut self) {
        let Some(root) = self.library_root().map(Path::to_path_buf) else {
            return;
        };
        self.browse_library_folder(root, Focus::Editor);
    }

    pub(in crate::app) fn browse_library_folder(&mut self, folder: PathBuf, focus: Focus) {
        self.leave_area_page();
        self.remember_workspace_visit();
        if self.notebook_sidebar() && focus == Focus::Editor {
            self.reveal_path(&folder);
        }
        let was_shown = self.library_shown();
        self.set_library_folder(folder, was_shown);
        if !was_shown {
            self.auto_save_active();
            self.editor.active = None;
            self.release_background();
        }
        self.focus = focus;
        self.outline_source_changed();
        self.sync_outline(std::time::Instant::now());
        self.relayout();
        self.remember_workspace_visit();
        self.request_redraw();
    }

    pub(in crate::app) fn press_library(&mut self, target: LibraryTarget) {
        if target == LibraryTarget::Root {
            self.browse_library();
            return;
        }
        if !self.library_shown() {
            return;
        }
        match target {
            LibraryTarget::CreateNote => {
                if let Some(folder) = self.library.folder.clone() {
                    self.create_folder_note(folder);
                }
            }
            LibraryTarget::Root => unreachable!(),
            LibraryTarget::Parent => {
                let parent = (self.library.folder.as_deref()).and_then(Path::parent);
                if let Some(parent) = parent.map(Path::to_path_buf) {
                    self.browse_library_folder(parent, Focus::Editor);
                }
            }
            LibraryTarget::Card(index) => {
                let Some(card) = self.library.cards.get(index) else {
                    return;
                };
                let path = card.path.clone();
                if card.is_folder() {
                    self.library.pressed = Some(path);
                }
                self.arm_library_card_drag(index, self.pointer.mouse);
            }
        }
        self.request_redraw();
    }

    pub(in crate::app) fn take_pressed_folder(&mut self) -> Option<PathBuf> {
        self.library.pressed.take()
    }

    pub(in crate::app) fn release_library_folder(&mut self, index: usize, pressed: &Path) {
        if self
            .library
            .cards
            .get(index)
            .is_some_and(|c| c.is_folder() && c.path == pressed)
        {
            self.browse_library_folder(pressed.to_path_buf(), Focus::Editor);
        }
    }

    /// 同 Quiet MD 的卡片加号：直接在该目录创建并打开一篇笔记。
    fn create_folder_note(&mut self, dir: PathBuf) {
        if self.writing_workspace()
            && let Some(root) = self.library_root()
            && let Ok(rel) = dir.strip_prefix(root)
            && rel.to_string_lossy().replace('\\', "/")
                == dayleaf_markdown::daily::DayPart::Diary.folder()
        {
            let today = crate::app::workspace::writing::local_today();
            self.open_day(today, true);
            return;
        }
        let _ = self.create_note_in_dir(dir);
    }

    /// 切换目录时保留展开状态，再次选中当前目录时只切换侧栏的展开状态。
    pub(in crate::app) fn activate_tree_folder(&mut self, index: usize) {
        let Some(ws) = &self.editor.workspace else {
            return;
        };
        let Some(entry) = ws.rows().get(index) else {
            return;
        };
        let path = ws
            .segment()
            .filter(|_| ws.selected == Some(index))
            .unwrap_or(&entry.path);
        let notebook = self.notebook_sidebar();
        if notebook && !self.library_shown() {
            self.set_dir_expanded(index, None);
            return;
        }
        let browsing = self.library_shown();
        let can_browse = (notebook || browsing)
            && self
                .library_root()
                .is_some_and(|root| path.starts_with(root));
        let current = browsing && self.library.folder.as_deref() == Some(path);
        let destination = (can_browse && !current).then(|| path.to_path_buf());
        self.set_dir_expanded(index, (notebook && destination.is_some()).then_some(true));
        if let Some(folder) = destination {
            self.browse_library_folder(folder, Focus::Tree);
        }
    }

    pub(in crate::app) fn sync_library(&mut self) {
        if self.library_shown()
            && let Some(root) = self.library_root()
            && self
                .library
                .folder
                .as_deref()
                .is_none_or(|path| !path.starts_with(root))
        {
            self.set_library_folder(root.to_path_buf(), false);
        }
    }

    pub(in crate::app) fn reset_library(&mut self) {
        self.note_links = Default::default();
        self.library.folder = None;
        self.library.cards.clear();
        self.library.attachments.clear();
        self.library.listing = None;
        self.library.recent.clear();
        self.library.error = None;
        self.library.scroll = 0.0;
        self.library.motion = CardMotion::default();
        self.library.card_drag = None;
        self.library.transition = None;
        self.library.press_shot = None;
        self.library.pressed = None;
        self.library.generation.fetch_add(1, Ordering::Relaxed);
        self.library.queued = false;
        self.library.loading_since = None;
    }

    fn set_library_folder(&mut self, folder: PathBuf, animate_from_visible: bool) {
        if self.library.folder.as_ref() == Some(&folder) {
            return;
        }
        let direction = NavDirection::between(self.library.folder.as_deref(), &folder);
        // 借用 `self.clock` 校验动态效果开关并同步当前显示器的帧间隔（如 120Hz ProMotion）。
        let animate = self.clock(direction.duration()).is_some();
        let old_folder = self.library.folder.take();
        let old_cards = std::mem::take(&mut self.library.cards);
        let old_attachments = std::mem::take(&mut self.library.attachments);
        let old_error = self.library.error.take();
        let old_listing = self.library.listing.take();
        if let (Some(path), Some(options)) = (old_folder.clone(), old_listing.clone()) {
            self.library
                .cache_folder(path, options, &old_cards, &old_attachments);
        }
        let old_scroll = self.library.scroll;
        self.library.motion = CardMotion::default();
        let press_shot = self.library.press_shot.take();

        self.library.transition = animate.then(|| {
            let mut origin = None;
            let outgoing = if animate_from_visible
                && old_folder.is_some()
                && (old_listing.is_some() || old_error.is_some())
            {
                if direction == NavDirection::Enter && self.layout.editor.w > 0.0 {
                    let grid = Grid::new(self.layout.editor, &old_cards);
                    let clamped = old_scroll.min(grid.max_scroll());
                    origin = old_cards
                        .iter()
                        .enumerate()
                        .find(|(_, c)| {
                            c.is_folder() && (c.path == folder || folder.starts_with(&c.path))
                        })
                        .map(|(i, _)| {
                            let r = grid.card(i, clamped);
                            (r.x + r.w * 0.5, r.y + r.h * 0.5)
                        });
                }
                if let Some((rect, snap)) = press_shot
                    && rect == self.layout.editor
                {
                    OutgoingLayer::Captured(snap)
                } else {
                    OutgoingLayer::Pending(Box::new(OutgoingLibrary {
                        folder: old_folder.clone(),
                        cards: old_cards,
                        attachments: old_attachments,
                        scroll: old_scroll,
                        error: old_error,
                    }))
                }
            } else {
                OutgoingLayer::None
            };
            FolderTransition::new_waiting(direction, origin, old_folder, outgoing)
        });

        self.library.generation.fetch_add(1, Ordering::Relaxed);
        let options = self.library_listing_options();
        if let Some(snapshot) = self.library.take_cached(&folder, &options) {
            self.library.cards = snapshot.cards;
            self.library.attachments = snapshot.attachments;
            self.library.listing = Some(options);
        }
        self.library.folder = Some(folder);
        self.library.scroll = 0.0;
        self.library.pressed = None;
        self.library.loading_since = Some(std::time::Instant::now());
        self.hits.library.clear();
        self.refresh_library();
    }

    pub(in crate::app) fn library_paths_changed(&mut self, rescan: bool, paths: &[PathBuf]) {
        self.note_links_changed(rescan, paths);
        if self.library.folder.as_deref().is_some_and(|folder| {
            rescan
                || paths.iter().any(|p| {
                    folder.starts_with(p)
                        || p.parent() == Some(folder)
                        || p.parent().and_then(Path::parent) == Some(folder)
                        || (p.starts_with(folder)
                            && (is_note(p)
                                || is_docxml_candidate(p)
                                || AttachmentKind::of(p).is_some()))
                })
        }) {
            self.refresh_library();
        }
    }

    fn library_listing_options(&self) -> ListingOptions {
        let manual = if self.panels.sidebar.manual_sort {
            self.library
                .folder
                .as_ref()
                .and_then(|dir| self.panels.sidebar.manual_orders.get(dir))
                .cloned()
        } else {
            None
        };
        ListingOptions {
            show_hidden: self.panels.sidebar.show_hidden_files,
            reverse: self.panels.sidebar.reverse_name_order,
            manual,
        }
    }

    pub(in crate::app) fn refresh_library(&mut self) {
        if self.library.folder.is_some() {
            self.library.queued = true;
            self.start_library_scan();
        }
    }

    pub(in crate::app) fn reorder_library_cards_in_place(&mut self, dir: &Path, names: &[String]) {
        self.library.recent.retain(|entry| entry.path != dir);
        if self.library.folder.as_deref() != Some(dir) {
            return;
        }
        let mut rank: HashMap<&str, usize> = HashMap::with_capacity(names.len());
        for (pos, name) in names.iter().enumerate() {
            rank.entry(name.as_str()).or_insert(pos);
        }
        let old = std::mem::take(&mut self.library.cards);
        let mut keyed: Vec<(usize, usize, Card)> = old
            .into_iter()
            .enumerate()
            .map(|(i, card)| {
                let entry_name = card
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&card.name);
                let pos = rank.get(entry_name).map_or((1, i), |&idx| (0, idx));
                (pos.0, pos.1, card)
            })
            .collect();
        keyed.sort_by_key(|&(grp, pos, _)| (grp, pos));
        self.library.cards = keyed.into_iter().map(|(_, _, c)| c).collect();
        self.library.listing = Some(self.library_listing_options());
        self.hits.library.clear();
        if let Some(transition) = self.library.transition.as_mut() {
            transition.invalidate_incoming();
        }
    }

    /// Replace the grid and its previews together, keeping the previous grid during a refresh.
    fn show_library_snapshot(&mut self, options: ListingOptions, snapshot: io::Result<Snapshot>) {
        let library = &mut self.library;
        let snapshot = match snapshot {
            Ok(snapshot) => {
                library.error = None;
                library.listing = Some(options);
                snapshot
            }
            Err(error) => {
                library.error = Some(error.to_string());
                library.listing = None;
                Snapshot::default()
            }
        };
        if !library
            .cards
            .iter()
            .map(|c| &c.path)
            .eq(snapshot.cards.iter().map(|c| &c.path))
        {
            library.pressed = None;
            self.hits.library.clear();
        }
        library.cards = snapshot.cards;
        library.attachments = snapshot.attachments;
        if let Some(transition) = library.transition.as_mut() {
            transition.invalidate_incoming();
        }
        self.set_pane_scroll(ScrollTarget::Library, self.library.scroll);
        self.request_redraw();
    }

    fn apply_library_batch(&mut self, start: usize, cards: Vec<Card>, attachments: Attachments) {
        for (offset, card) in cards.into_iter().enumerate() {
            if let Some(slot) = self.library.cards.get_mut(start + offset)
                && slot.path == card.path
            {
                *slot = card;
            }
        }
        self.library.attachments.extend(attachments);
        if let Some(transition) = self.library.transition.as_mut() {
            transition.invalidate_incoming();
        }
        self.request_redraw();
    }

    fn start_library_scan(&mut self) {
        if self.library.running || !self.library.queued {
            return;
        }
        let Some(folder) = self.library.folder.clone() else {
            return;
        };
        let progressive = self.library.listing.is_none();
        if progressive {
            self.library
                .loading_since
                .get_or_insert_with(std::time::Instant::now);
        }
        self.library.queued = false;
        self.library.running = true;
        let generation = Arc::clone(&self.library.generation);
        let version = generation.load(Ordering::Relaxed);
        let root = self.library_root().map(Path::to_path_buf);
        let options = self.library_listing_options();
        let sender = self.library.scans.0.clone();
        let proxy = self.link.proxy.clone();
        self.spawn_then(UserEvent::LibraryScanned, move || {
            let emit = |update: ScanUpdate| {
                let _ = sender.send((version, options.clone(), update));
                if let Some(proxy) = &proxy {
                    let _ = proxy.send_event(UserEvent::LibraryScanned);
                }
            };
            let result = match (root, dayleaf_config::files::canonicalize(&folder)) {
                (Some(root), Ok(path)) if folder.starts_with(&root) && path.starts_with(&root) => {
                    if progressive {
                        scan_library_progressive(
                            &root,
                            &folder,
                            &options,
                            || generation.load(Ordering::Relaxed) != version,
                            &emit,
                        )
                        .map(|done| {
                            if done {
                                ScanUpdate::Done
                            } else {
                                ScanUpdate::Complete(Ok(Snapshot::default()))
                            }
                        })
                    } else {
                        scan_library(&root, &folder, &options, || {
                            generation.load(Ordering::Relaxed) != version
                        })
                        .map(|snapshot| ScanUpdate::Complete(Ok(snapshot)))
                    }
                }
                (_, Err(error)) => Err(error),
                _ => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            };
            let final_update = match result {
                Ok(update) => update,
                Err(error) => ScanUpdate::Complete(Err(error)),
            };
            let _ = sender.send((version, options, final_update));
        });
    }

    pub(in crate::app) fn poll_library(&mut self) {
        let current = self.library.generation.load(Ordering::Relaxed);
        while let Ok((version, options, update)) = self.library.scans.1.try_recv() {
            match update {
                ScanUpdate::Listing(cards) => {
                    if version == current && self.library.listing.is_none() {
                        self.library.cards = cards;
                        self.library.listing = Some(options);
                        self.library.error = None;
                        if let Some(transition) = self.library.transition.as_mut() {
                            transition.invalidate_incoming();
                        }
                        self.set_pane_scroll(ScrollTarget::Library, self.library.scroll);
                        self.request_redraw();
                    }
                }
                ScanUpdate::Batch {
                    start,
                    cards,
                    attachments,
                } => {
                    if version == current {
                        self.apply_library_batch(start, cards, attachments);
                    }
                }
                ScanUpdate::Done => {
                    self.library.running = false;
                    if version == current {
                        self.library.loading_since = None;
                        if let Some(transition) = self.library.transition.as_mut() {
                            transition.invalidate_incoming();
                        }
                        self.request_redraw();
                    }
                }
                ScanUpdate::Complete(snapshot) => {
                    self.library.running = false;
                    if version == current {
                        self.library.loading_since = None;
                        self.show_library_snapshot(options, snapshot);
                    }
                }
            }
        }
        self.start_library_scan();
    }
}

/// Entries of a page of the library. The pictures of the notes are no notes, so their folder stays
/// out.
fn home_entries(root: &Path, folder: &Path, options: &ListingOptions) -> io::Result<Vec<DirEntry>> {
    let mut entries = sorted_entries(folder, options)?;
    if !options.show_hidden {
        let pictures = dayleaf_editor::paste::assets_folder(Some(root), &root.join("_.md"));
        // The days have the calendar.
        let days = root.join(dayleaf_markdown::daily::DayPart::Diary.folder());
        entries.retain(|entry| {
            entry.kind != EntryKind::Dir || (entry.path != pictures && entry.path != days)
        });
    }
    Ok(entries)
}

fn sorted_entries(folder: &Path, options: &ListingOptions) -> io::Result<Vec<DirEntry>> {
    let mut entries = visible_entries(folder, options.show_hidden)?;
    if let Some(order) = options.manual.as_deref() {
        let mut rank: HashMap<&str, usize> = HashMap::with_capacity(order.len());
        for (pos, name) in order.iter().enumerate() {
            rank.entry(name.as_str()).or_insert(pos);
        }
        let mut keyed: Vec<(usize, usize, DirEntry)> = entries
            .into_iter()
            .enumerate()
            .map(|(i, e)| {
                let k = rank.get(e.name.as_str()).map_or((1, i), |&pos| (0, pos));
                (k.0, k.1, e)
            })
            .collect();
        keyed.sort_by_key(|&(grp, pos, _)| (grp, pos));
        entries = keyed.into_iter().map(|(_, _, e)| e).collect();
    } else {
        // The folders by name, the notes with the one changed last first.
        let split = entries.partition_point(|entry| entry.kind == EntryKind::Dir);
        if options.reverse {
            entries[..split].reverse();
        }
        let changed = |entry: &DirEntry| entry.metadata().and_then(|meta| meta.modified);
        entries[split..].sort_by_key(|entry| std::cmp::Reverse(changed(entry)));
    }
    Ok(entries)
}

fn placeholder_card(entry: &DirEntry) -> Card {
    if entry.kind == EntryKind::Dir {
        Card {
            path: entry.path.clone(),
            name: entry.name.clone(),
            content: CardContent::Folder(None),
            modified: None,
            chip_w: 0.0,
        }
    } else if !entry.symlink && is_note(&entry.path) {
        Card {
            path: entry.path.clone(),
            name: note_name(entry),
            content: CardContent::PendingNote,
            modified: None,
            chip_w: 0.0,
        }
    } else if !entry.symlink
        && let Some(kind) = AttachmentKind::of(&entry.path)
    {
        Card {
            path: entry.path.clone(),
            name: entry.name.clone(),
            content: CardContent::Attachment(kind),
            modified: None,
            chip_w: 0.0,
        }
    } else {
        Card {
            path: entry.path.clone(),
            name: entry.name.clone(),
            content: CardContent::File,
            modified: None,
            chip_w: 0.0,
        }
    }
}

fn scan_entry(
    root: &Path,
    entry: DirEntry,
    show_hidden: bool,
    attachments: &mut Attachments,
) -> Card {
    let card = if entry.kind == EntryKind::Dir {
        let count = (!entry.symlink
            && dayleaf_config::files::canonicalize(&entry.path)
                .is_ok_and(|path| path.starts_with(root))
            && dayleaf_backend::fs::symlink_metadata(&entry.path).is_ok_and(|meta| meta.is_dir()))
        .then(|| visible_entries(&entry.path, show_hidden).ok())
        .flatten()
        .map(|entries| entries.len());
        Card {
            path: entry.path,
            name: entry.name,
            content: CardContent::Folder(count),
            modified: None,
            chip_w: 0.0,
        }
    } else {
        file_card(root, entry)
    };
    if let Some((path, kind)) = card.attachment()
        && let Some(preview) = attachment::load(root, path, kind)
    {
        attachments.insert(path.to_path_buf(), Arc::new(preview));
    }
    card
}

fn today_diary_card_if_needed(root: &Path, folder: &Path, existing: &[DirEntry]) -> Option<Card> {
    let rel = folder.strip_prefix(root).ok()?;
    if rel.to_string_lossy().replace('\\', "/") != dayleaf_markdown::daily::DayPart::Diary.folder()
    {
        return None;
    }
    let today = crate::app::workspace::writing::local_today();
    let today_name = format!("{}.md", today.stamp());
    if existing.iter().any(|e| e.name == today_name) {
        return None;
    }
    Some(Card {
        path: folder.join(&today_name),
        name: "今天".to_owned(),
        content: CardContent::TodayDiary(today),
        modified: None,
        chip_w: 0.0,
    })
}

/// 渐进扫描：先立刻发回目录项占位卡片，再按批次流式补齐封面、摘要与附件缩略图。
///
/// 返回 `Ok(true)` 表示已发回占位并按批次完成；`Ok(false)` 表示目录为空。
fn scan_library_progressive(
    root: &Path,
    folder: &Path,
    options: &ListingOptions,
    canceled: impl Fn() -> bool,
    emit: &impl Fn(ScanUpdate),
) -> io::Result<bool> {
    let entries = home_entries(root, folder, options)?;
    let today_card = today_diary_card_if_needed(root, folder, &entries);
    if entries.is_empty() && today_card.is_none() {
        return Ok(false);
    }
    let mut listing: Vec<Card> =
        Vec::with_capacity(entries.len() + usize::from(today_card.is_some()));
    let offset = usize::from(today_card.is_some());
    if let Some(card) = today_card {
        listing.push(card);
    }
    listing.extend(entries.iter().map(placeholder_card));
    emit(ScanUpdate::Listing(listing));

    let (mut start, mut files) = (offset, false);
    let mut cards = Vec::with_capacity(SCAN_BATCH_SIZE);
    let mut attachments = HashMap::new();
    let mut flush = |cards: &mut Vec<Card>, attachments: &mut Attachments| {
        if !cards.is_empty() {
            let count = cards.len();
            emit(ScanUpdate::Batch {
                start,
                cards: std::mem::take(cards),
                attachments: std::mem::take(attachments),
            });
            start += count;
        }
    };
    for entry in entries {
        if canceled() {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        if !files && entry.kind != EntryKind::Dir {
            flush(&mut cards, &mut attachments);
            files = true;
        }
        cards.push(scan_entry(
            root,
            entry,
            options.show_hidden,
            &mut attachments,
        ));
        if cards.len() == SCAN_BATCH_SIZE {
            flush(&mut cards, &mut attachments);
        }
    }
    flush(&mut cards, &mut attachments);
    Ok(true)
}

fn scan_library(
    root: &Path,
    folder: &Path,
    options: &ListingOptions,
    canceled: impl Fn() -> bool,
) -> io::Result<Snapshot> {
    let entries = home_entries(root, folder, options)?;
    let today_card = today_diary_card_if_needed(root, folder, &entries);
    let mut snapshot = Snapshot {
        cards: Vec::with_capacity(entries.len() + usize::from(today_card.is_some())),
        attachments: HashMap::new(),
    };
    if let Some(card) = today_card {
        snapshot.cards.push(card);
    }
    for entry in entries {
        if canceled() {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        let card = scan_entry(root, entry, options.show_hidden, &mut snapshot.attachments);
        snapshot.cards.push(card);
    }
    Ok(snapshot)
}

/// Whether `path` is named like a note: a Markdown file or a Typst document.
pub(in crate::app) fn is_note(path: &Path) -> bool {
    is_markdown(path) || dayleaf_typst::is_typst(path)
}

fn is_docxml_candidate(path: &Path) -> bool {
    dayleaf_preview::docxml::is_docxml_extension(path)
}

fn file_card(root: &Path, entry: DirEntry) -> Card {
    let (name, content) = if !entry.symlink
        && (is_note(&entry.path) || is_docxml_candidate(&entry.path))
        && let Some(lines) = read_page(root, &entry.path)
    {
        (note_name(&entry), CardContent::Note(lines))
    } else {
        let content = if !entry.symlink
            && let Some(kind) = AttachmentKind::of(&entry.path)
        {
            CardContent::Attachment(kind)
        } else {
            CardContent::File
        };
        (entry.name, content)
    };
    let modified = dayleaf_backend::fs::metadata(&entry.path)
        .ok()
        .and_then(|meta| meta.modified)
        .map(|stamp| stamp.secs);
    Card {
        path: entry.path,
        name,
        content,
        modified,
        chip_w: 0.0,
    }
}

fn visible_entries(folder: &Path, show_hidden: bool) -> io::Result<Vec<DirEntry>> {
    let mut entries = list_dir(folder)?;
    if !show_hidden {
        entries.retain(|entry| !entry.name.starts_with('.'));
    }
    // `待辦.md` has its own Tasks area and does not appear as a Home card (§4.3 & §5.1).
    entries.retain(|entry| {
        !(entry.kind == EntryKind::File && entry.name == dayleaf_markdown::todos::TODO_INBOX)
    });
    Ok(entries)
}

pub(super) fn entries(folder: &Path) -> io::Result<Vec<DirEntry>> {
    // 笔记索引只包含可见的笔记，不跟随符号链接。
    Ok(visible_entries(folder, false)?
        .into_iter()
        .filter(|entry| !entry.symlink && (entry.kind == EntryKind::Dir || is_note(&entry.path)))
        .collect())
}

fn note_name(entry: &DirEntry) -> String {
    entry
        .path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&entry.name)
        .to_owned()
}

#[allow(
    clippy::disallowed_methods,
    reason = "笔记库只浏览本机目录，按字节上限读取缩略页"
)]
fn read_page(root: &Path, path: &Path) -> Option<Vec<PreviewLine>> {
    let docxml = is_docxml_candidate(path);
    let metadata = std::fs::symlink_metadata(path).ok()?;
    if !metadata.is_file()
        || crate::system::is_dataless(&metadata)
        || !dayleaf_config::files::canonicalize(path).is_ok_and(|path| path.starts_with(root))
    {
        return None;
    }
    let limit = if docxml {
        DOCXML_PREVIEW_BYTES
    } else {
        PREVIEW_BYTES
    };
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(limit)
        .read_to_end(&mut bytes)
        .ok()?;
    if docxml {
        if !dayleaf_preview::docxml::is_docxml_bytes(&bytes) {
            return None;
        }
        let converted = dayleaf_preview::docxml::convert(&bytes).ok()?;
        return Some(preview_lines(&converted.markdown));
    }
    let text = dayleaf_editor::encoding::decode_prefix(&bytes, metadata.len() > bytes.len() as u64);
    Some(page_lines(path, &text))
}

#[cfg(test)]
#[test]
fn library_preview_reads_multilingual_utf16() {
    let text = "# 日本語 한국어\n\nالعربية";
    for (bom, encode) in [
        ([0xff, 0xfe], u16::to_le_bytes as fn(u16) -> [u8; 2]),
        ([0xfe, 0xff], u16::to_be_bytes as fn(u16) -> [u8; 2]),
    ] {
        let bytes: Vec<_> = bom
            .into_iter()
            .chain(text.encode_utf16().flat_map(encode))
            .collect();
        assert_eq!(
            preview_lines(&dayleaf_editor::encoding::decode_prefix(&bytes, false)),
            preview_lines(text)
        );
    }
}

/// 笔记 `path` 的开头，去掉标记后的各行；`text` 是其开头的文字，可以在任意处截断。
pub(crate) fn page_lines(path: &Path, text: &str) -> Vec<PreviewLine> {
    use dayleaf_typst::Excerpt;
    if !dayleaf_typst::is_typst(path) {
        return preview_lines(text);
    }
    let lines = dayleaf_typst::excerpt(text.trim_start_matches('\u{feff}'), PREVIEW_LINES);
    let line = |line| match line {
        Excerpt::Heading(text) => PreviewLine::Heading(preview_text(&text)),
        Excerpt::Text(text) => PreviewLine::Text(preview_text(&text)),
        Excerpt::Item(text) => PreviewLine::List(preview_text(&text)),
        Excerpt::Code(text) => PreviewLine::Code(preview_text(&text)),
    };
    lines.into_iter().map(line).collect()
}

pub(crate) fn preview_lines(text: &str) -> Vec<PreviewLine> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.split_inclusive('\n');
    let mut skip = 0;
    if let Some(first) = lines.next().filter(|line| line.trim() == "---") {
        let mut end = first.len();
        for line in lines {
            end += line.len();
            if matches!(line.trim(), "---" | "...") {
                skip = end;
                break;
            }
        }
    }
    let md = markdown::parse(&text[skip..]);
    let mut out = Vec::new();
    let mut remaining = PREVIEW_LINES;
    collect_lines(&md.blocks, &mut out, &mut remaining, 0);
    out
}

fn preview_text(text: &str) -> String {
    let mut text = text.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
    text.retain(|c| c != IMAGE_MARK && !c.is_control());
    if let Some((end, _)) = text.grapheme_indices(true).nth(LINE_CHARS) {
        text.truncate(end);
        text.push('…');
    }
    text
}

fn collect_lines(
    blocks: &[Block],
    out: &mut Vec<PreviewLine>,
    remaining: &mut usize,
    depth: usize,
) {
    if depth >= 5 {
        return;
    }
    for block in blocks {
        if *remaining == 0 {
            return;
        }
        let mut push = |text: &str, kind: fn(String) -> PreviewLine| {
            let text = preview_text(text);
            if !text.trim().is_empty() && *remaining > 0 {
                out.push(kind(text));
                *remaining -= 1;
            }
        };
        match block {
            Block::Paragraph(text) => push(&text.text, PreviewLine::Text),
            Block::Heading(_, text) => push(&text.text, PreviewLine::Heading),
            Block::Code { text, .. } => {
                for line in text.lines().take(3) {
                    push(line, PreviewLine::Code);
                }
            }
            Block::Quote(_, children) => {
                let from = out.len();
                collect_lines(children, out, remaining, depth + 1);
                for line in &mut out[from..] {
                    if let PreviewLine::Text(text) = line {
                        *line = PreviewLine::Quote(std::mem::take(text));
                    }
                }
            }
            Block::List(_, items) => {
                for item in items.iter().take(5) {
                    let from = out.len();
                    collect_lines(&item.blocks, out, remaining, depth + 1);
                    if let Some(line @ PreviewLine::Text(_)) = out.get_mut(from)
                        && let PreviewLine::Text(text) = line
                    {
                        let text = std::mem::take(text);
                        *line = match item.task {
                            Some(done) => PreviewLine::Task(text, done),
                            None => PreviewLine::List(text),
                        };
                    }
                }
            }
            Block::Table(aligns, rows, header) => {
                let columns = rows
                    .iter()
                    .map(Vec::len)
                    .max()
                    .unwrap_or(0)
                    .max(aligns.len());
                let shown = columns.min(PREVIEW_TABLE_COLUMNS);
                if shown > 0 && !rows.is_empty() {
                    let count = rows.len().min(PREVIEW_TABLE_ROWS).min(*remaining);
                    out.push(PreviewLine::Table(Box::new(PreviewTable {
                        aligns: (0..shown)
                            .map(|i| aligns.get(i).copied().unwrap_or_default())
                            .collect(),
                        rows: rows[..count]
                            .iter()
                            .map(|row| {
                                row.iter()
                                    .take(shown)
                                    .map(|c| preview_text(&c.text))
                                    .collect()
                            })
                            .collect(),
                        header: *header,
                        more_rows: rows.len() > count,
                        more_columns: columns > shown,
                    })));
                    *remaining -= count;
                }
            }
            Block::Rule(_) => {
                out.push(PreviewLine::Rule);
                *remaining -= 1;
            }
            Block::Math(text, _) => push(text, PreviewLine::Code),
            Block::Details { summary, .. } => push(&summary.text, PreviewLine::Heading),
            Block::Footnote(..) => {}
        }
    }
}
