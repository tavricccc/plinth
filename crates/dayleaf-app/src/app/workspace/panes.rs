//! 编辑区的窗格：各窗格的位置、窗格之间的分隔线，前台窗格的切换，以及拆分、合并的命令。
//!
//! 前台窗格就是平常的编辑区：顶栏、编辑区的各个矩形都是它的。绘制、滚动其他窗格时临时把
//! 它换到前台（[`App::with_pane`]），完成后换回。

use dayleaf_editor::panes::{Axis, Node, PaneId};

use super::*;
use crate::app::Scrollbars;
use crate::app::editor::scrollbar::PANE_AREAS;
use crate::app::preview::PanePreview;

/// 分隔线的粗细（逻辑像素）。
pub(crate) const DIVIDER: f32 = 1.0;
/// 分隔线两侧各放宽的可拖动范围（逻辑像素，经验值）。
const GRIP: f32 = 3.0;
/// 拆分后每一侧的最小宽度或高度（逻辑像素，经验值）。
const PANE_MIN: f32 = 160.0;
/// 拖入文件时，鼠标离窗格边缘不足窗格宽或高的这一比例就拆分，否则在窗格里打开。
const DROP_EDGE: f32 = 0.25;

/// 一个窗格的位置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PaneRects {
    /// 窗格编号。
    pub id: PaneId,
    /// 整个窗格（含顶栏）。
    pub whole: Rect,
    /// 该窗格的顶栏。
    pub top_bar: Rect,
    /// 顶栏里放名字和按钮的一段：贴着卡片上沿的窗格避开侧栏按钮和窗口按钮。
    pub head: Rect,
    /// 编辑区。
    pub editor: Rect,
}

/// 窗格之间的一道分隔线。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Divider {
    /// 对应第几个拆分（按窗格树的前序遍历）。
    pub index: usize,
    /// 拆分的方向。
    pub axis: Axis,
    /// 画出的线。
    pub line: Rect,
    /// 被拆分的整块区域：拖动时按它换算比例。
    pub span: Rect,
}

/// 窗格在界面上的状态。
#[derive(Debug, Default)]
pub(crate) struct PaneUi {
    /// 各窗格的位置，按从左到右、从上到下的顺序；没有拆分时为空。
    pub rects: Vec<PaneRects>,
    /// 窗格之间的分隔线。
    pub dividers: Vec<Divider>,
    /// 拆分前的整个编辑区；没有拆分时为 `None`。
    pub card: Option<Rect>,
    /// 整张编辑区卡片（含顶栏那一行）。
    pub(crate) area: Rect,
    /// 鼠标所在的前台以外的窗格：`App::pointer` 的悬停按这个窗格判断。
    pub hover: Option<PaneId>,
    /// 前台暂时换成了别的窗格（见 [`App::with_pane`]）：名字画得淡一些，大纲按收起来排。
    pub behind: bool,
    /// 这一次从系统拖进来的文件拆出的窗格：同一次拖进来的其余文件也开在这里。
    pub dropped_into: Option<PaneId>,
    /// 前台以外各窗格的滚动条和预览。
    parked: Vec<ParkedPane>,
}

/// 不在前台的窗格在界面上的状态。
#[derive(Debug)]
struct ParkedPane {
    id: PaneId,
    /// 只用其中 [`PANE_AREAS`] 的部分。
    scrollbars: Scrollbars,
    preview: PanePreview,
}

impl ParkedPane {
    /// 刚拆出来、还没有画过的窗格。
    fn new(id: PaneId) -> Self {
        ParkedPane {
            id,
            scrollbars: Scrollbars::default(),
            preview: PanePreview::default(),
        }
    }
}

impl App {
    /// 按窗格树划分编辑区卡片，并把前台窗格的位置设为编辑区；没有拆分时什么也不改。
    pub(in crate::app) fn place_panes(&mut self) {
        self.panes.rects.clear();
        self.panes.dividers.clear();
        self.panes.card = None;
        let l = self.layout;
        let card = Rect::new(
            l.editor.x,
            l.top_bar.y,
            l.editor.w,
            l.editor.bottom() - l.top_bar.y,
        );
        self.panes.area = card;
        if !self.editor.panes.is_split() {
            return;
        }
        self.panes.card = Some(l.editor);
        let mut index = 0;
        let tree = self.editor.panes.tree.clone();
        self.place_node(&tree, card, &mut index);
        let focused = self.editor.panes.focused;
        if let Some(rects) = self.panes.rects.iter().find(|r| r.id == focused).copied() {
            self.use_pane_rects(rects);
        }
        // 其他窗格的文档同样显示着，尚未读取时在后台读取。
        let shown: Vec<DocumentId> = (self.editor.panes.others.iter())
            .filter_map(|p| p.doc)
            .collect();
        for doc in shown {
            if let Some(index) = self.editor.index_of(doc) {
                self.load_in_background(index);
            }
        }
    }

    fn place_node(&mut self, node: &Node, area: Rect, index: &mut usize) {
        match node {
            Node::Pane(id) => {
                let rects = self.pane_rects(*id, area);
                self.panes.rects.push(rects);
            }
            Node::Split {
                axis,
                share,
                first,
                second,
            } => {
                let at = *index;
                *index += 1;
                let (a, line, b) = split_area(area, *axis, *share);
                self.panes.dividers.push(Divider {
                    index: at,
                    axis: *axis,
                    line,
                    span: area,
                });
                self.place_node(first, a, index);
                self.place_node(second, b, index);
            }
        }
    }

    /// 窗格 `id` 占 `area` 时的顶栏和编辑区。
    fn pane_rects(&self, id: PaneId, area: Rect) -> PaneRects {
        let l = &self.layout;
        if area.y <= l.top_bar.y {
            // 贴着卡片上沿：用窗口顶栏的一段，避开左边的侧栏按钮和右边的窗口按钮。
            let top_bar = Rect::new(area.x, l.top_bar.y, area.w, l.top_bar.h);
            let x = (area.x + HEAD_INSET).max(l.head.x);
            let right = (area.right() - 8.0).min(l.head.right());
            let head = Rect::new(x, l.head.y, (right - x).max(0.0), l.head.h);
            let editor = Rect::new(area.x, l.editor.y, area.w, area.bottom() - l.editor.y);
            return PaneRects {
                id,
                whole: area,
                top_bar,
                head,
                editor,
            };
        }
        let top_bar = Rect::new(area.x, area.y, area.w, TOP_BAR);
        let head = Rect::new(
            area.x + HEAD_INSET,
            area.y,
            (area.w - HEAD_INSET - 8.0).max(0.0),
            TOP_BAR,
        );
        let editor = Rect::new(
            area.x,
            area.y + TOP_BAR,
            area.w,
            (area.h - TOP_BAR).max(0.0),
        );
        PaneRects {
            id,
            whole: area,
            top_bar,
            head,
            editor,
        }
    }

    /// 把编辑区的各个矩形设为窗格 `rects` 的。
    fn use_pane_rects(&mut self, rects: PaneRects) {
        let gutter = self.gutter_width();
        let l = &mut self.layout;
        l.top_bar = rects.top_bar;
        l.head = rects.head;
        l.editor = rects.editor;
        l.gutter = Rect::new(rects.editor.x, rects.editor.y, gutter, rects.editor.h);
        l.text = Rect::new(
            l.gutter.right(),
            rects.editor.y,
            (rects.editor.w - gutter).max(0.0),
            rects.editor.h,
        );
        if l.search.h > 0.0 {
            l.search.w = l.search.w.min(rects.editor.w - 48.0).max(0.0);
            l.search.x = rects.editor.right() - SCROLLBAR_HIT - 8.0 - l.search.w;
            l.search.y = rects.editor.y + 8.0;
        }
    }

    /// 把窗格 `pane` 换到前台：文档和它的视图状态，以及滚动条和预览一起换。
    pub(in crate::app) fn switch_pane(&mut self, pane: PaneId) -> bool {
        let old = self.editor.panes.focused;
        if pane == old {
            return false;
        }
        self.settle_editor_glide();
        if !self.editor.focus_pane(pane) {
            return false;
        }
        // 前台的滚动条和预览与窗格 `pane` 收着的直接交换，交换下来的收给 `old`。
        let at = self.panes.parked.iter().position(|p| p.id == pane);
        let mut parked = match at {
            Some(at) => self.panes.parked.remove(at),
            None => ParkedPane::new(pane),
        };
        self.exchange_pane_ui(&mut parked);
        parked.id = old;
        self.panes.parked.push(parked);
        self.forget_closed_panes();
        true
    }

    /// 前台的滚动条和预览与 `parked` 交换。
    fn exchange_pane_ui(&mut self, parked: &mut ParkedPane) {
        (self.scroll.bars).exchange(&mut parked.scrollbars, &PANE_AREAS);
        self.preview.exchange(&mut parked.preview);
    }

    /// 把前台窗格的滚动条和预览收给窗格 `id`，前台换上空白的。
    fn park_pane_ui(&mut self, id: PaneId) {
        let mut parked = ParkedPane::new(id);
        self.exchange_pane_ui(&mut parked);
        self.panes.parked.retain(|p| p.id != id);
        self.panes.parked.push(parked);
    }

    /// 前台换上窗格 `id` 收着的滚动条和预览；没有收着时换上空白的。
    fn unpark_pane_ui(&mut self, id: PaneId) {
        let at = self.panes.parked.iter().position(|p| p.id == id);
        let mut parked = match at {
            Some(at) => self.panes.parked.remove(at),
            None => ParkedPane::new(id),
        };
        self.exchange_pane_ui(&mut parked);
    }

    /// 前台以外的各窗格收着的预览状态。
    pub(crate) fn parked_previews(&self) -> impl Iterator<Item = &PanePreview> {
        self.panes.parked.iter().map(|p| &p.preview)
    }

    /// 丢掉已经合并掉的窗格收着的滚动条和预览。
    pub(in crate::app) fn forget_closed_panes(&mut self) {
        let alive = self.editor.panes.tree.panes();
        self.panes.parked.retain(|p| alive.contains(&p.id));
    }

    /// 把前台换成窗格 `pane`（点击、快捷键）：换完重新排版，焦点回到编辑区。
    pub(in crate::app) fn focus_pane(&mut self, pane: PaneId) {
        if self.switch_pane(pane) {
            self.editor.touch_active();
            self.focus = Focus::Editor;
            self.relayout();
            self.request_redraw();
        }
    }

    /// 临时把窗格 `pane` 换到前台、编辑区换成它的位置，运行 `f`，再换回原来的前台窗格。
    pub(crate) fn with_pane<T>(&mut self, pane: PaneId, f: impl FnOnce(&mut App) -> T) -> T {
        let back = self.editor.panes.focused;
        let rects = self.panes.rects.iter().find(|r| r.id == pane).copied();
        // 前台窗格的平滑滚动留到换回来以后接着走。
        let glide = self.scroll.glide.take();
        let switched = rects.is_some() && self.switch_pane(pane);
        let Some(rects) = rects.filter(|_| switched) else {
            self.scroll.glide = glide;
            return f(self);
        };
        let saved = self.layout;
        let behind = std::mem::replace(&mut self.panes.behind, true);
        self.use_pane_rects(rects);
        self.place_editor_parts();
        self.sync_wrap();
        let result = f(self);
        self.switch_pane(back);
        self.panes.behind = behind;
        self.layout = saved;
        self.sync_wrap();
        self.scroll.glide = glide;
        result
    }

    /// 依次画各窗格：先画前台以外的，最后画前台的。
    ///
    /// 悬停和按住拖动的效果只给鼠标所在的窗格：画其他窗格时按它自己的位置重新判断悬停，不画
    /// 光标；鼠标在其他窗格上时前台窗格不显示悬停。顶栏右端按钮的出现、消失属于前台窗格，
    /// 其他窗格的直接显示或不显示。
    pub(crate) fn draw_panes(&mut self, mut draw: impl FnMut(&mut App, bool)) {
        let (focus, hover) = (self.focus, self.pointer.hover);
        let drag = std::mem::replace(&mut self.pointer.drag, Drag::None);
        let (x, y) = self.pointer.mouse;
        let mut elsewhere = false;
        let fx = &mut self.motion.module_fx;
        let buttons = (
            std::mem::take(&mut fx.preview),
            std::mem::take(&mut fx.browser),
            fx.preview_mode.take(),
        );
        let under = self.background_pane_at(x, y);
        for pane in self.background_panes() {
            self.focus = Focus::Tree;
            let inside = under == Some(pane);
            self.with_pane(pane, |app| {
                elsewhere |= inside;
                app.pointer.hover = if inside {
                    app.hover_at(x, y)
                } else {
                    Hover::None
                };
                app.advance_previews();
                draw(app, false);
            });
        }
        let fx = &mut self.motion.module_fx;
        (fx.preview, fx.browser, fx.preview_mode) = buttons;
        self.focus = focus;
        self.pointer.drag = drag;
        self.pointer.hover = if elsewhere { Hover::None } else { hover };
        if self.editor.panes.is_split() {
            self.advance_previews();
        }
        draw(self, true);
        self.pointer.hover = hover;
    }

    /// 鼠标在 `(x, y)` 时悬停的东西。在其他窗格上时按那个窗格判断，并记下是哪个窗格
    /// （[`PaneUi::hover`]）；Markdown 预览里代码块的悬停也记在那个窗格。
    pub(in crate::app) fn hover_here(&mut self, x: f32, y: f32) -> Hover {
        if self.link_tooltip_at(x, y).is_some() {
            // The card can extend across a pane divider. Keep the link's pane, not the pointer's.
            return self.pointer.hover;
        }
        let pane = self.background_pane_at(x, y);
        self.panes.hover = pane;
        let here = move |app: &mut App| {
            app.track_code_hover(x, y);
            app.hover_at(x, y)
        };
        match pane {
            Some(pane) => self.with_pane(pane, here),
            None => here(self),
        }
    }

    /// 按鼠标当前的位置重新判断悬停（见 [`Self::hover_here`]）。
    pub(in crate::app) fn refresh_pointer_hover(&mut self) {
        let (x, y) = self.pointer.mouse;
        let hover = self.hover_here(x, y);
        self.set_hover(hover);
    }

    /// 在鼠标所在的窗格里运行 `f`：鼠标在其他窗格上时临时把它换到前台。
    pub(crate) fn in_hovered_pane<T>(&mut self, f: impl FnOnce(&mut App) -> T) -> T {
        let (x, y) = self.pointer.mouse;
        match self.panes.hover.filter(|p| {
            self.link_tooltip_at(x, y).is_some() || self.background_pane_at(x, y) == Some(*p)
        }) {
            Some(pane) => self.with_pane(pane, f),
            None => f(self),
        }
    }

    /// 前台以外的窗格，按从左到右、从上到下的顺序。
    pub(crate) fn background_panes(&self) -> Vec<PaneId> {
        let focused = self.editor.panes.focused;
        (self.panes.rects.iter())
            .map(|r| r.id)
            .filter(|id| *id != focused)
            .collect()
    }

    /// `(x, y)` 是否被浮在窗格上面的提示框、菜单、对话框、设置或 `Ctrl+P` 面板盖住：盖住时点击、
    /// 滚动和悬停都交给它们。
    pub(in crate::app) fn overlay_covers(&self, x: f32, y: f32) -> bool {
        self.overlays.alert.is_some()
            || self.popup().is_some()
            || self.overlays.form_dialog.is_some()
            || self.settings.open
            || self.overlays.switcher.is_some()
            || (self.overlays.picker.open && self.layout.picker.contains(x, y))
    }

    /// `(x, y)` 所在的前台以外的窗格；被浮层或窗口级顶栏按钮盖住时为 `None`。
    pub(in crate::app) fn background_pane_at(&self, x: f32, y: f32) -> Option<PaneId> {
        if self.overlay_covers(x, y) {
            return None;
        }
        let l = &self.layout;
        if l.doc_actions.contains(x, y)
            || l.controls.contains(x, y)
            || (self.sidebar_button_shown() && l.sidebar_button.contains(x, y))
            || l.app_menu_button.contains(x, y)
        {
            return None;
        }
        let focused = self.editor.panes.focused;
        (self.panes.rects.iter())
            .find(|r| r.id != focused && r.whole.contains(x, y))
            .map(|r| r.id)
    }

    /// 各窗格的位置；没有拆分时是占满编辑区的唯一一个。
    fn pane_areas(&self) -> Vec<PaneRects> {
        if !self.panes.rects.is_empty() {
            return self.panes.rects.clone();
        }
        vec![self.pane_rects(self.editor.panes.focused, self.panes.area)]
    }

    /// 在 `(x, y)` 处放下文件时落到哪个窗格，以及贴近它的哪条边（拆分的方向，`before`
    /// 为真时新窗格在前）；落在顶栏那一行或窗格中部时没有边。
    pub(in crate::app) fn pane_drop_at(
        &self,
        (x, y): (f32, f32),
    ) -> Option<(PaneRects, Option<(Axis, bool)>)> {
        let pane = (self.pane_areas().into_iter()).find(|r| r.whole.contains(x, y))?;
        let body = pane.editor;
        if y < body.y {
            return Some((pane, None));
        }
        let rx = (x - body.x) / body.w.max(1.0);
        let ry = (y - body.y) / body.h.max(1.0);
        let edges = [
            (rx, Axis::Row, true),
            (1.0 - rx, Axis::Row, false),
            (ry, Axis::Column, true),
            (1.0 - ry, Axis::Column, false),
        ];
        let (near, axis, before) = (edges.into_iter())
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((1.0, Axis::Row, false));
        Some((pane, (near < DROP_EDGE).then_some((axis, before))))
    }

    /// 放下时标出的区域：窗格 `pane` 整个（含顶栏那一行），拆分时是新窗格那一半。
    pub(crate) fn drop_area(&self, pane: PaneId, edge: Option<(Axis, bool)>) -> Option<Rect> {
        let area = (self.pane_areas().into_iter())
            .find(|r| r.id == pane)?
            .whole;
        let half = |n: f32| (n / 2.0).round();
        Some(match edge {
            None => area,
            Some((Axis::Row, true)) => Rect::new(area.x, area.y, half(area.w), area.h),
            Some((Axis::Row, false)) => {
                Rect::new(area.right() - half(area.w), area.y, half(area.w), area.h)
            }
            Some((Axis::Column, true)) => Rect::new(area.x, area.y, area.w, half(area.h)),
            Some((Axis::Column, false)) => {
                Rect::new(area.x, area.bottom() - half(area.h), area.w, half(area.h))
            }
        })
    }

    /// 把窗格 `pane` 按 `axis` 拆开，在新窗格（`before` 为真时在前）里打开文件 `path`；原窗格
    /// 仍显示原来的文档。同一次从系统拖进来的几个文件开在同一个新窗格里。
    pub(in crate::app) fn open_in_split(
        &mut self,
        path: &std::path::Path,
        pane: PaneId,
        (axis, before): (Axis, bool),
    ) {
        if let Some(into) = self
            .panes
            .dropped_into
            .filter(|p| self.panes.rects.iter().any(|r| r.id == *p))
        {
            self.focus_pane(into);
            self.open_path(path);
            return;
        }
        self.focus_pane(pane);
        // 主页没有文档可留在原窗格：直接在这里打开。
        let Some(doc) = self.editor.active().map(|d| d.id) else {
            self.open_path(path);
            return;
        };
        self.settle_editor_glide();
        if self.editor.split_with(axis, before, doc, pane).is_none() {
            return;
        }
        self.park_pane_ui(pane);
        self.panes.dropped_into = Some(self.editor.panes.focused);
        self.open_path(path);
        self.advance_previews();
    }

    /// `(x, y)` 所在的窗格分隔线（可拖动的范围比线宽一些）。
    pub(in crate::app) fn pane_divider_at(&self, x: f32, y: f32) -> Option<usize> {
        (self.panes.dividers.iter())
            .find(|d| grip(d).contains(x, y))
            .map(|d| d.index)
    }

    /// 正被悬停或拖动的窗格分隔线。
    pub(crate) fn active_pane_divider(&self) -> Option<usize> {
        match (self.pointer.hover, &self.pointer.drag) {
            (_, Drag::PaneDivider { index }) => Some(*index),
            (Hover::PaneDivider(index), _) => Some(index),
            _ => None,
        }
    }

    /// 正被悬停或拖动的窗格分隔线的方向。
    pub(in crate::app) fn pane_divider_axis(&self) -> Option<Axis> {
        let index = self.active_pane_divider()?;
        (self.panes.dividers.iter())
            .find(|d| d.index == index)
            .map(|d| d.axis)
    }

    /// 拖动第 `index` 个拆分的分隔线到 `(x, y)`：两侧都至少留 [`PANE_MIN`]。
    pub(in crate::app) fn drag_pane_divider(&mut self, index: usize, (x, y): (f32, f32)) {
        let Some(divider) = self
            .panes
            .dividers
            .iter()
            .find(|d| d.index == index)
            .copied()
        else {
            return;
        };
        let span = divider.span;
        let (start, size, at) = match divider.axis {
            Axis::Row => (span.x, span.w, x),
            Axis::Column => (span.y, span.h, y),
        };
        if size < PANE_MIN * 2.0 {
            return;
        }
        let share = ((at - start).clamp(PANE_MIN, size - PANE_MIN)) / size;
        if let Some(slot) = self.editor.panes.tree.share_mut(index) {
            *slot = share;
        }
        self.relayout();
        self.request_redraw();
    }

    /// 双击分隔线：两侧恢复各占一半。
    pub(in crate::app) fn reset_pane_divider(&mut self, index: usize) {
        if let Some(slot) = self.editor.panes.tree.share_mut(index) {
            *slot = 0.5;
        }
        self.relayout();
        self.request_redraw();
    }

    /// 向右（`Axis::Row`）或向下拆分前台窗格，新窗格显示同一个文档。
    pub(in crate::app) fn split_editor(&mut self, axis: Axis) {
        let old = self.editor.panes.focused;
        self.settle_editor_glide();
        if self.editor.split(axis).is_none() {
            return;
        }
        // 编辑器已经把新窗格换到前台；滚动条和预览跟着换。
        self.park_pane_ui(old);
        self.focus = Focus::Editor;
        self.relayout();
        self.advance_previews();
        self.request_redraw();
    }

    /// 只留下前台窗格，其他窗格的文档留在后台。
    pub(in crate::app) fn unsplit_editor(&mut self) {
        if !self.editor.panes.is_split() {
            return;
        }
        self.settle_editor_glide();
        self.editor.unsplit();
        self.panes.parked.clear();
        self.relayout();
        self.request_redraw();
    }

    /// 前台换成下一个（`forward`）或上一个窗格，到头时回到另一端。
    pub(in crate::app) fn cycle_pane(&mut self, forward: bool) {
        let order = self.editor.panes.tree.panes();
        let Some(at) = order.iter().position(|p| *p == self.editor.panes.focused) else {
            return;
        };
        let n = order.len();
        if n < 2 {
            return;
        }
        let next = if forward {
            (at + 1) % n
        } else {
            (at + n - 1) % n
        };
        self.focus_pane(order[next]);
    }

    /// 去掉前台窗格，它的文档留在后台；没有拆分时返回 `false`。
    pub(in crate::app) fn close_split_pane(&mut self) -> bool {
        self.settle_editor_glide();
        let gone = self.editor.panes.focused;
        if !self.editor.close_pane(gone) {
            return false;
        }
        self.follow_panes(gone);
        self.focus = Focus::Editor;
        self.editor.touch_active();
        self.request_redraw();
        true
    }

    /// 编辑器去掉窗格以后，滚动条和预览跟着换：`front` 是去掉以前的前台窗格。
    pub(in crate::app) fn follow_panes(&mut self, front: PaneId) {
        let focused = self.editor.panes.focused;
        if focused != front {
            self.unpark_pane_ui(focused);
        }
        self.forget_closed_panes();
        self.relayout();
    }
}

impl App {
    /// 现场中记的窗格；`slots` 是各文档在现场中的序号。没有拆分时为 `None`。
    pub(in crate::app) fn session_panes(
        &self,
        slots: &[(dayleaf_editor::DocumentId, usize)],
    ) -> Option<dayleaf_config::SessionPanes> {
        if !self.editor.panes.is_split() {
            return None;
        }
        let order = self.editor.panes.tree.panes();
        let slot = |id| slots.iter().find(|(doc, _)| *doc == id).map(|&(_, at)| at);
        let panes = (order.iter())
            .map(|&pane| {
                let active = self.editor.pane_doc(pane).and_then(slot);
                dayleaf_config::SessionPane {
                    tabs: active.into_iter().collect(),
                    active,
                }
            })
            .collect();
        let focused = order.iter().position(|p| *p == self.editor.panes.focused)?;
        Some(dayleaf_config::SessionPanes {
            tree: session_node(&self.editor.panes.tree, &order),
            panes,
            focused,
        })
    }
}

/// 把窗格树换成现场中的写法，叶子是窗格在 `order` 中的序号。
fn session_node(node: &Node, order: &[PaneId]) -> dayleaf_config::PaneNode {
    match node {
        Node::Pane(id) => {
            dayleaf_config::PaneNode::Pane(order.iter().position(|p| p == id).unwrap_or(0))
        }
        Node::Split {
            axis,
            share,
            first,
            second,
        } => dayleaf_config::PaneNode::Split {
            column: *axis == Axis::Column,
            share: *share,
            first: Box::new(session_node(first, order)),
            second: Box::new(session_node(second, order)),
        },
    }
}

/// 把现场中的窗格排列换成窗格树，叶子 `i` 成为窗格 `PaneId(i)`。
pub(crate) fn pane_tree(node: &dayleaf_config::PaneNode) -> Node {
    match node {
        dayleaf_config::PaneNode::Pane(at) => Node::Pane(PaneId(*at as u32)),
        dayleaf_config::PaneNode::Split {
            column,
            share,
            first,
            second,
        } => Node::Split {
            axis: if *column { Axis::Column } else { Axis::Row },
            share: *share,
            first: Box::new(pane_tree(first)),
            second: Box::new(pane_tree(second)),
        },
    }
}

/// 把 `area` 按 `axis` 和 `share` 分成两半，返回前一半、分隔线和后一半。
fn split_area(area: Rect, axis: Axis, share: f32) -> (Rect, Rect, Rect) {
    match axis {
        Axis::Row => {
            let first = (area.w * share).round().clamp(0.0, area.w);
            let a = Rect::new(area.x, area.y, first, area.h);
            let line = Rect::new(area.x + first, area.y, DIVIDER, area.h);
            let rest = (area.w - first - DIVIDER).max(0.0);
            let b = Rect::new(line.right(), area.y, rest, area.h);
            (a, line, b)
        }
        Axis::Column => {
            let first = (area.h * share).round().clamp(0.0, area.h);
            let a = Rect::new(area.x, area.y, area.w, first);
            let line = Rect::new(area.x, area.y + first, area.w, DIVIDER);
            let rest = (area.h - first - DIVIDER).max(0.0);
            let b = Rect::new(area.x, line.bottom(), area.w, rest);
            (a, line, b)
        }
    }
}

/// 分隔线可以拖动的范围。
fn grip(divider: &Divider) -> Rect {
    let line = divider.line;
    match divider.axis {
        Axis::Row => Rect::new(line.x - GRIP, line.y, line.w + 2.0 * GRIP, line.h),
        Axis::Column => Rect::new(line.x, line.y - GRIP, line.w, line.h + 2.0 * GRIP),
    }
}
