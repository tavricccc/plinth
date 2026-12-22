//! Tasks view: date-sorted open tasks with horizontal tag filter chips and inline desktop editing.

use plinth_markdown::todos::sort_by_day;
use plinth_render::{FontKind, Frame, Rect};

use crate::app::workspace::writing::{TODO_ROW_H, TasksHits, local_today};
use crate::app::{App, Focus};
use crate::icons::{self, UiIcon};
use crate::theme::{PAPER_MAX_WIDTH, R_CHIP};
use crate::view::workspace::area_bar::BOTTOM_ROOM;
use crate::view::workspace::calendar::{draw_compact_todo_row, todo_row_rect};
use crate::view::writing::bold_text;
use crate::view::writing::tiles::{
    draw_chip, draw_empty_message, draw_todo_box, flow_chips, measure_chip,
};

/// Draw the full Tasks page inside `app.layout.editor`.
pub(crate) fn draw(app: &mut App, frame: &mut Frame<'_>) {
    let area = app.layout.editor;
    if area.w <= 0.0 || area.h <= 0.0 {
        return;
    }
    let p = app.palette;
    let accent = app.active_accent();
    let mouse = app.page_mouse();
    let today = local_today();

    frame.rect(area, p.editor_bg);

    let inner_w = PAPER_MAX_WIDTH.min((area.w - 48.0).max(260.0));
    let inner_x = area.x + (area.w - inner_w) * 0.5;

    let mut hits = TasksHits::default();

    // Header: the title, and the note that holds the tasks.
    let header_h = 56.0;
    bold_text(frame, 20.0, inner_x, area.y + 34.0, "待辦", p.text, area);
    if app.writing.index.has_inbox {
        let more_btn = Rect::new(inner_x + inner_w - 28.0, area.y + 14.0, 28.0, 28.0);
        if more_btn.contains(mouse.0, mouse.1) {
            frame.rect_clipped(more_btn, p.ink_wash(), 8.0, area);
        }
        icons::ui(
            frame,
            UiIcon::FileText,
            (more_btn.x + 14.0, more_btn.y + 14.0),
            15.0,
            p.text_muted,
            area,
        );
        hits.open_inbox_btn = more_btn;
    }
    let list_area = Rect::new(
        area.x,
        area.y + header_h,
        area.w,
        (area.h - header_h).max(0.0),
    );
    let scroll = app.writing.tasks.scroll.max(0.0);
    let mut y = list_area.y - scroll;

    // Tag filter chips, in as many rows as they need; they scroll away with the todos.
    if !app.writing.index.tags.is_empty() {
        let filter = app.writing.tasks.tag_filter.clone();
        let tags = app.writing.index.tags.iter().cloned().map(Some);
        let chips: Vec<Option<String>> = std::iter::once(None).chain(tags).collect();
        let label = |tag: &Option<String>| tag.clone().unwrap_or_else(|| "全部".to_owned());
        let widths: Vec<f32> = (chips.iter())
            .map(|tag| measure_chip(frame, &label(tag), false).min(inner_w))
            .collect();
        let (places, rows) = flow_chips(&widths, inner_w);
        frame.within(list_area, |frame| {
            for ((tag, w), (x, row)) in chips.into_iter().zip(widths).zip(places) {
                let r = Rect::new(inner_x + x, y + 2.0 + row as f32 * 38.0, w, 30.0);
                draw_chip(
                    frame,
                    &p,
                    accent,
                    r,
                    None,
                    &label(&tag),
                    filter == tag,
                    r.contains(mouse.0, mouse.1),
                    list_area,
                );
                hits.tag_chips.push((r.intersect(list_area), tag));
            }
        });
        y += rows as f32 * 38.0 + 6.0;
    }

    // Build visible open (+ recently ticked) todos sorted by due date.
    let mut visible: Vec<_> = app
        .writing
        .index
        .todos
        .iter()
        .filter(|todo| {
            (!todo.done || app.writing.tasks.ticked.contains(&todo.id))
                && app
                    .writing
                    .tasks
                    .tag_filter
                    .as_deref()
                    .is_none_or(|tag| todo.tags.iter().any(|t| t == tag))
        })
        .cloned()
        .collect();
    sort_by_day(&mut visible);

    if visible.is_empty() {
        let rest = Rect::new(area.x, y, area.w, (area.bottom() - y).max(0.0));
        draw_empty_message(frame, &p, rest, UiIcon::SquareCheck, "沒有待辦");
    }

    let editing_id = app
        .writing
        .tasks
        .editing
        .as_ref()
        .map(|(t, _)| t.id.clone());
    frame.within(list_area, |frame| {
        for (idx, todo) in visible.iter().enumerate() {
            let row = todo_row_rect(inner_x, y, inner_w);
            y += TODO_ROW_H + 2.0;
            if row.bottom() < list_area.y || row.y > list_area.bottom() {
                continue;
            }
            if app.writing.tasks.selected == Some(idx) {
                frame.rect_clipped(row, accent.soft, 8.0, list_area);
            }
            if editing_id.as_deref() == Some(todo.id.as_str())
                && let Some((edited, mut field)) = app.writing.tasks.editing.take()
            {
                // The words stay where they were in the row.
                let text = Rect::new(row.x + 38.0, row.y + 3.0, row.w - 46.0, 30.0);
                let edit_box = Rect::new(text.x - 8.0, text.y, text.w + 12.0, text.h);
                frame.rect_clipped(edit_box, p.ink_wash(), R_CHIP, list_area);
                let center = (row.x + 18.0, row.y + 18.0);
                draw_todo_box(frame, &p, accent, center, todo.done, list_area);
                let caret = crate::view::fields::draw_bar_field_styled(
                    app,
                    frame,
                    text,
                    &mut field,
                    "輸入待辦內容…",
                    app.focus == Focus::TaskInline,
                    FontKind::Body,
                    14.0,
                    row.y + 23.0,
                );
                if caret.is_some() {
                    app.ime.cursor = caret;
                }
                hits.editor = edit_box.intersect(list_area);
                app.writing.tasks.editing = Some((edited, field));
            } else {
                draw_compact_todo_row(
                    frame,
                    &p,
                    accent,
                    row,
                    todo,
                    None,
                    today,
                    mouse,
                    list_area,
                    &mut hits.todo_boxes,
                    &mut hits.todo_rows,
                );
            }
        }
    });
    for (rect, _) in hits.todo_boxes.iter_mut().chain(&mut hits.todo_rows) {
        *rect = rect.intersect(list_area);
    }

    let tasks = &mut app.writing.tasks;
    tasks.max_scroll = (y + scroll + BOTTOM_ROOM - area.bottom()).max(0.0);
    tasks.hits = hits;
    // The list may have become shorter; what was beyond its end comes back on the next frame.
    if tasks.scroll > tasks.max_scroll {
        tasks.scroll = tasks.max_scroll;
        app.request_redraw();
    }
}
