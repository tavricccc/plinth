//! Floating bottom block-selection action bar (`docs/windows-redesign-plan.md` §4.4.4).
//!
//! Appears at the bottom center of the paper sheet whenever 1 or more Markdown blocks are selected:
//! - 5 action tiles: 樣式 (Style), 變成筆記 (Turn into note), 移到 (Move to), 操作 (Copy/Cut/Duplicate), 刪除 (Delete)
//! - A circular monochrome `DoneButton` to exit block selection
//! - Inline floating popovers for Style, Move To, and More actions

use plinth_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::app::preview::markdown::block_ops::{
    BlockBarAction, BlockBarPopover, BlockMoreAction, BlockStyleKind,
};
use crate::icons::UiIcon;
use crate::theme::{R_CHIP, R_FLOATING};
use crate::view::writing::paper::draw_floating;
use crate::view::writing::tiles::{
    TileState, draw_action_tile, draw_done_button, measure_action_tile,
};

const TILE_H: f32 = 32.0;
const TILE_GAP: f32 = 2.0;
const BAR_PAD_X: f32 = 6.0;
const BAR_PAD_Y: f32 = 6.0;
const DIVIDER_GAP: f32 = 7.0;

pub(super) fn draw_block_bar(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    let Some(sel) = app.active_block_selection() else {
        app.preview.markdown.blocks.bar.clear_hits();
        app.preview.markdown.blocks.bar.popover = None;
        return;
    };
    let dragging = app
        .preview
        .markdown
        .blocks
        .drag
        .as_ref()
        .is_some_and(|d| d.dragging);
    if dragging {
        app.preview.markdown.blocks.bar.clear_hits();
        return;
    }

    let p = app.palette;
    let accent = app.active_accent();
    let mouse = app.mouse();
    let count = sel.ranges.len();
    let has_workspace = app.library_root().is_some();

    let actions = [
        (
            BlockBarAction::Style,
            UiIcon::Highlighter,
            "樣式",
            false,
            false,
        ),
        (
            BlockBarAction::TurnIntoNote,
            UiIcon::FileText,
            "變成筆記",
            false,
            !has_workspace,
        ),
        (
            BlockBarAction::MoveTo,
            UiIcon::Folder,
            "移到",
            false,
            !has_workspace,
        ),
        (BlockBarAction::More, UiIcon::Ellipsis, "操作", false, false),
        (BlockBarAction::Delete, UiIcon::Trash2, "刪除", true, false),
    ];

    // Desktop toolbar: "已選 N 段" │ inline icon+label buttons │ done.
    let count_label = format!("已選 {count} 段");
    let count_w = frame.measure(FontKind::Ui, 12.0, &count_label);
    let widths: Vec<f32> = actions
        .iter()
        .map(|&(_, _, label, _, _)| measure_action_tile(frame, label))
        .collect();
    let lead = 6.0 + count_w + 12.0 + DIVIDER_GAP;
    let done_room = 8.0 + 28.0;
    let bar_w = (BAR_PAD_X * 2.0
        + lead
        + widths.iter().sum::<f32>()
        + (actions.len().saturating_sub(1)) as f32 * TILE_GAP
        + done_room)
        .min((area.w - 24.0).max(260.0));
    let bar_h = TILE_H + BAR_PAD_Y * 2.0;
    let bar_x = (area.x + (area.w - bar_w) * 0.5).round();
    let bottom_clearance = if app.writing.notice.is_some() {
        68.0
    } else {
        22.0
    };
    let bar_y = (area.bottom() - bar_h - bottom_clearance)
        .max(area.y + 12.0)
        .round();
    let bar_rect = Rect::new(bar_x, bar_y, bar_w, bar_h);

    draw_floating(frame, &p, bar_rect, R_FLOATING);

    let active_popover = app.preview.markdown.blocks.bar.popover;
    let mut tiles = Vec::with_capacity(actions.len());
    let mid = bar_rect.y + bar_rect.h * 0.5;
    frame.text(
        FontKind::Ui,
        12.0,
        bar_rect.x + BAR_PAD_X + 6.0,
        mid + 4.0,
        &count_label,
        accent.text,
        bar_rect,
    );
    let divider_x = bar_rect.x + BAR_PAD_X + 6.0 + count_w + 12.0;
    frame.rect_clipped(
        Rect::new(divider_x, mid - 9.0, 1.0, 18.0),
        p.separator,
        0.0,
        bar_rect,
    );
    let mut x = divider_x + DIVIDER_GAP;
    let tile_y = bar_rect.y + BAR_PAD_Y;

    for ((action, icon, label, destructive, disabled), tile_w) in actions.into_iter().zip(widths) {
        let r = Rect::new(x, tile_y, tile_w, TILE_H);
        let active = matches!(
            (action, active_popover),
            (BlockBarAction::Style, Some(BlockBarPopover::Style))
                | (BlockBarAction::MoveTo, Some(BlockBarPopover::MoveTo))
                | (BlockBarAction::More, Some(BlockBarPopover::More))
        );
        draw_action_tile(
            frame,
            &p,
            accent,
            r,
            icon,
            label,
            TileState {
                active,
                hovered: r.contains(mouse.0, mouse.1),
                destructive,
                disabled,
            },
            bar_rect,
        );
        if !disabled {
            tiles.push((r, action));
        }
        x += tile_w + TILE_GAP;
    }

    let done_cx = bar_rect.right() - BAR_PAD_X - 14.0;
    let done_cy = bar_rect.y + bar_rect.h * 0.5;
    let done_rect = Rect::new(done_cx - 14.0, done_cy - 14.0, 28.0, 28.0);
    draw_done_button(
        frame,
        &p,
        (done_cx, done_cy),
        done_rect.contains(mouse.0, mouse.1),
        bar_rect,
    );

    let mut popover_rect = Rect::default();
    let mut style_items = Vec::new();
    let mut more_items = Vec::new();
    let mut move_targets = Vec::new();

    if let Some(pop) = active_popover {
        match pop {
            BlockBarPopover::Style => {
                let items = BlockStyleKind::ALL;
                let row_h = 30.0;
                let pop_w = 188.0;
                let pop_h = items.len() as f32 * row_h + 12.0;
                popover_rect = Rect::new(
                    bar_rect
                        .x
                        .clamp(area.x + 8.0, (area.right() - pop_w - 8.0).max(area.x + 8.0)),
                    (bar_rect.y - pop_h - 8.0).max(area.y + 8.0),
                    pop_w,
                    pop_h,
                );
                draw_floating(frame, &p, popover_rect, R_FLOATING);
                let mut py = popover_rect.y + 6.0;
                for kind in items {
                    let row = Rect::new(popover_rect.x + 6.0, py, pop_w - 12.0, row_h);
                    if row.contains(mouse.0, mouse.1) {
                        frame.rect_clipped(row, p.ink_wash(), R_CHIP, popover_rect);
                    }
                    frame.text(
                        FontKind::Ui,
                        13.0,
                        row.x + 10.0,
                        row.y + 19.5,
                        kind.label_zh_tw(),
                        p.text,
                        row,
                    );
                    style_items.push((row, kind));
                    py += row_h;
                }
            }
            BlockBarPopover::More => {
                let items = BlockMoreAction::ALL;
                let row_h = 32.0;
                let pop_w = 156.0;
                let pop_h = items.len() as f32 * row_h + 12.0;
                popover_rect = Rect::new(
                    (bar_rect.right() - pop_w - 36.0)
                        .clamp(area.x + 8.0, (area.right() - pop_w - 8.0).max(area.x + 8.0)),
                    (bar_rect.y - pop_h - 8.0).max(area.y + 8.0),
                    pop_w,
                    pop_h,
                );
                draw_floating(frame, &p, popover_rect, R_FLOATING);
                let mut py = popover_rect.y + 6.0;
                for act in items {
                    let row = Rect::new(popover_rect.x + 6.0, py, pop_w - 12.0, row_h);
                    if row.contains(mouse.0, mouse.1) {
                        frame.rect_clipped(row, p.ink_wash(), R_CHIP, popover_rect);
                    }
                    frame.text(
                        FontKind::Ui,
                        13.0,
                        row.x + 10.0,
                        row.y + 20.5,
                        act.label_zh_tw(),
                        p.text,
                        row,
                    );
                    more_items.push((row, act));
                    py += row_h;
                }
            }
            BlockBarPopover::MoveTo => {
                let candidates = app.block_move_note_candidates();
                let row_h = 30.0;
                let shown = candidates.len().min(8);
                let pop_w = 240.0;
                let pop_h = (shown.max(1) as f32) * row_h + 32.0;
                popover_rect = Rect::new(
                    (bar_rect.x + 80.0)
                        .clamp(area.x + 8.0, (area.right() - pop_w - 8.0).max(area.x + 8.0)),
                    (bar_rect.y - pop_h - 8.0).max(area.y + 8.0),
                    pop_w,
                    pop_h,
                );
                draw_floating(frame, &p, popover_rect, R_FLOATING);
                frame.text(
                    FontKind::Ui,
                    11.5,
                    popover_rect.x + 14.0,
                    popover_rect.y + 20.0,
                    "移到哪篇筆記",
                    p.text_muted,
                    popover_rect,
                );
                let mut py = popover_rect.y + 26.0;
                if candidates.is_empty() {
                    frame.text(
                        FontKind::Ui,
                        12.5,
                        popover_rect.x + 14.0,
                        py + 19.0,
                        "工作區裡還沒有其他筆記",
                        p.text_muted,
                        popover_rect,
                    );
                } else {
                    for (label, path) in candidates.into_iter().take(8) {
                        let row = Rect::new(popover_rect.x + 6.0, py, pop_w - 12.0, row_h);
                        if row.contains(mouse.0, mouse.1) {
                            frame.rect_clipped(row, p.ink_wash(), R_CHIP, popover_rect);
                        }
                        frame.text(
                            FontKind::Ui,
                            13.0,
                            row.x + 10.0,
                            row.y + 19.5,
                            &label,
                            p.text,
                            row,
                        );
                        move_targets.push((row, path));
                        py += row_h;
                    }
                }
            }
        }
    }

    let bar = &mut app.preview.markdown.blocks.bar;
    bar.rect = bar_rect;
    bar.tiles = tiles;
    bar.done_btn = done_rect;
    bar.popover_rect = popover_rect;
    bar.style_items = style_items;
    bar.more_items = more_items;
    bar.move_targets = move_targets;
}
