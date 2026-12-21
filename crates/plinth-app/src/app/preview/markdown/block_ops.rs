//! 实时 Markdown 左侧块级手柄、块级选区、原子拖拽重排与边缘框选交互。

use std::ops::Range;
use std::path::{Path, PathBuf};

use plinth_core::{Change, EditKind, Selection, Transaction};
use plinth_editor::DocumentId;
use plinth_preview::markdown::blocks::{self, BlockUnit, BlockUnitKind, DropTarget, ListMarker};
use plinth_render::Rect;
use plinth_richtext::EditPlan;
use web_time::{Duration, Instant};

use crate::app::{App, Drag, Focus};

const DRAG_THRESHOLD: f32 = 4.0;
/// 鼠标首次进入左侧拖拽区后等待该时长再显示句柄并切换抓取光标，避免扫过或快速点击正文时误触。
pub(crate) const HANDLE_HOVER_DELAY: Duration = Duration::from_millis(90);

/// 当前帧排版出来的单个可操作块或列表项命中框与手柄位置。
#[derive(Clone, Debug)]
pub(crate) struct BlockHit {
    pub(crate) unit: BlockUnit,
    pub(crate) rect: Rect,
    pub(crate) handle: Rect,
    pub(crate) bar_x: f32,
}

/// 临时块级选区（点击/Shift-点击手柄或边缘框选产生；输入或点正文即消散）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlockSelection {
    pub(crate) doc: DocumentId,
    pub(crate) revision: u64,
    pub(crate) anchor: Range<usize>,
    pub(crate) ranges: Vec<Range<usize>>,
}

impl BlockSelection {
    pub(crate) fn matches(&self, doc: DocumentId, revision: u64) -> bool {
        self.doc == doc && self.revision == revision && !self.ranges.is_empty()
    }

    pub(crate) fn contains(&self, range: &Range<usize>) -> bool {
        self.ranges.iter().any(|r| r == range)
    }
}

/// 块拖拽期间计算出的实时插入线位置与结构上下文。
#[derive(Clone, Debug)]
pub(crate) struct DropSlot {
    pub(crate) target: DropTarget,
    pub(crate) line_y: f32,
    pub(crate) indent_depth: usize,
}

/// 正在拖动左侧块级手柄的状态。
#[derive(Clone, Debug)]
pub(crate) struct BlockDrag {
    pub(crate) doc: DocumentId,
    pub(crate) revision: u64,
    pub(crate) ranges: Vec<Range<usize>>,
    pub(crate) start: (f32, f32),
    pub(crate) current: (f32, f32),
    pub(crate) dragging: bool,
    pub(crate) drop: Option<DropSlot>,
    pub(crate) clicked_unit: BlockUnit,
}

/// 在正文左右空白边缘拖拽框选多块时的状态。
#[derive(Clone, Debug)]
pub(crate) struct MarginMarquee {
    pub(crate) doc: DocumentId,
    pub(crate) revision: u64,
    pub(crate) start: (f32, f32),
    pub(crate) current: (f32, f32),
    pub(crate) start_doc_y: f32,
    pub(crate) current_doc_y: f32,
    pub(crate) active: bool,
}

impl MarginMarquee {
    pub(crate) fn rect(&self, origin_y: f32) -> Rect {
        let x0 = self.start.0.min(self.current.0);
        let x1 = self.start.0.max(self.current.0);
        let sy = origin_y + self.start_doc_y;
        let cy = origin_y + self.current_doc_y;
        let y0 = sy.min(cy);
        let y1 = sy.max(cy);
        Rect::new(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
    }
}

/// Floating block-selection action bar buttons (`docs/windows-redesign-plan.md` §4.4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockBarAction {
    Style,
    TurnIntoNote,
    MoveTo,
    More,
    Delete,
}

/// Active popover opened from the floating block-selection action bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockBarPopover {
    Style,
    MoveTo,
    More,
}

/// Block style conversion targets offered by the Style popover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockStyleKind {
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
    BulletList,
    OrderedList,
    TaskList,
    Quote,
    CodeBlock,
}

impl BlockStyleKind {
    pub(crate) const ALL: [Self; 9] = [
        Self::Paragraph,
        Self::Heading1,
        Self::Heading2,
        Self::Heading3,
        Self::BulletList,
        Self::OrderedList,
        Self::TaskList,
        Self::Quote,
        Self::CodeBlock,
    ];

    pub(crate) const fn label_zh_tw(self) -> &'static str {
        match self {
            Self::Paragraph => "正文",
            Self::Heading1 => "標題 1",
            Self::Heading2 => "標題 2",
            Self::Heading3 => "標題 3",
            Self::BulletList => "項目符號",
            Self::OrderedList => "編號清單",
            Self::TaskList => "待辦清單",
            Self::Quote => "引言",
            Self::CodeBlock => "程式碼區塊",
        }
    }
}

/// Actions inside the block bar's "操作" (More) popover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockMoreAction {
    Copy,
    Cut,
    Duplicate,
}

impl BlockMoreAction {
    pub(crate) const ALL: [Self; 3] = [Self::Copy, Self::Cut, Self::Duplicate];

    pub(crate) const fn label_zh_tw(self) -> &'static str {
        match self {
            Self::Copy => "拷貝",
            Self::Cut => "剪下",
            Self::Duplicate => "重複一份",
        }
    }
}

/// Interactive hitboxes and popover state for the floating block action bar.
#[derive(Default)]
pub(crate) struct BlockBarState {
    pub(crate) rect: Rect,
    pub(crate) tiles: Vec<(Rect, BlockBarAction)>,
    pub(crate) done_btn: Rect,
    pub(crate) popover: Option<BlockBarPopover>,
    pub(crate) popover_rect: Rect,
    pub(crate) style_items: Vec<(Rect, BlockStyleKind)>,
    pub(crate) more_items: Vec<(Rect, BlockMoreAction)>,
    pub(crate) move_targets: Vec<(Rect, PathBuf)>,
}

impl BlockBarState {
    pub(crate) fn clear_hits(&mut self) {
        self.rect = Rect::default();
        self.tiles.clear();
        self.done_btn = Rect::default();
        self.popover_rect = Rect::default();
        self.style_items.clear();
        self.more_items.clear();
        self.move_targets.clear();
    }
}

/// 挂载在 [`super::MarkdownPreview`] 上的块交互状态。
#[derive(Default)]
pub(crate) struct BlockUiState {
    pub(crate) hits: Vec<BlockHit>,
    pub(crate) body_x: Option<(f32, f32)>,
    pub(crate) hover_unit: Option<Range<usize>>,
    pub(crate) hover_on_handle: bool,
    pub(crate) hover_since: Option<Instant>,
    pub(crate) hover_shown: bool,
    pub(crate) selection: Option<BlockSelection>,
    pub(crate) drag: Option<BlockDrag>,
    pub(crate) marquee: Option<MarginMarquee>,
    pub(crate) fx: super::block_drag_fx::BlockDragFx,
    pub(crate) bar: BlockBarState,
}

impl BlockUiState {
    pub(crate) fn clear(&mut self) {
        self.hits.clear();
        self.body_x = None;
        self.hover_unit = None;
        self.hover_on_handle = false;
        self.hover_since = None;
        self.hover_shown = false;
        self.selection = None;
        self.drag = None;
        self.marquee = None;
        self.fx.clear();
        self.bar.popover = None;
        self.bar.clear_hits();
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selection = None;
        self.bar.popover = None;
    }

    pub(crate) fn handle_hover_ready(&self) -> bool {
        self.hover_on_handle
            && (self.hover_shown
                || self
                    .hover_since
                    .is_some_and(|since| since.elapsed() >= HANDLE_HOVER_DELAY))
    }

    pub(crate) fn handle_hover_due(&self, now: Instant) -> Option<Instant> {
        if !self.hover_on_handle || self.hover_shown {
            return None;
        }
        let due = self.hover_since? + HANDLE_HOVER_DELAY;
        (due > now).then_some(due)
    }

    pub(crate) fn promote_handle_hover(&mut self, now: Instant) -> bool {
        if !self.hover_on_handle || self.hover_shown {
            return false;
        }
        if self
            .hover_since
            .is_some_and(|since| now >= since + HANDLE_HOVER_DELAY)
        {
            self.hover_shown = true;
            true
        } else {
            false
        }
    }
}

impl App {
    /// 当前与活动文档及版本号匹配的临时块选区。
    pub(crate) fn active_block_selection(&self) -> Option<BlockSelection> {
        let doc = self.editor.active()?;
        let sel = self.preview.markdown.blocks.selection.as_ref()?;
        sel.matches(doc.id, doc.revision).then(|| sel.clone())
    }

    /// 命中左侧块拖拽条热区时返回 `blocks.hits` 下标。
    pub(crate) fn block_handle_at(&self, x: f32, y: f32) -> Option<usize> {
        if !self.markdown_live()
            || !self.preview.markdown.area.contains(x, y)
            || !self.preview.markdown.blocks.handle_hover_ready()
        {
            return None;
        }
        self.preview
            .markdown
            .blocks
            .hits
            .iter()
            .enumerate()
            .filter(|(_, hit)| hit.handle.contains(x, y))
            .min_by(|(_, a), (_, b)| {
                let da = (a.handle.y + a.handle.h * 0.5 - y).abs();
                let db = (b.handle.y + b.handle.h * 0.5 - y).abs();
                b.unit
                    .list_depth
                    .cmp(&a.unit.list_depth)
                    .then_with(|| a.rect.h.total_cmp(&b.rect.h))
                    .then_with(|| da.total_cmp(&db))
            })
            .map(|(i, _)| i)
    }

    /// 鼠标在实时预览内移动时更新左侧块手柄悬停状态（仅悬停到左侧拖拽条区域时激活）。
    pub(crate) fn update_block_hover(&mut self, x: f32, y: f32) {
        if !self.markdown_live()
            || !self.preview.markdown.area.contains(x, y)
            || self.overlays.context_menu.is_some()
            || self.overlays.picker.open
            || self.hits.suggest_card.is_some_and(|c| c.contains(x, y))
        {
            let changed = self.preview.markdown.blocks.hover_unit.take().is_some()
                || self.preview.markdown.blocks.hover_on_handle;
            self.preview.markdown.blocks.hover_on_handle = false;
            self.preview.markdown.blocks.hover_since = None;
            self.preview.markdown.blocks.hover_shown = false;
            if changed {
                self.request_redraw();
            }
            return;
        }
        let direct_handle = self
            .preview
            .markdown
            .blocks
            .hits
            .iter()
            .filter(|h| h.handle.contains(x, y))
            .min_by(|a, b| {
                let da = (a.handle.y + a.handle.h * 0.5 - y).abs();
                let db = (b.handle.y + b.handle.h * 0.5 - y).abs();
                b.unit
                    .list_depth
                    .cmp(&a.unit.list_depth)
                    .then_with(|| a.rect.h.total_cmp(&b.rect.h))
                    .then_with(|| da.total_cmp(&db))
            });
        let (next_unit, on_handle) = if let Some(hit) = direct_handle {
            (Some(hit.unit.range.clone()), true)
        } else {
            (None, false)
        };
        let state = &mut self.preview.markdown.blocks;
        let unit_changed = state.hover_unit != next_unit || state.hover_on_handle != on_handle;
        let was_on_handle = state.hover_on_handle;
        state.hover_unit = next_unit;
        state.hover_on_handle = on_handle;
        if on_handle {
            if !was_on_handle {
                if state.fx.any_handle_visible() {
                    state.hover_shown = true;
                    state.hover_since = Some(Instant::now() - HANDLE_HOVER_DELAY);
                } else {
                    state.hover_shown = false;
                    state.hover_since = Some(Instant::now());
                }
            }
        } else {
            state.hover_since = None;
            state.hover_shown = false;
        }
        if unit_changed && (state.hover_shown || state.fx.animating()) {
            self.request_redraw();
        }
    }

    /// 左侧块手柄悬停延迟计时：未到期时返回下次唤醒时间，到期时激活句柄并刷新光标与重绘。
    pub(in crate::app) fn block_handle_hover_tick(&mut self, now: Instant) -> Option<Instant> {
        if let Some(due) = self.preview.markdown.blocks.handle_hover_due(now) {
            return Some(due);
        }
        if self.preview.markdown.blocks.promote_handle_hover(now) {
            self.refresh_pointer_hover();
            self.update_cursor_icon();
            self.request_redraw();
        }
        None
    }

    /// 左键按下块手柄：进入 `Drag::BlockHandle` 准备状态（短按选中，拖过 4px 重排）。
    pub(in crate::app) fn start_block_handle_press(
        &mut self,
        hit_idx: usize,
        start: (f32, f32),
    ) -> bool {
        if !self.markdown_live() {
            return false;
        }
        let Some(hit) = self.preview.markdown.blocks.hits.get(hit_idx).cloned() else {
            return false;
        };
        let Some(doc) = self.editor.active() else {
            return false;
        };
        let (doc_id, rev) = (doc.id, doc.revision);
        let ranges = if let Some(sel) = self.active_block_selection()
            && sel.contains(&hit.unit.range)
        {
            sel.ranges
        } else {
            vec![hit.unit.range.clone()]
        };
        self.clear_markdown_trigger();
        self.preview.markdown.session.overlays.activate(
            plinth_richtext::overlay::ActiveOverlay::BlockSelection(doc_id),
        );
        self.focus = Focus::Editor;
        self.preview.markdown.table_selection = None;
        self.preview.markdown.selection = None;
        self.preview.markdown.blocks.drag = Some(BlockDrag {
            doc: doc_id,
            revision: rev,
            ranges,
            start,
            current: start,
            dragging: false,
            drop: None,
            clicked_unit: hit.unit,
        });
        self.pointer.drag = Drag::BlockHandle;
        self.request_redraw();
        true
    }

    /// 拖动块手柄过程：超过 `4px` 后追踪最近的插入线槽位。
    pub(in crate::app) fn drag_block_handle(&mut self, x: f32, y: f32) {
        let Some(mut drag) = self.preview.markdown.blocks.drag.take() else {
            return;
        };
        drag.current = (x, y);
        if !drag.dragging && (x - drag.start.0).hypot(y - drag.start.1) > DRAG_THRESHOLD {
            drag.dragging = true;
        }
        if drag.dragging {
            self.scroll_markdown_while_dragging(y);
            let area = self.preview.markdown.area;
            let clamped_y = y.clamp(area.y, area.bottom());
            drag.current = (x, clamped_y);
            drag.drop = self.compute_drop_slot(&drag, x, clamped_y);
        }
        self.preview.markdown.blocks.drag = Some(drag);
        self.request_redraw();
    }

    /// 取消进行中的块手柄拖拽或空白边距框选（不修改文档内容）。
    pub(in crate::app) fn cancel_block_drag(&mut self) -> bool {
        let active = matches!(self.pointer.drag, Drag::BlockHandle | Drag::MarginMarquee)
            || self.preview.markdown.blocks.drag.is_some()
            || self.preview.markdown.blocks.marquee.is_some();
        if !active {
            return false;
        }
        self.preview.markdown.blocks.drag = None;
        self.preview.markdown.blocks.marquee = None;
        self.preview.markdown.blocks.fx.cancel_drag();
        self.pointer.drag = Drag::None;
        if self.active_block_selection().is_none()
            && matches!(
                self.preview.markdown.session.overlays.active,
                plinth_richtext::overlay::ActiveOverlay::BlockSelection(_)
            )
        {
            self.preview
                .markdown
                .session
                .dispatch(plinth_richtext::SessionInput::DismissOverlay);
        }
        self.refresh_pointer_hover();
        self.update_cursor_icon();
        self.request_redraw();
        true
    }

    fn compute_drop_slot(&self, drag: &BlockDrag, x: f32, y: f32) -> Option<DropSlot> {
        if !self
            .preview
            .markdown
            .area
            .inset(-24.0, -24.0)
            .contains(x, y)
        {
            return None;
        }
        let doc = self.editor.active()?;
        if doc.id != drag.doc || doc.revision != drag.revision {
            return None;
        }
        let rope = doc.text().rope()?;
        let source = rope.to_string();
        let hits = &self.preview.markdown.blocks.hits;
        if hits.is_empty() {
            return None;
        }

        let norm = blocks::normalize_ranges(&drag.ranges);
        if norm.is_empty() {
            return None;
        }

        let mut all_list_items = true;
        let mut common_list: Option<(usize, ListMarker)> = None;
        let mut mixed_list = false;
        for r in &norm {
            match hits
                .iter()
                .find(|h| h.unit.range == *r)
                .map(|h| h.unit.kind)
            {
                Some(BlockUnitKind::ListItem { indent, marker }) => {
                    if let Some((ci, cm)) = common_list {
                        if ci != indent || !same_marker_group(cm, marker) {
                            mixed_list = true;
                        }
                    } else {
                        common_list = Some((indent, marker));
                    }
                }
                _ => {
                    all_list_items = false;
                    break;
                }
            }
        }
        if norm.len() == 1
            && let BlockUnitKind::ListItem { indent, marker } = drag.clicked_unit.kind
        {
            all_list_items = true;
            common_list = Some((indent, marker));
            mixed_list = false;
        }
        let src_list_info = if all_list_items && !mixed_list {
            common_list
        } else {
            None
        };

        let contiguous = norm.windows(2).all(|w| {
            source
                .get(w[0].end..w[1].start)
                .is_some_and(|s| s.trim().is_empty())
        });

        // 光标直接悬停在正在拖拽的连续原块区域内部时，直接视作“放回原位”（不显示落点线）。
        if contiguous {
            let mut src_top = f32::INFINITY;
            let mut src_bottom = f32::NEG_INFINITY;
            for hit in hits {
                if norm
                    .iter()
                    .any(|r| hit.unit.range.start >= r.start && hit.unit.range.end <= r.end)
                {
                    src_top = src_top.min(hit.rect.y);
                    src_bottom = src_bottom.max(hit.rect.bottom());
                }
            }
            if src_top <= src_bottom && y >= src_top && y <= src_bottom {
                return None;
            }
        }

        // 所有候选边界（含原位/自身内部 no-op）统一参与最近距离竞争，选中 no-op 则取消落点线。
        let mut best: Option<(f32, bool, DropSlot)> = None;
        let mut consider = |dist: f32, target: DropTarget, line_y: f32, indent_depth: usize| {
            let noop = is_noop_target(
                &source,
                &norm,
                contiguous,
                all_list_items,
                src_list_info,
                &target,
            );
            let better = match &best {
                None => true,
                Some((best_dist, best_noop, _)) => {
                    if (dist - *best_dist).abs() <= 1.0 {
                        noop && !*best_noop
                    } else {
                        dist < *best_dist
                    }
                }
            };
            if better {
                best = Some((
                    dist,
                    noop,
                    DropSlot {
                        target,
                        line_y,
                        indent_depth,
                    },
                ));
            }
        };

        for hit in hits {
            // 拖拽顶层块（或混合多块）时，绝不落入列表上下文或嵌套子列表，以免标题等变成 `- ## 标题`。
            if !all_list_items && hit.unit.list_depth > 0 {
                continue;
            }
            let (list_ctx, depth) = if all_list_items {
                match hit.unit.kind {
                    BlockUnitKind::ListItem { indent, marker } => {
                        (Some((indent, marker)), hit.unit.list_depth)
                    }
                    BlockUnitKind::TopBlock => (None, 0),
                }
            } else {
                (None, 0)
            };
            consider(
                (y - hit.rect.y).abs(),
                DropTarget {
                    insert_at: hit.unit.range.start,
                    list_context: list_ctx,
                },
                hit.rect.y - 1.5,
                depth,
            );
            consider(
                (y - hit.rect.bottom()).abs(),
                DropTarget {
                    insert_at: hit.unit.range.end,
                    list_context: list_ctx,
                },
                hit.rect.bottom() + 1.5,
                depth,
            );
        }
        best.and_then(|(_, noop, slot)| (!noop).then_some(slot))
    }

    /// 松开鼠标完成块手柄操作：短按选中（含 Shift 范围扩展），拖动则提交原子重排。
    pub(in crate::app) fn finish_block_handle_drag(&mut self) {
        let Some(drag) = self.preview.markdown.blocks.drag.take() else {
            return;
        };
        if drag.dragging {
            let card_content_origin = self
                .preview
                .markdown
                .blocks
                .fx
                .card_rect
                .map(|r| (r.x + 8.0, r.y + 6.0));
            if let Some(slot) = drag.drop {
                if let Some(moved_byte) = self.apply_block_move(&drag.ranges, &slot.target, false)
                    && let Some(origin) = card_content_origin
                    && self.animations_on()
                    && let Some((doc_id, rev)) = self.editor.active().map(|d| (d.id, d.revision))
                {
                    self.preview.markdown.blocks.fx.start_drop_glide(
                        doc_id,
                        rev,
                        moved_byte,
                        drag.ranges.len(),
                        origin,
                    );
                } else {
                    self.preview.markdown.blocks.fx.cancel_drag();
                }
            } else {
                self.preview.markdown.blocks.fx.cancel_drag();
            }
            self.request_redraw();
            return;
        }

        // 短按（未超出拖拽阈值）：二次点击已单独选中的块时取消选中，否则选中或 Shift 扩展临时块选区。
        let shift = self.pointer.modifiers.shift_key();
        let clicked = drag.clicked_unit.range.clone();
        if !shift
            && self.active_block_selection().is_some_and(|prev| {
                prev.doc == drag.doc
                    && prev.revision == drag.revision
                    && prev.ranges.len() == 1
                    && prev.ranges[0] == clicked
            })
        {
            self.preview.markdown.blocks.selection = None;
            if matches!(
                self.preview.markdown.session.overlays.active,
                plinth_richtext::overlay::ActiveOverlay::BlockSelection(_)
            ) {
                self.preview
                    .markdown
                    .session
                    .dispatch(plinth_richtext::SessionInput::DismissOverlay);
            }
            self.request_redraw();
            return;
        }
        let next = if shift
            && let Some(prev) = self.active_block_selection()
            && prev.doc == drag.doc
            && prev.revision == drag.revision
        {
            let lo = prev.anchor.start.min(clicked.start);
            let hi = prev.anchor.end.max(clicked.end);
            let ranges = self
                .preview
                .markdown
                .blocks
                .hits
                .iter()
                .filter(|h| h.unit.range.start >= lo && h.unit.range.end <= hi)
                .map(|h| h.unit.range.clone())
                .collect::<Vec<_>>();
            let ranges = blocks::normalize_ranges(&ranges);
            BlockSelection {
                doc: drag.doc,
                revision: drag.revision,
                anchor: prev.anchor,
                ranges: if ranges.is_empty() {
                    vec![clicked]
                } else {
                    ranges
                },
            }
        } else {
            BlockSelection {
                doc: drag.doc,
                revision: drag.revision,
                anchor: clicked.clone(),
                ranges: vec![clicked],
            }
        };
        if let Some(caret) = next.ranges.first().map(|r| r.start)
            && let Some(doc) = self.editor.active_mut()
            && let Some(rope) = doc.text().rope()
        {
            let pos = rope.byte_to_char(caret.min(rope.len_bytes()));
            doc.collapse_selections();
            doc.selection = Selection::point(pos);
        }
        self.preview.markdown.blocks.selection = Some(next);
        self.request_redraw();
    }

    fn apply_native_block_plan(&mut self, plan: EditPlan) -> bool {
        let Some(doc) = self.editor.active_mut().filter(|doc| {
            doc.readonly_reason().is_none() && doc.fits_edit(plan.replace.start, plan.replace.end)
        }) else {
            return false;
        };
        let Some(rope) = doc.text().rope() else {
            return false;
        };
        let change = Change {
            start: plan.replace.start,
            removed: rope.slice(plan.replace).to_string(),
            inserted: plan.insert,
        };
        if change.removed == change.inserted {
            return false;
        }
        doc.collapse_selections();
        doc.goal_cell = None;
        doc.apply(Transaction::new(
            vec![change],
            doc.selection,
            plan.selection,
            EditKind::Other,
        ));
        self.preview.markdown.blocks.clear();
        self.preview.markdown.slide |= plan.slide;
        self.focus = Focus::Editor;
        self.relayout();
        self.finish_live_edit();
        self.ensure_caret_visible();
        self.reset_blink();
        self.request_redraw();
        true
    }

    /// 在内容区外侧空白边距单击或按下时清理旧选区，并尝试启动多块框选。
    pub(in crate::app) fn click_live_margin(&mut self, x: f32, y: f32) {
        let had_table = self.preview.markdown.table_selection.is_some();
        let had_block = self.preview.markdown.blocks.selection.is_some();
        if had_table {
            self.clear_table_selection_overlay();
        }
        if had_block {
            self.clear_block_selection_overlay();
        }
        if !self.try_start_margin_marquee(x, y) && (had_table || had_block) {
            self.request_redraw();
        }
    }

    /// 在左右空白边距按下时尝试开启多块框选（真正拖动 >4px 才激活框选，短按回退为正文落光标）。
    pub(in crate::app) fn try_start_margin_marquee(&mut self, x: f32, y: f32) -> bool {
        if !self.markdown_live() || !self.pointer.modifiers.is_empty() {
            return false;
        }
        let Some((body_left, body_right)) = self.preview.markdown.blocks.body_x else {
            return false;
        };
        let area = self.preview.markdown.area;
        if !area.contains(x, y) || (x >= body_left - 2.0 && x <= body_right + 2.0) {
            return false;
        }
        if let Some(first) = self.preview.markdown.blocks.hits.first()
            && y < first.rect.y - 4.0
        {
            return false;
        }
        let Some((doc_id, doc_rev)) = self.editor.active().map(|d| (d.id, d.revision)) else {
            return false;
        };
        self.focus = Focus::Editor;
        self.clear_table_selection_overlay();
        self.clear_block_selection_overlay();
        self.preview.markdown.selection = None;
        let scroll = self.preview.markdown.scroll();
        let origin_y = self
            .preview
            .markdown
            .session
            .layout
            .as_ref()
            .map_or(area.y - scroll, |l| l.origin_y(area.y, scroll));
        let start_doc_y = y - origin_y;
        self.preview.markdown.blocks.marquee = Some(MarginMarquee {
            doc: doc_id,
            revision: doc_rev,
            start: (x, y),
            current: (x, y),
            start_doc_y,
            current_doc_y: start_doc_y,
            active: false,
        });
        self.pointer.drag = Drag::MarginMarquee;
        self.request_redraw();
        true
    }

    /// 更新边缘框选矩形，并在超出上下视口边缘时滚动并按文档坐标匹配所有相交顶层块。
    pub(in crate::app) fn drag_margin_marquee(&mut self, x: f32, y: f32) {
        let Some(mut marquee) = self.preview.markdown.blocks.marquee.take() else {
            return;
        };
        if !marquee.active && (x - marquee.start.0).hypot(y - marquee.start.1) > DRAG_THRESHOLD {
            marquee.active = true;
        }
        if marquee.active {
            self.scroll_markdown_while_dragging(y);
            let area = self.preview.markdown.area;
            let scroll = self.preview.markdown.scroll();
            let clamped_y = y.clamp(area.y, area.bottom());
            let origin_y = self
                .preview
                .markdown
                .session
                .layout
                .as_ref()
                .map_or(area.y - scroll, |l| l.origin_y(area.y, scroll));
            marquee.current = (x, clamped_y);
            marquee.current_doc_y = clamped_y - origin_y;

            let doc_y0 = marquee.start_doc_y.min(marquee.current_doc_y);
            let doc_y1 = marquee.start_doc_y.max(marquee.current_doc_y);
            let screen_rect = marquee.rect(origin_y);
            let mut selected: Vec<Range<usize>> = Vec::new();
            if let (Some(rope), Some(laid), Some(parsed)) = (
                self.editor.active().and_then(|d| d.text().rope()),
                self.preview.markdown.session.layout.as_ref(),
                self.preview.markdown.session.parsed.as_deref(),
            ) {
                let skip_first = parsed.properties.is_some();
                for (b, block_top, laid_block) in laid.iter_blocks() {
                    if skip_first && b == 0 {
                        continue;
                    }
                    let Some(block_range) = parsed.ranges.get(b) else {
                        continue;
                    };
                    if block_range.is_empty() || block_range.end > rope.len_bytes() {
                        continue;
                    }
                    let block_bottom = block_top + laid_block.height;
                    if block_bottom < doc_y0 || block_top > doc_y1 {
                        continue;
                    }
                    let Some(block) = parsed.blocks.get(b) else {
                        continue;
                    };
                    if matches!(block, plinth_preview::markdown::Block::List(..))
                        && !(doc_y0 <= block_top && block_bottom <= doc_y1)
                    {
                        let list_items: Vec<Range<usize>> = self
                            .preview
                            .markdown
                            .blocks
                            .hits
                            .iter()
                            .filter(|h| {
                                h.unit.block_index == b
                                    && h.unit.list_depth == 0
                                    && h.rect.bottom() >= screen_rect.y
                                    && h.rect.y <= screen_rect.bottom()
                            })
                            .map(|h| h.unit.range.clone())
                            .collect();
                        if !list_items.is_empty() {
                            selected.extend(list_items);
                            continue;
                        }
                    }
                    selected.extend(block_unit_ranges_for(rope, b, block, block_range));
                }
            }
            let norm = blocks::normalize_ranges(&selected);
            if norm.is_empty() {
                self.preview.markdown.blocks.selection = None;
            } else if let Some(anchor) = norm.first().cloned() {
                self.preview.markdown.blocks.selection = Some(BlockSelection {
                    doc: marquee.doc,
                    revision: marquee.revision,
                    anchor,
                    ranges: norm,
                });
            }
        } else {
            marquee.current = (x, y);
        }
        self.preview.markdown.blocks.marquee = Some(marquee);
        self.request_redraw();
    }

    /// 结束边缘框选：未产生拖动则视为普通单击，转交实时正文点击定位光标。
    pub(in crate::app) fn finish_margin_marquee(&mut self) {
        let Some(marquee) = self.preview.markdown.blocks.marquee.take() else {
            return;
        };
        if !marquee.active {
            if self
                .preview
                .markdown
                .in_content_at(marquee.start.0, marquee.start.1)
            {
                self.click_live_inner(marquee.start.0, marquee.start.1, Some(1), false);
                self.finish_markdown_drag();
                self.pointer.drag = Drag::None;
            }
        } else if let Some(caret) = self
            .active_block_selection()
            .and_then(|s| s.ranges.first().map(|r| r.start))
            && let Some(doc) = self.editor.active_mut()
            && let Some(rope) = doc.text().rope()
        {
            let pos = rope.byte_to_char(caret.min(rope.len_bytes()));
            doc.collapse_selections();
            doc.selection = Selection::point(pos);
        }
        self.request_redraw();
    }

    /// 以单步原子事务将选定块移动到目标槽位 `target`，成功时返回新文档中已移动内容起点的字节偏移。
    fn apply_block_move(
        &mut self,
        ranges: &[Range<usize>],
        target: &DropTarget,
        slide: bool,
    ) -> Option<usize> {
        self.parse_markdown_inline();
        let doc = self.editor.active()?;
        let rope = doc.text().rope()?;
        let parsed = self
            .preview
            .markdown
            .session
            .parsed
            .as_ref()
            .filter(|_| self.preview.markdown.doc == Some(doc.id))
            .cloned()?;
        let crlf = doc.line_ending == plinth_core::LineEnding::CrLf;
        let source = rope.to_string();
        let (diff_bytes, replacement, caret_abs) =
            blocks::plan_move_units(&source, &parsed, ranges, target, crlf)?;
        let plan = build_byte_diff_plan(rope, &diff_bytes, &replacement, caret_abs, slide);
        self.apply_native_block_plan(plan).then_some(caret_abs)
    }

    /// 原子删除当前临时块选区中的所有块。
    pub(crate) fn delete_block_selection(&mut self) -> bool {
        let Some(sel) = self.active_block_selection() else {
            return false;
        };
        self.parse_markdown_inline();
        let Some(doc) = self.editor.active() else {
            return false;
        };
        let Some(rope) = doc.text().rope() else {
            return false;
        };
        let Some(parsed) = self
            .preview
            .markdown
            .session
            .parsed
            .as_ref()
            .filter(|_| self.preview.markdown.doc == Some(doc.id))
            .cloned()
        else {
            return false;
        };
        let crlf = doc.line_ending == plinth_core::LineEnding::CrLf;
        let source = rope.to_string();
        let Some((diff_bytes, replacement, caret_abs)) =
            blocks::plan_delete_units(&source, &parsed, &sel.ranges, crlf)
        else {
            return false;
        };
        let plan = build_byte_diff_plan(rope, &diff_bytes, &replacement, caret_abs, false);
        self.apply_native_block_plan(plan)
    }

    /// 复制或剪切当前块级选区的原始 Markdown。
    pub(in crate::app) fn copy_block_selection(&mut self, cut: bool) -> bool {
        let Some(sel) = self.active_block_selection() else {
            return false;
        };
        let Some(rope) = self.editor.active().and_then(|d| d.text().rope()) else {
            return false;
        };
        let source = rope.to_string();
        let md = blocks::extract_units_markdown(&source, &sel.ranges);
        if md.is_empty() {
            return false;
        }
        self.set_clipboard(md, false);
        self.flash(plinth_i18n::t!("editor-selection-copied"));
        if cut {
            return self.delete_block_selection();
        }
        true
    }

    /// Duplicate the currently selected blocks immediately after the last selected block.
    pub(crate) fn duplicate_block_selection(&mut self) -> bool {
        let Some(sel) = self.active_block_selection() else {
            return false;
        };
        self.parse_markdown_inline();
        let Some(doc) = self.editor.active() else {
            return false;
        };
        let Some(rope) = doc.text().rope() else {
            return false;
        };
        let Some(parsed) = self
            .preview
            .markdown
            .session
            .parsed
            .as_ref()
            .filter(|_| self.preview.markdown.doc == Some(doc.id))
            .cloned()
        else {
            return false;
        };
        let crlf = doc.line_ending == plinth_core::LineEnding::CrLf;
        let source = rope.to_string();
        let Some((diff_bytes, replacement, caret_abs)) =
            blocks::plan_duplicate_units(&source, &parsed, &sel.ranges, crlf)
        else {
            return false;
        };
        let plan = build_byte_diff_plan(rope, &diff_bytes, &replacement, caret_abs, false);
        self.apply_native_block_plan(plan)
    }

    /// Extract selected blocks into a new note in the same folder and leave a `[[Note]]` link
    /// behind. Writes the destination note FIRST before mutating the source document (crash-safe).
    #[allow(
        clippy::disallowed_methods,
        reason = "block extraction creates a local Markdown note in the active workspace"
    )]
    pub(crate) fn turn_block_selection_into_note(&mut self) -> Option<PathBuf> {
        let sel = self.active_block_selection()?;
        self.parse_markdown_inline();
        let root = self.library_root()?.to_path_buf();
        let doc = self.editor.active()?;
        let rope = doc.text().rope()?;
        let parsed = self
            .preview
            .markdown
            .session
            .parsed
            .as_ref()
            .filter(|_| self.preview.markdown.doc == Some(doc.id))
            .cloned()?;
        let crlf = doc.line_ending == plinth_core::LineEnding::CrLf;
        let source = rope.to_string();
        let extracted = blocks::extract_units_markdown(&source, &sel.ranges);
        if extracted.trim().is_empty() {
            return None;
        }
        let target_dir = doc
            .path
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(&root)
            .to_path_buf();
        let stem = pick_extracted_note_stem(&target_dir, &extracted);
        let new_path = target_dir.join(format!("{stem}.md"));
        let mut note_body = extracted;
        if !note_body.ends_with('\n') {
            note_body.push('\n');
        }
        if crlf {
            note_body = note_body.replace('\n', "\r\n");
        }
        // Write destination FIRST so an interruption never loses the extracted text.
        if let Some(parent) = new_path.parent() {
            std::fs::create_dir_all(parent).ok()?;
        }
        std::fs::write(&new_path, note_body.as_bytes()).ok()?;

        let link = format!("[[{stem}]]");
        let (diff_bytes, replacement, inserted_range) =
            blocks::plan_replace_units(&source, &parsed, &sel.ranges, &link, crlf)?;
        let plan = build_byte_diff_plan(rope, &diff_bytes, &replacement, inserted_range.end, false);
        if !self.apply_native_block_plan(plan) {
            let _ = std::fs::remove_file(&new_path);
            return None;
        }
        self.refresh_library();
        self.refresh_writing_index();
        self.writing
            .show_notice(format!("已變成筆記「{stem}」"), None);
        self.request_redraw();
        Some(new_path)
    }

    /// Move selected blocks into another existing note (write destination FIRST, then delete from
    /// source for crash safety).
    pub(crate) fn move_block_selection_to_note(&mut self, dest_path: &Path) -> bool {
        let Some(sel) = self.active_block_selection() else {
            return false;
        };
        let Some(doc) = self.editor.active() else {
            return false;
        };
        if doc.path.as_deref() == Some(dest_path) {
            return false;
        }
        let Some(rope) = doc.text().rope() else {
            return false;
        };
        let source = rope.to_string();
        let extracted = blocks::extract_units_markdown(&source, &sel.ranges);
        if extracted.trim().is_empty() {
            return false;
        }
        let (fmt, existing) = crate::app::workspace::writing::read_formatted(dest_path);
        let next = plinth_markdown::daily::append_blocks(&existing, &extracted);
        let Ok(snap) =
            crate::app::workspace::writing::write_with_undo(dest_path, &fmt.encode(&next))
        else {
            return false;
        };
        if !self.delete_block_selection() {
            let _ = crate::app::workspace::writing::restore_undo(
                &crate::app::workspace::writing::WritingUndo { files: vec![snap] },
            );
            return false;
        }
        self.reload_open_file_if_clean(dest_path);
        self.refresh_writing_index();
        let title = dest_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("筆記");
        self.writing.show_notice(
            format!("已移到「{title}」"),
            Some(crate::app::workspace::writing::WritingUndo { files: vec![snap] }),
        );
        self.request_redraw();
        true
    }

    /// Convert all selected blocks into `style` in a single atomic transaction.
    pub(crate) fn apply_block_style(&mut self, style: BlockStyleKind) -> bool {
        let Some(sel) = self.active_block_selection() else {
            return false;
        };
        let Some(doc) = self.editor.active() else {
            return false;
        };
        let Some(rope) = doc.text().rope() else {
            return false;
        };
        let crlf = doc.line_ending == plinth_core::LineEnding::CrLf;
        let eol = if crlf { "\r\n" } else { "\n" };
        let source = rope.to_string();
        let norm = blocks::normalize_ranges(&sel.ranges);
        if norm.is_empty() {
            return false;
        }
        let mut rebuilt = String::with_capacity(source.len() + 32);
        let mut cursor = 0usize;
        let mut order_num = 1usize;
        for r in &norm {
            if r.start < cursor || r.end > source.len() {
                continue;
            }
            rebuilt.push_str(&source[cursor..r.start]);
            let chunk = &source[r.start..r.end];
            let transformed = transform_block_chunk(chunk, style, eol, &mut order_num);
            rebuilt.push_str(&transformed);
            cursor = r.end;
        }
        rebuilt.push_str(&source[cursor..]);
        if rebuilt == source {
            return false;
        }
        let first_start = norm[0].start;
        let plan = build_byte_diff_plan(rope, &(0..source.len()), &rebuilt, first_start, false);
        self.apply_native_block_plan(plan)
    }

    /// Move the active block selection up or down by one top-level unit (`Alt+Up` / `Alt+Down`).
    pub(crate) fn move_block_selection_vertical(&mut self, up: bool) -> bool {
        let Some(sel) = self.active_block_selection() else {
            return false;
        };
        self.parse_markdown_inline();
        let Some(doc) = self.editor.active() else {
            return false;
        };
        let Some(rope) = doc.text().rope() else {
            return false;
        };
        let Some(parsed) = self
            .preview
            .markdown
            .session
            .parsed
            .as_ref()
            .filter(|_| self.preview.markdown.doc == Some(doc.id))
            .cloned()
        else {
            return false;
        };
        let source = rope.to_string();
        let units = blocks::scan_units(&source, &parsed);
        let top_units: Vec<&BlockUnit> = units.iter().filter(|u| u.list_depth == 0).collect();
        let norm = blocks::normalize_ranges(&sel.ranges);
        let (Some(first), Some(last)) = (norm.first(), norm.last()) else {
            return false;
        };
        let Some(first_idx) = top_units.iter().position(|u| u.range.start == first.start) else {
            return false;
        };
        let Some(last_idx) = top_units.iter().position(|u| u.range.end == last.end) else {
            return false;
        };
        let target = if up {
            if first_idx == 0 {
                return false;
            }
            DropTarget {
                insert_at: top_units[first_idx - 1].range.start,
                list_context: None,
            }
        } else {
            if last_idx + 1 >= top_units.len() {
                return false;
            }
            DropTarget {
                insert_at: top_units[last_idx + 1].range.end,
                list_context: None,
            }
        };
        self.apply_block_move(&norm, &target, true).is_some()
    }

    /// Collect up to 16 candidate notes in the workspace for the "移到" popover.
    pub(crate) fn block_move_note_candidates(&self) -> Vec<(String, PathBuf)> {
        let Some(root) = self.library_root() else {
            return Vec::new();
        };
        let active_path = self.editor.active().and_then(|d| d.path.as_deref());
        let mut out = Vec::new();
        for card in &self.library.cards {
            if !card.is_folder()
                && plinth_preview::markdown::is_markdown(&card.path)
                && active_path != Some(card.path.as_path())
            {
                out.push((card.name.clone(), card.path.clone()));
            }
        }
        // Always offer today's diary as a quick target if not currently editing it.
        let today = crate::app::workspace::writing::local_today();
        let diary_path = root.join(plinth_markdown::daily::day_path(
            today,
            plinth_markdown::daily::DayPart::Diary,
        ));
        if active_path != Some(diary_path.as_path()) && !out.iter().any(|(_, p)| p == &diary_path) {
            out.insert(0, ("今天的日記".to_owned(), diary_path));
        }
        out.truncate(12);
        out
    }

    /// Handle left mouse clicks on the floating block-selection action bar or its popovers.
    pub(in crate::app) fn click_block_bar(&mut self, x: f32, y: f32) -> bool {
        if self.active_block_selection().is_none() {
            return false;
        }
        let bar_rect = self.preview.markdown.blocks.bar.rect;
        let pop_rect = self.preview.markdown.blocks.bar.popover_rect;
        let has_pop = self.preview.markdown.blocks.bar.popover.is_some();

        if has_pop && pop_rect.contains(x, y) {
            let style_items = self.preview.markdown.blocks.bar.style_items.clone();
            for (r, kind) in style_items {
                if r.contains(x, y) {
                    self.preview.markdown.blocks.bar.popover = None;
                    let _ = self.apply_block_style(kind);
                    return true;
                }
            }
            let more_items = self.preview.markdown.blocks.bar.more_items.clone();
            for (r, act) in more_items {
                if r.contains(x, y) {
                    self.preview.markdown.blocks.bar.popover = None;
                    match act {
                        BlockMoreAction::Copy => {
                            let _ = self.copy_block_selection(false);
                        }
                        BlockMoreAction::Cut => {
                            let _ = self.copy_block_selection(true);
                        }
                        BlockMoreAction::Duplicate => {
                            let _ = self.duplicate_block_selection();
                        }
                    }
                    return true;
                }
            }
            let move_targets = self.preview.markdown.blocks.bar.move_targets.clone();
            for (r, path) in move_targets {
                if r.contains(x, y) {
                    self.preview.markdown.blocks.bar.popover = None;
                    let _ = self.move_block_selection_to_note(&path);
                    return true;
                }
            }
            return true;
        }

        if bar_rect.w > 0.0 && bar_rect.contains(x, y) {
            if self.preview.markdown.blocks.bar.done_btn.contains(x, y) {
                self.clear_block_selection_overlay();
                self.request_redraw();
                return true;
            }
            let tiles = self.preview.markdown.blocks.bar.tiles.clone();
            for (r, action) in tiles {
                if r.contains(x, y) {
                    match action {
                        BlockBarAction::Style => {
                            let next = match self.preview.markdown.blocks.bar.popover {
                                Some(BlockBarPopover::Style) => None,
                                _ => Some(BlockBarPopover::Style),
                            };
                            self.preview.markdown.blocks.bar.popover = next;
                            self.request_redraw();
                        }
                        BlockBarAction::TurnIntoNote => {
                            self.preview.markdown.blocks.bar.popover = None;
                            let _ = self.turn_block_selection_into_note();
                        }
                        BlockBarAction::MoveTo => {
                            let next = match self.preview.markdown.blocks.bar.popover {
                                Some(BlockBarPopover::MoveTo) => None,
                                _ => Some(BlockBarPopover::MoveTo),
                            };
                            self.preview.markdown.blocks.bar.popover = next;
                            self.request_redraw();
                        }
                        BlockBarAction::More => {
                            let next = match self.preview.markdown.blocks.bar.popover {
                                Some(BlockBarPopover::More) => None,
                                _ => Some(BlockBarPopover::More),
                            };
                            self.preview.markdown.blocks.bar.popover = next;
                            self.request_redraw();
                        }
                        BlockBarAction::Delete => {
                            self.preview.markdown.blocks.bar.popover = None;
                            let _ = self.delete_block_selection();
                        }
                    }
                    return true;
                }
            }
            return true;
        }

        if has_pop {
            self.preview.markdown.blocks.bar.popover = None;
            self.request_redraw();
            return true;
        }
        false
    }
}

fn pick_extracted_note_stem(dir: &Path, extracted: &str) -> String {
    let raw = extracted
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("新筆記");
    let stripped = raw
        .trim_start_matches('#')
        .trim_start_matches(['-', '*', '>', ' '])
        .trim_start_matches("[ ] ")
        .trim_start_matches("[x] ")
        .trim_start_matches("[X] ")
        .trim();
    let clean: String = stripped
        .chars()
        .filter(|&c| {
            !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()
        })
        .take(28)
        .collect::<String>()
        .trim()
        .to_owned();
    let base = if clean.is_empty() {
        "新筆記".to_owned()
    } else {
        clean
    };
    let mut candidate = base.clone();
    let mut n = 2usize;
    while plinth_backend::fs::exists(dir.join(format!("{candidate}.md"))) {
        candidate = format!("{base} {n}");
        n += 1;
    }
    candidate
}

fn strip_block_prefix(line: &str) -> &str {
    let s = line.trim_start();
    if let Some(rest) = s.strip_prefix("> ") {
        return rest;
    }
    if let Some(rest) = s.strip_prefix('>') {
        return rest.trim_start();
    }
    let hashes = s.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes)
        && s.as_bytes()
            .get(hashes)
            .is_some_and(|b| matches!(b, b' ' | b'\t'))
    {
        return s[hashes..].trim_start();
    }
    for prefix in [
        "- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] ", "* [X] ", "- ", "* ", "+ ",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return rest;
        }
    }
    let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0
        && let Some(after) = s.get(digits..)
        && (after.starts_with(". ") || after.starts_with(") "))
    {
        return &after[2..];
    }
    s
}

fn transform_block_chunk(
    chunk: &str,
    style: BlockStyleKind,
    eol: &str,
    order_num: &mut usize,
) -> String {
    if style == BlockStyleKind::CodeBlock {
        if chunk.trim_start().starts_with("```") {
            return chunk.to_owned();
        }
        return format!("```{eol}{chunk}{eol}```");
    }
    let inner = if chunk.trim_start().starts_with("```") {
        let mut lines: Vec<&str> = chunk.lines().collect();
        if lines
            .first()
            .is_some_and(|l| l.trim_start().starts_with("```"))
        {
            lines.remove(0);
        }
        if lines
            .last()
            .is_some_and(|l| l.trim_start().starts_with("```"))
        {
            lines.pop();
        }
        lines.join(eol)
    } else {
        chunk.to_owned()
    };
    let mut out_lines = Vec::new();
    for line in inner.lines() {
        let body = strip_block_prefix(line);
        let formatted = match style {
            BlockStyleKind::Paragraph => body.to_owned(),
            BlockStyleKind::Heading1 => format!("# {body}"),
            BlockStyleKind::Heading2 => format!("## {body}"),
            BlockStyleKind::Heading3 => format!("### {body}"),
            BlockStyleKind::BulletList => format!("- {body}"),
            BlockStyleKind::OrderedList => {
                let n = *order_num;
                *order_num += 1;
                format!("{n}. {body}")
            }
            BlockStyleKind::TaskList => format!("- [ ] {body}"),
            BlockStyleKind::Quote => format!("> {body}"),
            BlockStyleKind::CodeBlock => unreachable!(),
        };
        out_lines.push(formatted);
    }
    out_lines.join(eol)
}

fn block_unit_ranges_for(
    rope: &ropey::Rope,
    block_index: usize,
    block: &plinth_preview::markdown::Block,
    block_range: &Range<usize>,
) -> Vec<Range<usize>> {
    let line_idx = rope.byte_to_line(block_range.start);
    let slice_base = rope.line_to_byte(line_idx);
    let slice_end = rope.byte_to_char(block_range.end.min(rope.len_bytes()));
    let slice_end_byte = rope.char_to_byte(slice_end);
    let slice = rope.byte_slice(slice_base..slice_end_byte).to_string();
    blocks::scan_block_units(&slice, slice_base, block_index, block, block_range)
        .into_iter()
        .filter(|u| u.list_depth == 0)
        .map(|u| u.range)
        .collect()
}

fn build_byte_diff_plan(
    rope: &ropey::Rope,
    diff_bytes: &Range<usize>,
    replacement_native: &str,
    caret_abs_in_rebuilt: usize,
    slide: bool,
) -> EditPlan {
    let char_start = rope.byte_to_char(diff_bytes.start.min(rope.len_bytes()));
    let char_end = rope.byte_to_char(diff_bytes.end.min(rope.len_bytes()));
    let mid_end = diff_bytes.start + replacement_native.len();
    let caret_char = if caret_abs_in_rebuilt <= diff_bytes.start {
        rope.byte_to_char(caret_abs_in_rebuilt.min(rope.len_bytes()))
    } else if caret_abs_in_rebuilt <= mid_end {
        let mut d = caret_abs_in_rebuilt - diff_bytes.start;
        while d > 0 && !replacement_native.is_char_boundary(d) {
            d -= 1;
        }
        char_start + replacement_native[..d].chars().count()
    } else {
        let tail_delta = caret_abs_in_rebuilt - mid_end;
        let orig_tail = (diff_bytes.end + tail_delta).min(rope.len_bytes());
        char_start
            + replacement_native.chars().count()
            + rope.byte_to_char(orig_tail).saturating_sub(char_end)
    };
    EditPlan {
        replace: char_start..char_end,
        insert: replacement_native.to_owned(),
        selection: Selection::point(caret_char),
        paste: true,
        slide,
    }
}

fn same_marker_group(a: ListMarker, b: ListMarker) -> bool {
    match (a, b) {
        (
            ListMarker::Bullet(ca) | ListMarker::Task { bullet: ca, .. },
            ListMarker::Bullet(cb) | ListMarker::Task { bullet: cb, .. },
        ) => ca == cb,
        (ListMarker::Ordered(da), ListMarker::Ordered(db)) => da == db,
        _ => false,
    }
}

fn is_noop_target(
    source: &str,
    norm: &[Range<usize>],
    contiguous: bool,
    all_list_items: bool,
    src_list_info: Option<(usize, ListMarker)>,
    target: &DropTarget,
) -> bool {
    let ins = target.insert_at;
    if norm.iter().any(|r| ins > r.start && ins < r.end) {
        return true;
    }
    if !contiguous {
        return false;
    }
    let Some(first) = norm.first() else {
        return false;
    };
    let Some(last) = norm.last() else {
        return false;
    };

    let same_list = || -> bool {
        match (src_list_info, target.list_context) {
            (Some((si, sm)), Some((di, dm))) => si == di && same_marker_group(sm, dm),
            _ => false,
        }
    };

    if ins >= first.start && ins <= last.end {
        if all_list_items {
            return same_list();
        }
        return target.list_context.is_none();
    }

    let between = if ins < first.start {
        source.get(ins..first.start)
    } else {
        source.get(last.end..ins)
    };
    let Some(gap) = between else {
        return false;
    };
    if !gap.trim().is_empty() {
        return false;
    }
    if all_list_items {
        !gap.contains("\n\n") && !gap.contains("\r\n\r\n") && same_list()
    } else {
        target.list_context.is_none()
    }
}

#[cfg(test)]
mod stage9_tests {
    use super::*;

    fn select_units(app: &mut App, indices: &[usize]) {
        app.parse_markdown_inline();
        let doc = app.editor.active().unwrap();
        let source = doc.text().rope().unwrap().to_string();
        let parsed = app.preview.markdown.session.parsed.as_ref().unwrap();
        let units = blocks::scan_units(&source, parsed);
        let ranges: Vec<Range<usize>> = indices.iter().map(|&i| units[i].range.clone()).collect();
        app.preview.markdown.blocks.selection = Some(BlockSelection {
            doc: doc.id,
            revision: doc.revision,
            anchor: ranges[0].clone(),
            ranges,
        });
    }

    #[test]
    fn turn_into_note_move_duplicate_and_style_preserve_emoji_and_crlf() {
        let dir = std::env::temp_dir().join(format!("plinth-stage9-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let note = dir.join("Source.md");
        let dest = dir.join("Target.md");
        std::fs::write(
            &note,
            "Intro paragraph\r\n\r\n## Idea 💡\r\n\r\n- item one\r\n  - nested\r\n\r\nTail line\r\n",
        )
        .unwrap();
        std::fs::write(&dest, "# Existing\r\n").unwrap();

        let mut app = crate::app::snapshot::app_with(&dir, false);
        app.panels.sidebar.legacy_chrome = false;
        let idx = app.editor.open(&note);
        app.editor.active = Some(idx);
        app.set_preview_mode(plinth_editor::PreviewMode::Preview);
        app.parse_markdown_inline();

        // 1. Duplicate first block.
        select_units(&mut app, &[0]);
        assert!(app.duplicate_block_selection());
        let text = app
            .editor
            .active()
            .unwrap()
            .text()
            .rope()
            .unwrap()
            .to_string();
        assert!(text.starts_with("Intro paragraph\r\n\r\nIntro paragraph\r\n"));

        // 2. Apply Heading 2 style to the duplicated second block.
        select_units(&mut app, &[1]);
        assert!(app.apply_block_style(BlockStyleKind::Heading2));
        let text = app
            .editor
            .active()
            .unwrap()
            .text()
            .rope()
            .unwrap()
            .to_string();
        assert!(text.contains("## Intro paragraph"));

        // 3. Turn "## Idea 💡" into its own note -> leaves [[Idea 💡]] link.
        select_units(&mut app, &[2]);
        let created = app.turn_block_selection_into_note().expect("created note");
        assert!(created.exists());
        let created_text = std::fs::read_to_string(&created).unwrap();
        assert!(created_text.contains("## Idea 💡"));
        let source_text = app
            .editor
            .active()
            .unwrap()
            .text()
            .rope()
            .unwrap()
            .to_string();
        assert!(source_text.contains("[[Idea 💡]]"), "{source_text}");

        // 4. Move the nested list item to Target.md.
        select_units(&mut app, &[3]);
        assert!(app.move_block_selection_to_note(&dest));
        let dest_text = std::fs::read_to_string(&dest).unwrap();
        assert!(dest_text.contains("- item one"), "{dest_text}");
        assert!(dest_text.contains("nested"), "{dest_text}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
