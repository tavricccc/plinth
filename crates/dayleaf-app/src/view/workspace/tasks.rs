//! Every task of the notes, in groups by when it is due, with the finished ones folded away.

use dayleaf_i18n::t;
use dayleaf_markdown::todos::{Todo, sort_by_day};
use dayleaf_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::app::workspace::writing::{TasksHits, local_today};
use crate::icons::{self, UiIcon};
use crate::theme::{PAPER_MAX_WIDTH, RADIUS_ROW};
use crate::view::writing::page::{
    ENTRY_GAP, ENTRY_H, HEAD_H, HeadTools, LABEL_H, SMALL, draw_entry, draw_label, draw_none,
    draw_title, margin,
};
use crate::view::writing::tiles::{draw_chip, draw_thumb, flow_chips, measure_chip};
use crate::view::writing::todo_row::{BLEED, TodoRows};

/// Space between two groups.
const GROUP_GAP: f32 = 16.0;
const CHIP_ROW: f32 = 38.0;

/// Draw the Tasks page inside `app.layout.editor`.
pub(crate) fn draw(app: &mut App, frame: &mut Frame<'_>) {
    let area = app.layout.editor;
    app.writing.tasks.hits = TasksHits::default();
    if area.w <= 0.0 || area.h <= 0.0 {
        return;
    }
    let p = app.palette;
    let accent = app.active_accent();
    let mouse = app.page_mouse();
    let today = local_today();
    let mut hits = TasksHits::default();
    frame.rect(area, p.editor_bg);

    draw_title(app, frame, area, t!("writing-area-tasks"), "");
    if app.writing.index.has_inbox {
        hits.open_inbox_btn = HeadTools::new(area).icon(app, frame, UiIcon::FileText);
    }

    let x = area.x + margin(area);
    let w = (area.w - margin(area) * 2.0).clamp(1.0, PAPER_MAX_WIDTH);
    let bar = Rect::new(
        x - ENTRY_GAP,
        area.bottom() - ENTRY_GAP - ENTRY_H - 4.0,
        w + ENTRY_GAP * 2.0,
        ENTRY_H,
    );
    let list = Rect::new(
        area.x,
        area.y + HEAD_H,
        area.w,
        (bar.y - 8.0 - area.y - HEAD_H).max(0.0),
    );
    let scroll = app.writing.tasks.scroll;
    let mut y = list.y - scroll;

    // The todos behind the filter, by day; what was finished on this visit stays in its group.
    let filter = app.writing.tasks.tag_filter.clone();
    let ticked = &app.writing.tasks.ticked;
    let (mut done, mut open): (Vec<Todo>, Vec<Todo>) = (app.writing.index.todos.iter())
        .filter(|todo| filter.as_ref().is_none_or(|tag| todo.tags.contains(tag)))
        .cloned()
        .partition(|todo| todo.done && !ticked.contains(&todo.id));
    // By day alone: ticking one must not move it to the end of its day.
    sort_by_day(&mut open);
    open.sort_by_key(|todo| todo.day.map_or(i64::MAX, |day| day.to_days()));
    done.sort_by_key(|todo| std::cmp::Reverse(todo.day.map(|day| day.to_days())));
    let group = |todo: &Todo| match todo.day {
        Some(day) if day < today => t!("writing-tasks-late"),
        Some(day) if day == today => t!("writing-area-today"),
        Some(_) => t!("writing-tasks-next"),
        None => t!("writing-tasks-no-date"),
    };

    frame.within(list, |frame| {
        // Tags, in as many rows as they need.
        if !app.writing.index.tags.is_empty() {
            let tags = app.writing.index.tags.iter().cloned().map(Some);
            let chips: Vec<Option<String>> = std::iter::once(None).chain(tags).collect();
            let label = |tag: &Option<String>| match tag {
                Some(tag) => format!("#{tag}"),
                None => t!("writing-tasks-all").to_owned(),
            };
            let widths: Vec<f32> = (chips.iter())
                .map(|tag| measure_chip(frame, &label(tag), false).min(w))
                .collect();
            let (places, rows) = flow_chips(&widths, w);
            for ((tag, chip_w), (at, row)) in chips.into_iter().zip(widths).zip(places) {
                let chip = Rect::new(x + at, y + row as f32 * CHIP_ROW, chip_w, 30.0);
                let (chosen, over) = (filter == tag, chip.contains(mouse.0, mouse.1));
                draw_chip(
                    frame,
                    &p,
                    accent,
                    chip,
                    None,
                    &label(&tag),
                    chosen,
                    over,
                    list,
                );
                hits.tag_chips.push((chip.intersect(list), tag));
            }
            y += rows as f32 * CHIP_ROW + 4.0;
        }

        let rows = |on| TodoRows {
            today,
            on,
            x,
            w,
            clip: list,
        };
        let mut last = None;
        for todo in &open {
            let name = group(todo);
            if last != Some(name) {
                if last.is_some() {
                    y += GROUP_GAP;
                }
                draw_label(app, frame, x, y + 3.0, name, list);
                y += LABEL_H + 3.0;
                last = Some(name);
            }
            let on = todo.day.filter(|&day| day == today);
            y += rows(on).draw(app, frame, y, todo, &mut hits.todos);
        }
        if open.is_empty() {
            draw_none(app, frame, x, y, t!("writing-tasks-none"), list);
            y += 40.0;
        }
        if !done.is_empty() {
            y += GROUP_GAP;
            let shown = app.writing.tasks.shows_done;
            let row = Rect::new(x - BLEED, y, w + BLEED * 2.0, 34.0);
            if row.contains(mouse.0, mouse.1) {
                frame.rect_clipped(row, p.ink_wash(), RADIUS_ROW, list);
            }
            let turn = if shown {
                std::f32::consts::FRAC_PI_2
            } else {
                0.0
            };
            let at = (x + 9.5, y + 17.0);
            icons::chevron_turned(frame, at, 8.0, turn, p.text_muted, list);
            let title = t!("writing-tasks-done", count = done.len());
            let color = p.text_muted;
            frame.text(FontKind::Ui, SMALL, x + 30.0, y + 21.7, &title, color, list);
            hits.done_header = row.intersect(list);
            y += 36.0;
            if shown {
                for todo in &done {
                    y += rows(None).draw(app, frame, y, todo, &mut hits.todos);
                }
            }
        }
    });
    hits.todos.clip(list);

    let max = (y + scroll + 16.0 - list.bottom()).max(0.0);
    let tasks = &mut app.writing.tasks;
    tasks.max_scroll = max;
    tasks.hits = hits;
    // The list may have become shorter; what was beyond its end comes back on the next frame.
    if tasks.scroll > max {
        tasks.scroll = max;
        app.request_redraw();
    }
    draw_thumb(frame, &p, list, scroll, max);
    draw_entry(app, frame, bar);
}
