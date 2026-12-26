//! Calendar timeline view: past month `DayCard` grids, Today hero section, and upcoming days.

use std::collections::{BTreeMap, HashSet};

use dayleaf_markdown::daily::{DateKey, DayPart, day_path};
use dayleaf_markdown::todos::due_on;
use dayleaf_markdown::web_link::WebLink;
use dayleaf_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::app::workspace::writing::{CalendarHits, TODO_ROW_H, local_today, to_simple_date};
use crate::icons::{self, UiIcon};
use crate::theme::{PAPER_MAX_WIDTH, R_CARD, R_CHIP, R_DAYCARD, R_PILL};
use crate::view::workspace::area_bar::BOTTOM_ROOM;
use crate::view::writing::bold_text;
use crate::view::writing::day_picker::{day_picker_bounds, draw_day_picker};
use crate::view::writing::paper::{draw_paper, draw_paper_with_blur};
use crate::view::writing::tiles::{
    draw_add_task_button, draw_add_todo_row, draw_divider, draw_time_label, draw_todo_box,
    truncate_to_width,
};

/// Space above the first line.
const TOP: f32 = 20.0;

/// Draw the full Calendar timeline inside `app.layout.editor`.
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

    let mut hits = CalendarHits::default();

    // One text column for dates, cards and todos, the same as a note.
    let inner_w = PAPER_MAX_WIDTH.min((area.w - 48.0).max(260.0));
    let inner_x = area.x + (area.w - inner_w) * 0.5;

    let body = area;

    // Collect past written days grouped by previous months vs this month so far.
    let month_start = today.start_of_month();
    let mut prev_months: BTreeMap<DateKey, Vec<DateKey>> = BTreeMap::new();
    let mut this_month_past: Vec<DateKey> = Vec::new();
    for &day in &app.writing.index.written_days {
        if day < month_start {
            prev_months
                .entry(day.start_of_month())
                .or_default()
                .push(day);
        } else if day < today {
            this_month_past.push(day);
        }
    }

    // Determine how many upcoming days to show (at least 365, or up to latest open task).
    let max_due = app
        .writing
        .index
        .todos
        .iter()
        .filter(|t| !t.done)
        .filter_map(|t| t.day)
        .max();
    let upcoming_count: i64 = max_due.map(|d| today.days_until(d)).unwrap_or(0).max(365);

    // Pre-compute layout height of past sections so we can anchor `scroll` at Today on first open.
    let grid_x = inner_x;
    let grid_w = inner_w;
    let card_gap = 8.0;
    let cols = ((grid_w + card_gap) / (108.0 + card_gap)).floor().max(2.0) as usize;
    let card_w = ((grid_w - card_gap * (cols - 1) as f32) / cols as f32).max(86.0);
    let card_h = 76.0;

    let section_height = |count: usize| -> f32 {
        let rows = count.div_ceil(cols);
        30.0 + 14.0 + rows as f32 * (card_h + card_gap) + 32.0
    };

    let mut past_total_h = 6.0;
    for days in prev_months.values() {
        past_total_h += section_height(days.len());
    }
    if !this_month_past.is_empty() {
        past_total_h += section_height(this_month_past.len()) + 12.0;
    }

    app.writing.calendar.today_y = past_total_h;
    if app.writing.calendar.needs_anchor_today {
        app.writing.calendar.scroll = past_total_h;
        app.writing.calendar.needs_anchor_today = false;
    }

    let scroll = app.writing.calendar.scroll.max(0.0);
    let empty_ticked = HashSet::new();
    let today_diary_path = day_path(today, DayPart::Diary);
    let today_todos: Vec<_> = due_on(&app.writing.index.todos, today, &empty_ticked, today)
        .into_iter()
        .filter(|t| t.note != today_diary_path)
        .collect();
    let today_thoughts = app.writing.index.thoughts_on(today).to_vec();

    // Paint inside `body`.
    let mut y = body.y + TOP - scroll;

    frame.within(body, |frame| {
        // 1. Previous months.
        for (&m_start, days) in &prev_months {
            let h = section_height(days.len());
            if y + h >= body.y && y <= body.bottom() {
                draw_past_group(
                    app,
                    frame,
                    &m_start.month_zh_tw(today),
                    days,
                    today,
                    (inner_x, inner_w),
                    (grid_x, cols, card_w, card_h, card_gap),
                    y,
                    body,
                    mouse,
                    &mut hits,
                );
            }
            y += h;
        }

        // 2. This month so far (before today).
        if !this_month_past.is_empty() {
            let yesterday = today.add_days(-1);
            let title = if month_start == yesterday {
                month_start.name_zh_tw(today)
            } else {
                format!(
                    "{} – {}",
                    month_start.name_zh_tw(today),
                    yesterday.name_zh_tw(today)
                )
            };
            let h = section_height(this_month_past.len());
            if y + h >= body.y && y <= body.bottom() {
                draw_past_group(
                    app,
                    frame,
                    &title,
                    &this_month_past,
                    today,
                    (inner_x, inner_w),
                    (grid_x, cols, card_w, card_h, card_gap),
                    y,
                    body,
                    mouse,
                    &mut hits,
                );
            }
            y += h + 12.0;
        }

        // 3. Today hero section.
        let today_header_h = 46.0;
        if y + today_header_h >= body.y && y <= body.bottom() {
            let name = today.name_zh_tw(today);
            bold_text(frame, 20.0, inner_x, y + 18.0, &name, p.text, body);
            let today_word = "今天";
            let tw = frame.measure(FontKind::Ui, 14.0, today_word);
            frame.text(
                FontKind::Ui,
                14.0,
                inner_x,
                y + 38.0,
                today_word,
                accent.text,
                body,
            );
            let sub = format!(" · {}", today.weekday_zh_tw());
            frame.text(
                FontKind::Ui,
                14.0,
                inner_x + tw,
                y + 38.0,
                &sub,
                p.text_muted,
                body,
            );
        }
        y += today_header_h + 12.0;

        // Today Diary Card.
        let excerpt: Vec<&str> = app
            .writing
            .index
            .diary_excerpts
            .get(&today)
            .map(|text| text.lines().take(3).collect())
            .unwrap_or_default();
        let diary_h = if excerpt.is_empty() {
            46.0
        } else {
            52.0 + excerpt.len() as f32 * 22.0
        };
        let diary_card = Rect::new(inner_x, y, inner_w, diary_h);
        if diary_card.bottom() >= body.y && diary_card.y <= body.bottom() {
            draw_paper(frame, &p, diary_card, R_CARD, p.editor_bg);
            if diary_card.contains(mouse.0, mouse.1) {
                frame.rect_clipped(diary_card, p.ink_wash(), R_CARD, diary_card);
            }
            icons::ui(
                frame,
                UiIcon::BookClosed,
                (diary_card.x + 23.0, diary_card.y + 23.0),
                14.0,
                p.text_muted,
                diary_card,
            );
            frame.text(
                FontKind::Ui,
                13.0,
                diary_card.x + 36.0,
                diary_card.y + 27.0,
                "日記",
                p.text_muted,
                diary_card,
            );
            for (i, line) in excerpt.iter().enumerate() {
                let fit = truncate_to_width(frame, FontKind::Body, 14.0, line, diary_card.w - 32.0);
                frame.text(
                    FontKind::Body,
                    14.0,
                    diary_card.x + 16.0,
                    diary_card.y + 54.0 + i as f32 * 22.0,
                    &fit,
                    p.text,
                    diary_card,
                );
            }
            hits.open_days.push((diary_card, today, DayPart::Diary));
        }
        y += diary_card.h + 10.0;

        // Today Thoughts Card (if any thoughts exist today).
        if !today_thoughts.is_empty() {
            let shown: Vec<_> = today_thoughts.iter().rev().take(2).collect();
            let card_h = 52.0 + shown.len() as f32 * 28.0;
            let t_card = Rect::new(inner_x, y, inner_w, card_h);
            if t_card.bottom() >= body.y && t_card.y <= body.bottom() {
                draw_paper(frame, &p, t_card, R_CARD, p.editor_bg);
                if t_card.contains(mouse.0, mouse.1) {
                    frame.rect_clipped(t_card, p.ink_wash(), R_CARD, t_card);
                }
                icons::ui(
                    frame,
                    UiIcon::Pencil,
                    (t_card.x + 23.0, t_card.y + 23.0),
                    14.0,
                    p.text_muted,
                    t_card,
                );
                frame.text(
                    FontKind::Ui,
                    13.0,
                    t_card.x + 36.0,
                    t_card.y + 27.0,
                    "隨手記",
                    p.text_muted,
                    t_card,
                );
                for (i, thought) in shown.iter().enumerate() {
                    let base = t_card.y + 56.0 + i as f32 * 28.0;
                    let first = thought.text.lines().next().unwrap_or_default();
                    let first =
                        WebLink::parse(first).map_or(first, |link| &first[link.title_range]);
                    let time_w = thought
                        .time
                        .as_deref()
                        .map_or(0.0, |time| frame.measure(FontKind::Ui, 12.0, time));
                    let max = t_card.w - 32.0 - time_w - 12.0;
                    let fit = truncate_to_width(frame, FontKind::Body, 14.0, first, max);
                    frame.text(
                        FontKind::Body,
                        14.0,
                        t_card.x + 16.0,
                        base,
                        &fit,
                        p.text,
                        t_card,
                    );
                    if let Some(time) = &thought.time {
                        draw_time_label(
                            frame,
                            &p,
                            (t_card.right() - 16.0 - time_w, base),
                            time,
                            t_card,
                        );
                    }
                }
                hits.open_days.push((t_card, today, DayPart::Thoughts));
            }
            y += card_h + 10.0;
        }

        // Today Todos.
        for todo in &today_todos {
            let row = todo_row_rect(inner_x, y, inner_w);
            if row.bottom() >= body.y && row.y <= body.bottom() {
                draw_compact_todo_row(
                    frame,
                    &p,
                    accent,
                    row,
                    todo,
                    Some(today),
                    today,
                    mouse,
                    body,
                    &mut hits.todo_boxes,
                    &mut hits.todo_rows,
                );
            }
            y += TODO_ROW_H;
        }
        let row = todo_row_rect(inner_x, y, inner_w);
        if row.bottom() >= body.y && row.y <= body.bottom() {
            draw_add_todo_row(frame, &p, row, row.contains(mouse.0, mouse.1), body);
            hits.add_task_days.push((row, today));
        }
        y += TODO_ROW_H + 24.0;

        // 4. Upcoming days: each as tall as its content, only visible ones drawn.
        let mut todo_counts: BTreeMap<DateKey, usize> = BTreeMap::new();
        for todo in &app.writing.index.todos {
            if let Some(day) = todo.day
                && !todo.done
                && day > today
            {
                *todo_counts.entry(day).or_default() += 1;
            }
        }
        let upcoming_start_y = y;
        let mut dy = upcoming_start_y;
        for offset in 0..upcoming_count {
            let day = today.add_days(offset + 1);
            let todo_count = todo_counts.get(&day).copied().unwrap_or(0);
            let has_excerpt = app.writing.index.diary_excerpts.contains_key(&day);
            let rows = todo_count.max(usize::from(has_excerpt));
            let day_h = 34.0 + rows as f32 * TODO_ROW_H + 14.0;
            if dy > body.bottom() {
                dy += day_h;
                continue;
            }
            if dy + day_h < body.y {
                dy += day_h;
                continue;
            }
            let title_row = Rect {
                h: 27.0,
                ..todo_row_rect(inner_x, dy, inner_w)
            };
            let title_hovered = title_row.contains(mouse.0, mouse.1);
            if title_hovered {
                frame.rect_clipped(title_row, p.ink_wash(), crate::theme::RADIUS_SMALL, body);
            }
            let date_name = day.name_zh_tw(today);
            let name_w =
                bold_text(frame, 14.0, inner_x, dy + 18.0, &date_name, p.text, body) - inner_x;
            let sub = if offset == 0 {
                format!("  明天 · {}", day.weekday_zh_tw())
            } else {
                format!("  {}", day.weekday_zh_tw())
            };
            frame.text(
                FontKind::Ui,
                13.0,
                inner_x + name_w,
                dy + 18.0,
                &sub,
                p.text_muted,
                body,
            );
            hits.open_days.push((title_row, day, DayPart::Diary));

            let plus_cx = inner_x + inner_w - 11.0;
            let plus_cy = dy + 13.0;
            let plus_hit = Rect::new(plus_cx - 15.0, plus_cy - 15.0, 30.0, 30.0);
            if title_hovered || plus_hit.contains(mouse.0, mouse.1) {
                draw_add_task_button(
                    frame,
                    &p,
                    (plus_cx, plus_cy),
                    plus_hit.contains(mouse.0, mouse.1),
                    body,
                );
            }
            hits.add_task_days.push((plus_hit, day));

            draw_divider(frame, &p, inner_x, dy + 28.0, inner_w, body);

            let mut row_y = dy + 34.0;
            if todo_count > 0 {
                for todo in due_on(&app.writing.index.todos, day, &empty_ticked, today) {
                    let trow = todo_row_rect(inner_x, row_y, inner_w);
                    draw_compact_todo_row(
                        frame,
                        &p,
                        accent,
                        trow,
                        &todo,
                        Some(day),
                        today,
                        mouse,
                        body,
                        &mut hits.todo_boxes,
                        &mut hits.todo_rows,
                    );
                    row_y += TODO_ROW_H;
                }
            } else if let Some(excerpt) = app.writing.index.diary_excerpts.get(&day) {
                let first_line = excerpt.lines().next().unwrap_or_default();
                let fit = truncate_to_width(frame, FontKind::Body, 13.0, first_line, inner_w);
                frame.text(
                    FontKind::Body,
                    13.0,
                    inner_x,
                    row_y + 22.0,
                    &fit,
                    p.text_muted,
                    body,
                );
            }
            dy += day_h;
        }

        let total_content = (dy - (body.y - scroll)) + BOTTOM_ROOM;
        app.writing.calendar.max_scroll = (total_content - body.h).max(0.0);
    });

    // The page may have become shorter; what was beyond its end comes back on the next frame.
    let calendar = &mut app.writing.calendar;
    if calendar.scroll > calendar.max_scroll {
        calendar.scroll = calendar.max_scroll;
        app.request_redraw();
    }

    // The way to any other day stays in the corner, over what scrolls beneath it.
    let picker_btn = Rect::new(inner_x + inner_w - 30.0, area.y + 18.0, 30.0, 30.0);
    let hovered = picker_btn.contains(mouse.0, mouse.1);
    frame.rect_clipped(picker_btn.inset(-6.0, -2.0), p.editor_bg, R_CHIP, area);
    if hovered {
        frame.rect_clipped(picker_btn, p.ink_wash(), R_CHIP, area);
    }
    let center = (picker_btn.x + 15.0, picker_btn.y + 15.0);
    let color = if hovered { p.text } else { p.text_muted };
    icons::ui(frame, UiIcon::Calendar, center, 16.0, color, area);
    hits.day_picker_btn = picker_btn;

    // Optional DayPicker popover below its button.
    app.writing.calendar.day_picker_hits = Default::default();
    if let Some((year, month)) = app.writing.calendar.day_picker {
        let x = picker_btn.right() - 320.0;
        let bounds = day_picker_bounds(x, picker_btn, area, (year, month));
        app.writing.calendar.day_picker_hits = draw_day_picker(
            frame,
            &p,
            accent,
            bounds,
            (year, month),
            to_simple_date(today),
            None,
            Some(app.mouse()),
        );
    }

    app.writing.calendar.hits = hits;
}

#[allow(clippy::too_many_arguments)]
fn draw_past_group(
    app: &App,
    frame: &mut Frame<'_>,
    title: &str,
    days: &[DateKey],
    today: DateKey,
    (inner_x, inner_w): (f32, f32),
    (grid_x, cols, card_w, card_h, card_gap): (f32, usize, f32, f32, f32),
    top_y: f32,
    clip: Rect,
    mouse: (f32, f32),
    hits: &mut CalendarHits,
) {
    let p = &app.palette;
    bold_text(frame, 14.0, inner_x, top_y + 18.0, title, p.text, clip);
    draw_divider(frame, p, inner_x, top_y + 28.0, inner_w, clip);

    let grid_y = top_y + 42.0;
    for (i, &day) in days.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let rect = Rect::new(
            grid_x + col as f32 * (card_w + card_gap),
            grid_y + row as f32 * (card_h + card_gap),
            card_w,
            card_h,
        );
        if rect.bottom() < clip.y || rect.y > clip.bottom() {
            continue;
        }
        draw_paper_with_blur(frame, p, rect, R_DAYCARD, p.editor_bg, 10.0);
        if rect.contains(mouse.0, mouse.1) {
            frame.rect_clipped(rect, p.ink_wash(), R_DAYCARD, rect);
        }
        let label = day.past_label_zh_tw(today);
        let fit_label = truncate_to_width(frame, FontKind::Body, 12.0, &label, rect.w - 20.0);
        frame.text(
            FontKind::Body,
            12.0,
            rect.x + 10.0,
            rect.y + 20.0,
            &fit_label,
            p.text,
            rect,
        );
        let excerpt = app.writing.index.day_excerpt(day);
        for (li, line) in excerpt.lines().take(3).enumerate() {
            let fit = truncate_to_width(frame, FontKind::Body, 9.0, line, rect.w - 20.0);
            let alpha = match li {
                0 => 0.72,
                1 => 0.54,
                _ => 0.30,
            };
            frame.text(
                FontKind::Body,
                9.0,
                rect.x + 10.0,
                rect.y + 36.0 + li as f32 * 12.0,
                &fit,
                p.text.alpha(alpha),
                rect,
            );
        }
        hits.open_days.push((rect, day, DayPart::Diary));
    }
}

/// Space between the edge of a todo row and its checkbox, so the hover background can reach past
/// the text column while the box itself stays on it.
const TODO_ROW_BLEED: f32 = 9.0;

/// The row of a todo in the text column `(x, w)`.
pub(crate) fn todo_row_rect(x: f32, y: f32, w: f32) -> Rect {
    Rect::new(x - TODO_ROW_BLEED, y, w + TODO_ROW_BLEED * 2.0, TODO_ROW_H)
}

/// Draw a reusable `TodoRow` (used by Calendar, Tasks, and `DayHeader`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_compact_todo_row(
    frame: &mut Frame<'_>,
    p: &crate::theme::Palette,
    accent: dayleaf_theme::Accent,
    rect: Rect,
    todo: &dayleaf_markdown::todos::Todo,
    context_day: Option<DateKey>,
    today: DateKey,
    mouse: (f32, f32),
    clip: Rect,
    box_hits: &mut Vec<(Rect, dayleaf_markdown::todos::Todo)>,
    row_hits: &mut Vec<(Rect, dayleaf_markdown::todos::Todo)>,
) {
    let hovered = rect.contains(mouse.0, mouse.1);
    if hovered {
        frame.rect_clipped(rect, p.ink_wash(), crate::theme::RADIUS_SMALL, clip);
    }
    let box_rect = Rect::new(rect.x, rect.y, 36.0, rect.h);
    draw_todo_box(
        frame,
        p,
        accent,
        (box_rect.x + 18.0, box_rect.y + 18.0),
        todo.done,
        clip,
    );
    box_hits.push((box_rect, todo.clone()));

    // Trailing tag pills (up to 2 + `+N`).
    let mut right_edge = rect.right() - TODO_ROW_BLEED;
    if !todo.tags.is_empty() {
        let mut labels: Vec<String> = todo.tags.iter().take(2).cloned().collect();
        if todo.tags.len() > 2 {
            labels.push(format!("+{}", todo.tags.len() - 2));
        }
        let opacity = if todo.done { 0.55 } else { 1.0 };
        frame.with_opacity(opacity, |frame| {
            for label in labels.iter().rev() {
                let fit = truncate_to_width(frame, FontKind::Ui, 11.0, label, 88.0);
                let tw = frame.measure(FontKind::Ui, 11.0, &fit);
                let pw = (tw + 12.0).min(100.0);
                let pill = Rect::new(right_edge - pw, rect.y + 8.0, pw, 20.0);
                frame.rect_clipped(pill, p.ink_wash(), R_PILL, clip);
                frame.text(
                    FontKind::Ui,
                    11.0,
                    pill.x + 6.0,
                    pill.y + 14.0,
                    &fit,
                    p.text_muted,
                    clip,
                );
                right_edge -= pw + 5.0;
            }
        });
    }

    // Due date, when it is not the day the row is listed under.
    if let Some(d) = todo.day.filter(|&d| context_day != Some(d)) {
        let label = d.label_zh_tw(today);
        let color = if todo.done {
            p.text_muted
        } else if todo.is_late(today) {
            p.late_color()
        } else if d == today {
            accent.text
        } else {
            p.text_muted
        };
        let w = frame.measure(FontKind::Ui, 13.0, &label);
        let x = right_edge - w - if todo.tags.is_empty() { 0.0 } else { 5.0 };
        frame.text(FontKind::Ui, 13.0, x, rect.y + 22.5, &label, color, clip);
        right_edge = x - 5.0;
    }

    let text_x = box_rect.right() + 2.0;
    let text_max = (right_edge - text_x - 8.0).max(40.0);
    let fg = if todo.done { p.text_dim } else { p.text };
    let fit_text = truncate_to_width(frame, FontKind::Body, 14.0, &todo.text, text_max);
    let baseline = rect.y + 23.0;
    let text_end = frame.text(FontKind::Body, 14.0, text_x, baseline, &fit_text, fg, clip);
    if todo.done {
        frame.rect_clipped(
            Rect::new(text_x, baseline - 5.0, (text_end - text_x).max(0.0), 1.0),
            p.text_dim,
            0.0,
            clip,
        );
    }

    let body_rect = Rect::new(text_x, rect.y, (rect.right() - text_x).max(0.0), rect.h);
    row_hits.push((body_rect, todo.clone()));
}
