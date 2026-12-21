//! Tasks view: date-sorted open tasks with horizontal tag filter chips and inline desktop editing
//! (`docs/windows-redesign-plan.md` §4.4.3).

use plinth_markdown::todos::sort_by_day;
use plinth_render::{FontKind, Frame, Rect};

use crate::app::workspace::writing::{TasksHits, local_today};
use crate::app::{App, Focus};
use crate::icons::{self, UiIcon};
use crate::theme::{PAPER_MAX_WIDTH, R_TILE};
use crate::view::workspace::calendar::draw_compact_todo_row;
use crate::view::writing::tiles::{draw_chip, draw_empty_message, measure_chip};

/// Draw the full Tasks page inside `app.layout.editor`.
pub(crate) fn draw(app: &mut App, frame: &mut Frame<'_>) {
    let area = app.layout.editor;
    if area.w <= 0.0 || area.h <= 0.0 {
        return;
    }
    let p = app.palette;
    let accent = app.active_accent();
    let mouse = app.mouse();
    let today = local_today();

    frame.rect(area, p.frame_bg);

    let col_w = PAPER_MAX_WIDTH.min((area.w - 32.0).max(280.0));
    let col_x = area.x + (area.w - col_w) * 0.5;
    let pad_x = 16.0;
    let inner_x = col_x + pad_x;
    let inner_w = (col_w - pad_x * 2.0).max(160.0);

    let mut hits = TasksHits::default();

    // Header (height 56): "待辦" title + Search + optional "打開待辦筆記" button.
    let header_h = 56.0;
    frame.text(
        FontKind::Body,
        20.0,
        inner_x,
        area.y + 34.0,
        "待辦",
        p.text,
        area,
    );
    let mut rx = inner_x + inner_w - 28.0;
    if app.writing.index.has_inbox {
        let more_btn = Rect::new(rx, area.y + 14.0, 28.0, 28.0);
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
        rx -= 34.0;
    }
    let search_btn = Rect::new(rx, area.y + 14.0, 28.0, 28.0);
    if search_btn.contains(mouse.0, mouse.1) {
        frame.rect_clipped(search_btn, p.ink_wash(), 8.0, area);
    }
    icons::ui(
        frame,
        UiIcon::Search,
        (search_btn.x + 14.0, search_btn.y + 14.0),
        15.0,
        p.text_muted,
        area,
    );
    hits.search_btn = search_btn;

    let mut y = area.y + header_h;

    // Horizontal tag filter chip strip.
    if !app.writing.index.tags.is_empty() {
        let mut cx = inner_x;
        let all_w = measure_chip(frame, "全部", false);
        let all_r = Rect::new(cx, y + 2.0, all_w, 30.0);
        draw_chip(
            frame,
            &p,
            accent,
            all_r,
            None,
            "全部",
            app.writing.tasks.tag_filter.is_none(),
            all_r.contains(mouse.0, mouse.1),
            area,
        );
        hits.tag_chips.push((all_r, None));
        cx += all_w + 8.0;

        for tag in &app.writing.index.tags {
            let w = measure_chip(frame, tag, false);
            if cx + w > inner_x + inner_w {
                break;
            }
            let r = Rect::new(cx, y + 2.0, w, 30.0);
            let is_on = app.writing.tasks.tag_filter.as_deref() == Some(tag.as_str());
            draw_chip(
                frame,
                &p,
                accent,
                r,
                None,
                tag,
                is_on,
                r.contains(mouse.0, mouse.1),
                area,
            );
            hits.tag_chips.push((r, Some(tag.clone())));
            cx += w + 8.0;
        }
        y += 44.0;
    }

    let list_area = Rect::new(area.x, y, area.w, (area.bottom() - y).max(0.0));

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
        draw_empty_message(frame, &p, list_area, UiIcon::SquareCheck, "沒有待辦");
        app.writing.tasks.max_scroll = 0.0;
        app.writing.tasks.hits = hits;
        return;
    }

    let scroll = app.writing.tasks.scroll.max(0.0);
    let mut row_y = list_area.y - scroll;
    let editing_id = app
        .writing
        .tasks
        .editing
        .as_ref()
        .map(|(t, _)| t.id.clone());

    let mut total_h = 0.0;
    frame.within(list_area, |frame| {
        for (idx, todo) in visible.iter().enumerate() {
            let has_date = todo.day.is_some();
            let row_h = if has_date { 48.0 } else { 38.0 };
            let row = Rect::new(inner_x, row_y, inner_w, row_h);
            if row.bottom() >= list_area.y && row.y <= list_area.bottom() {
                if app.writing.tasks.selected == Some(idx) {
                    frame.rect_clipped(row, accent.soft, 8.0, list_area);
                }
                if editing_id.as_deref() == Some(todo.id.as_str()) {
                    if let Some((_, mut field)) = app.writing.tasks.editing.take() {
                        let edit_box = Rect::new(row.x + 36.0, row.y + 4.0, row.w - 44.0, 30.0);
                        frame.rect_clipped(edit_box, p.popup_bg, R_TILE, list_area);
                        let caret = crate::view::draw_bar_field(
                            app,
                            frame,
                            edit_box.inset(8.0, 0.0),
                            &mut field,
                            "輸入待辦內容…",
                            app.focus == Focus::TaskInline,
                        );
                        if caret.is_some() {
                            app.ime.cursor = caret;
                        }
                        app.writing.tasks.editing = Some((todo.clone(), field));
                    }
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
            row_y += row_h + 4.0;
            total_h += row_h + 4.0;
        }
    });

    app.writing.tasks.max_scroll = (total_h + 48.0 - list_area.h).max(0.0);
    app.writing.tasks.hits = hits;
}
