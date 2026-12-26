//! 在最近用过的笔记间切换：按一下 `Ctrl+Tab` 回到上一篇，按住 `Ctrl` 时列出最近的笔记，
//! 松开打开选中的一篇，同系统的 `Alt+Tab`。

use std::path::Path;

use std::time::{Duration, Instant};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::*;

/// 按住多久才显示列表：很快按一下时直接切换，不闪出列表。
const REVEAL: Duration = Duration::from_millis(130);
/// 列表最多同时显示的行数，更多时随选中项滚动。
const MAX_ROWS: usize = 10;
/// 每行的高度和列表的最大宽度（逻辑像素）。
pub(crate) const SWITCHER_ROW: f32 = 28.0;
const WIDTH: f32 = 340.0;

/// 正在进行的切换。
pub(crate) struct Switcher {
    /// 打开着的笔记，最近用过的在前。
    pub(crate) notes: Vec<DocumentId>,
    pub(crate) selected: usize,
    /// 列表中显示的第一行。
    pub(crate) first: usize,
    /// 按下快捷键时按着的修饰键，全部松开时打开选中的笔记。
    held: ModifiersState,
    since: Instant,
}

impl Switcher {
    fn rows(&self) -> usize {
        self.notes.len().min(MAX_ROWS)
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        self.first = (self.first).clamp((index + 1).saturating_sub(self.rows()), index);
    }

    fn step(&mut self, forward: bool) {
        let count = self.notes.len();
        self.select((self.selected + if forward { 1 } else { count - 1 }) % count);
    }

    /// 当前显示的各行在 [`Self::notes`] 中的序号。
    pub(crate) fn visible(&self) -> std::ops::Range<usize> {
        self.first..self.first + self.rows()
    }
}

impl App {
    /// 开始切换，已在切换时移动选中项；快捷键不带修饰键时没有松开的时机，直接切换。
    pub(in crate::app) fn switch_note(&mut self, forward: bool) {
        if let Some(switcher) = &mut self.overlays.switcher {
            switcher.step(forward);
            self.request_redraw();
            return;
        }
        let shown = (self.editor.active())
            .filter(|_| !self.calendar_shown() && !self.tasks_shown())
            .map(|doc| doc.id);
        let mut notes = self.editor.recent();
        // 没有未保存的修改、文件又已不在的笔记打不开了，不列出。
        notes.retain(|&id| {
            Some(id) == shown
                || self.editor.document(id).is_some_and(|doc| {
                    doc.is_dirty() || doc.path.as_deref().is_none_or(|path| self.may_exist(path))
                })
        });
        if let Some(at) = notes.iter().position(|&id| Some(id) == shown) {
            notes[..=at].rotate_right(1);
        }
        let current = usize::from(shown.is_some());
        if notes.len() <= current {
            return;
        }
        let mut switcher = Switcher {
            selected: 0,
            first: 0,
            held: self.pointer.modifiers - ModifiersState::SHIFT,
            since: Instant::now(),
            notes,
        };
        switcher.select(if forward {
            current
        } else {
            switcher.notes.len() - 1
        });
        let hold = !switcher.held.is_empty();
        self.overlays.switcher = Some(switcher);
        if !hold {
            self.finish_switch();
        }
        self.request_redraw();
    }

    /// 打开选中的笔记；它正显示在另一个窗格里时转到那个窗格。
    pub(in crate::app) fn finish_switch(&mut self) {
        let Some(switcher) = self.overlays.switcher.take() else {
            return;
        };
        self.request_redraw();
        let id = switcher.notes[switcher.selected];
        if let Some(pane) = self.editor.panes.showing(id) {
            self.leave_area_page();
            self.focus_pane(pane);
            self.focus = Focus::Editor;
        } else if let Some(index) = self.editor.index_of(id) {
            self.show_document(index);
        }
    }

    pub(in crate::app) fn cancel_switch(&mut self) {
        if self.overlays.switcher.take().is_some() {
            self.request_redraw();
        }
    }

    /// 修饰键有变化时调用：按着的都松开后打开选中的笔记。
    pub(in crate::app) fn switcher_modifiers(&mut self) {
        let held = self.pointer.modifiers;
        if (self.overlays.switcher.as_ref()).is_some_and(|s| !held.intersects(s.held)) {
            self.finish_switch();
        }
    }

    /// 切换期间处理按键 `key`：`Tab` 和方向键移动，`Esc` 取消，回车打开；返回是否不再继续处理。
    pub(in crate::app) fn switcher_key(&mut self, key: &Key) -> bool {
        let shift = self.pointer.modifiers.shift_key();
        let Some(switcher) = &mut self.overlays.switcher else {
            return false;
        };
        match key {
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => switcher.step(true),
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => switcher.step(false),
            Key::Named(NamedKey::Escape) => self.cancel_switch(),
            Key::Named(NamedKey::Enter) => self.finish_switch(),
            Key::Named(NamedKey::Tab) => switcher.step(!shift),
            // 换过快捷键时照常查表，再次移动选中项。
            _ => return false,
        }
        self.request_redraw();
        true
    }

    /// 切换期间按下鼠标：点中一行时打开它，点在别处时取消。
    pub(in crate::app) fn switcher_mouse_down(&mut self, x: f32, y: f32) -> bool {
        if self.overlays.switcher.is_none() {
            return false;
        }
        if let Some(index) = self.switcher_row_at(x, y) {
            if let Some(switcher) = &mut self.overlays.switcher {
                switcher.selected = index;
            }
            self.finish_switch();
        } else {
            self.cancel_switch();
        }
        true
    }

    /// 切换期间移动鼠标：选中鼠标下的一行。
    pub(in crate::app) fn switcher_mouse_move(&mut self, x: f32, y: f32) -> bool {
        let row = self.switcher_row_at(x, y);
        let Some(switcher) = &mut self.overlays.switcher else {
            return false;
        };
        if let Some(index) = row
            && switcher.selected != index
        {
            switcher.selected = index;
            self.request_redraw();
        }
        true
    }

    fn switcher_row_at(&self, x: f32, y: f32) -> Option<usize> {
        let card = self.switcher_card()?;
        let switcher = self.overlays.switcher.as_ref()?;
        (switcher.visible()).find(|&i| self.switcher_row(card, i - switcher.first).contains(x, y))
    }

    /// 列表卡片的位置；还没到显示的时候为 `None`。
    pub(crate) fn switcher_card(&self) -> Option<Rect> {
        let switcher = self.overlays.switcher.as_ref()?;
        if switcher.since.elapsed() < REVEAL {
            return None;
        }
        let window = self.layout.window;
        let w = WIDTH.min(window.w - 48.0).max(0.0);
        let h = switcher.rows() as f32 * SWITCHER_ROW + 2.0 * PICKER_PAD;
        Some(Rect::new(
            ((window.w - w) / 2.0).round(),
            ((window.h - h) / 2.0).round().max(8.0),
            w,
            h,
        ))
    }

    /// 列表卡片 `card` 中从上往下第 `slot` 行。
    pub(crate) fn switcher_row(&self, card: Rect, slot: usize) -> Rect {
        let y = card.y + PICKER_PAD + slot as f32 * SWITCHER_ROW;
        Rect::new(card.x, y, card.w, SWITCHER_ROW)
    }

    /// 到了显示列表的时候重绘一次，返回还没到时的时刻。
    pub(in crate::app) fn switcher_tick(&mut self, now: Instant) -> Option<Instant> {
        let since = self.overlays.switcher.as_ref()?.since;
        let due = since + REVEAL;
        if now < due {
            return Some(due);
        }
        if now.duration_since(due) < REVEAL {
            self.request_redraw();
        }
        None
    }

    /// 第 `index` 篇笔记和 `among` 中的其他笔记同名时，用来区分它们的上级目录。
    pub(crate) fn note_folder(&self, id: DocumentId, among: &[DocumentId]) -> Option<String> {
        let doc = self.editor.document(id)?;
        let name = doc.name();
        let others: Vec<_> = (among.iter().filter(|&&other| other != id))
            .filter_map(|&other| self.editor.document(other))
            .filter(|other| other.name() == name)
            .filter_map(|other| other.path.as_deref())
            .collect();
        distinct_folder(doc.path.as_deref().filter(|_| !others.is_empty())?, &others)
    }
}

/// 返回同名文件 `path` 与 `others`（其他同名文件）区分用的上级目录。
///
/// 从上一级目录起，不足以区分时逐级向上添加，直到与每个同名文件都不同，如 `a/src` 与
/// `b/src`；无法区分时使用全部上级目录。
fn distinct_folder(path: &Path, others: &[&Path]) -> Option<String> {
    let parents = |p: &Path| -> Vec<String> {
        p.parent()
            .map(|d| d.iter().map(|c| c.to_string_lossy().into_owned()).collect())
            .unwrap_or_default()
    };
    let mine = parents(path);
    let theirs: Vec<_> = others.iter().map(|p| parents(p)).collect();
    let suffix = |dirs: &[String], k: usize| dirs[dirs.len().saturating_sub(k)..].join("/");
    let k = (1..=mine.len())
        .find(|&k| theirs.iter().all(|t| suffix(t, k) != suffix(&mine, k)))
        .unwrap_or(mine.len());
    let folder = suffix(&mine, k).trim_start_matches('/').to_owned();
    (!folder.is_empty()).then_some(folder)
}
