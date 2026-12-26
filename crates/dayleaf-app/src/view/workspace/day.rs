//! Daily page chrome: the week, the date with its todos and the switch between diary and quick
//! thoughts, and the stream of those thoughts.

mod thought;
use dayleaf_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::app::workspace::writing::{
    DAY_HEADER_TOP, DayPartState, DayViewHits, TODO_ROW_H, active_diary_day, local_today,
    to_simple_date,
};
use crate::icons::{self, Direction, UiIcon};
use crate::theme::{PAPER_MAX_WIDTH, R_CHIP};
use crate::view::workspace::area_bar::BOTTOM_ROOM;
use crate::view::workspace::calendar::{draw_compact_todo_row, todo_row_rect};
use crate::view::writing::day_picker::{day_picker_bounds, draw_day_picker};
use crate::view::writing::tiles::{
    draw_add_todo_row, draw_empty_message, draw_segment_button, draw_time_label,
    measure_segment_button,
};
use crate::view::writing::{BOLD, bold_text};

/// Height of the week above a daily page.
const WEEK_STRIP_H: f32 = 64.0;

/// Draw `WeekStrip` and (when in `Thoughts` part) the full `DayHeader` + `ThoughtsView` overlay
/// for an open daily note (`日記/YYYY-MM-DD.md`).
pub(crate) fn draw_day_chrome(app: &mut App, frame: &mut Frame<'_>) {
    app.writing.day.hits = DayViewHits::default();
    app.writing.day.day_picker_hits = Default::default();

    let Some(day) = active_diary_day(app) else {
        return;
    };
    if app.library_shown() || app.calendar_shown() || app.tasks_shown() {
        return;
    }

    let body = app.layout.editor;
    let area = app.layout.day_header;
    if area.w <= 0.0 || area.h <= 0.0 {
        return;
    }
    let p = app.palette;
    let accent = app.active_accent();
    let mouse = app.page_mouse();
    let today = local_today();

    let strip_w = PAPER_MAX_WIDTH.min((area.w - 32.0).max(0.0));
    let strip_x = area.x + (area.w - strip_w) * 0.5;
    let strip_rect = Rect::new(strip_x, area.y + 6.0, strip_w, WEEK_STRIP_H);

    frame.rect(area, p.editor_bg);
    if app.writing.day.part == DayPartState::Thoughts {
        frame.rect(body, p.editor_bg);
    }

    let mut hits = DayViewHits::default();

    // 1. The week, with the ones before and after it.
    let prev_btn = Rect::new(strip_x - 8.0, strip_rect.y + 18.0, 28.0, 28.0);
    let next_btn = Rect::new(strip_rect.right() - 20.0, prev_btn.y, 28.0, 28.0);

    for (btn, dir) in [(prev_btn, Direction::Left), (next_btn, Direction::Right)] {
        let hovered = btn.contains(mouse.0, mouse.1);
        if hovered {
            frame.rect_clipped(btn, p.ink_wash(), crate::theme::RADIUS_SMALL, area);
        }
        let color = if hovered { p.text } else { p.text_muted };
        icons::chevron(frame, (btn.x + 14.0, btn.y + 14.0), 8.0, dir, color, area);
    }
    hits.prev_week = prev_btn;
    hits.next_week = next_btn;

    let days_x = prev_btn.right() + 6.0;
    let days_w = (next_btn.x - 6.0 - days_x).max(0.0);
    let cell_w = days_w / 7.0;
    let week = day.week(app.writing.day.week_offset);

    for (i, d) in week.into_iter().enumerate() {
        let cell = Rect::new(
            days_x + i as f32 * cell_w,
            strip_rect.y,
            cell_w,
            WEEK_STRIP_H,
        );
        let cx = cell.x + cell.w * 0.5;
        let is_open = d == day;
        let is_today = d == today;
        let has_content = app.writing.index.written_days.contains(&d);

        let wd = d.weekday_short_zh_tw();
        let wdw = frame.measure(FontKind::Ui, 11.0, wd);
        frame.text(
            FontKind::Ui,
            11.0,
            cx - wdw * 0.5,
            cell.y + 13.0,
            wd,
            p.text_muted,
            strip_rect,
        );

        let num_cy = cell.y + 36.0;
        let r = (cell_w * 0.5).min(17.0);
        let circle = Rect::new(cx - r, num_cy - r, r * 2.0, r * 2.0);
        if is_open {
            frame.rect_clipped(circle, accent.soft, r, strip_rect);
        } else if cell.contains(mouse.0, mouse.1) {
            frame.rect_clipped(circle, p.ink_wash(), r, strip_rect);
        }

        let num = d.day.to_string();
        let x = cx - frame.measure(FontKind::Ui, 16.0, &num) * 0.5;
        if is_open || is_today {
            bold_text(frame, 16.0, x, num_cy + 5.5, &num, accent.text, strip_rect);
        } else {
            frame.text(
                FontKind::Ui,
                16.0,
                x,
                num_cy + 5.5,
                &num,
                p.text,
                strip_rect,
            );
        }

        if has_content && !is_open {
            frame.rect_clipped(
                Rect::new(cx - 2.0, cell.bottom() - 4.0, 4.0, 4.0),
                p.text_dim,
                2.0,
                strip_rect,
            );
        }
        hits.week_days.push((cell, d));
    }

    // 2. The date, which opens the calendar, and what of the day is shown below.
    let (col_x, col_inner_w) = (strip_x, strip_w.max(32.0));
    let header_y = strip_rect.bottom() + 6.0;
    let thoughts = app.writing.index.thoughts_on(day).to_vec();
    let diary_on = app.writing.day.part == DayPartState::Diary;
    let mut right = col_x + col_inner_w;
    for (title, count, selected, hit) in [
        ("隨手記", thoughts.len(), !diary_on, &mut hits.part_thoughts),
        ("日記", 0, diary_on, &mut hits.part_diary),
    ] {
        let w = measure_segment_button(frame, title, count);
        let button = Rect::new(right - w, header_y, w, 32.0);
        let hovered = button.contains(mouse.0, mouse.1);
        draw_segment_button(
            frame, &p, accent, button, title, count, selected, hovered, area,
        );
        *hit = button;
        right = button.x - 4.0;
    }

    let name = day.name_zh_tw(today);
    let weekday = day.weekday_zh_tw();
    let name_w = frame.measure_faux(FontKind::Ui, BOLD, 20.0, &name);
    let weekday_w = frame.measure(FontKind::Ui, 14.0, weekday) + 8.0;
    let room = right - 12.0 - col_x;
    let shows_weekday = name_w + weekday_w + 22.0 <= room;
    let title_w = name_w + if shows_weekday { weekday_w } else { 0.0 } + 22.0;
    let picker_btn = Rect::new(col_x - 8.0, header_y, title_w.min(room) + 12.0, 32.0);
    let hovered = picker_btn.contains(mouse.0, mouse.1);
    if hovered {
        frame.rect_clipped(picker_btn, p.ink_wash(), R_CHIP, area);
    }
    let baseline = header_y + 23.0;
    let mut end = bold_text(frame, 20.0, col_x, baseline, &name, p.text, picker_btn);
    if shows_weekday {
        let color = if day == today {
            accent.text
        } else {
            p.text_muted
        };
        end = frame.text(
            FontKind::Ui,
            14.0,
            end + 8.0,
            baseline,
            weekday,
            color,
            area,
        );
    }
    let color = if hovered { p.text } else { p.text_muted };
    let at = (end + 11.0, header_y + 17.0);
    icons::chevron(frame, at, 6.0, Direction::Down, color, picker_btn);
    hits.day_picker_btn = picker_btn;

    // 3. What there is to do, and room for one more.
    let todos = app.day_header_todos(day, today);
    let top = area.y + DAY_HEADER_TOP;
    let add = todo_row_rect(col_x, area.bottom() - 10.0 - TODO_ROW_H, col_inner_w);
    draw_add_todo_row(frame, &p, add, add.contains(mouse.0, mouse.1), area);
    hits.add_task_btn = add;
    let list = Rect {
        h: (add.y - top).max(0.0),
        ..todo_row_rect(col_x, top, col_inner_w)
    };
    hits.todo_clip = list;
    hits.todo_max_scroll = (todos.len() as f32 * TODO_ROW_H - list.h).max(0.0);
    app.writing.day.todo_scroll = app.writing.day.todo_scroll.min(hits.todo_max_scroll);
    if list.h > 0.0 {
        frame.within(list, |frame| {
            for (index, todo) in todos.iter().enumerate() {
                let y = top + index as f32 * TODO_ROW_H - app.writing.day.todo_scroll;
                if y + TODO_ROW_H <= top || y >= list.bottom() {
                    continue;
                }
                let row = Rect::new(list.x, y, list.w, TODO_ROW_H);
                draw_compact_todo_row(
                    frame,
                    &p,
                    accent,
                    row,
                    todo,
                    Some(day),
                    today,
                    mouse,
                    list,
                    &mut hits.todo_boxes,
                    &mut hits.todo_rows,
                );
            }
        });
        for (rect, _) in hits.todo_boxes.iter_mut().chain(&mut hits.todo_rows) {
            *rect = rect.intersect(list);
        }
        if hits.todo_max_scroll > 0.0 {
            let h = (list.h * list.h / (list.h + hits.todo_max_scroll)).max(4.0);
            let y = top + (list.h - h) * app.writing.day.todo_scroll / hits.todo_max_scroll;
            frame.rect_clipped(
                Rect::new(list.right() - 3.0, y, 3.0, h),
                p.text_muted,
                1.5,
                list,
            );
        }
    }
    if !diary_on {
        let scroll = app.writing.day.thoughts_scroll.max(0.0);
        let mut y = body.y + 18.0 - scroll;
        frame.within(body, |frame| {
            if thoughts.is_empty() {
                draw_empty_message(
                    frame,
                    &p,
                    Rect::new(body.x, y + 40.0, body.w, 160.0),
                    UiIcon::Pencil,
                    "還沒有隨手記",
                );
                app.writing.day.thoughts_max_scroll = (y + scroll + 200.0 - body.bottom()).max(0.0);
            } else {
                for thought in thoughts.iter().rev() {
                    let lines: Vec<_> = thought.text.lines().map(thought::Line::new).collect();
                    let lines: Vec<_> = lines
                        .iter()
                        .flat_map(|line| {
                            line.wrap(col_inner_w, |s| frame.measure(FontKind::Body, 15.0, s))
                        })
                        .collect();
                    let line_count = lines.len().max(1);
                    let row_h = line_count as f32 * 22.0 + 22.0;
                    let card = Rect::new(col_x - 12.0, y - 8.0, col_inner_w + 24.0, row_h + 12.0);
                    if card.bottom() >= body.y && card.y <= body.bottom() {
                        if card.contains(mouse.0, mouse.1) {
                            frame.rect_clipped(card, p.ink_wash(), 12.0, body);
                        }
                        for (li, line) in lines.into_iter().enumerate() {
                            let top = y + li as f32 * 22.0;
                            if top + 22.0 < body.y || top > body.bottom() {
                                continue;
                            }
                            let mut x = col_x;
                            for (text, url) in line {
                                let width = frame.measure(FontKind::Body, 15.0, text);
                                let color = if let Some(url) = url {
                                    hits.links.push((
                                        Rect::new(x, top, width, 22.0).intersect(body),
                                        url.to_owned(),
                                    ));
                                    p.accent
                                } else {
                                    p.text
                                };
                                frame.text(FontKind::Body, 15.0, x, top + 16.0, text, color, body);
                                x += width;
                            }
                        }
                        if let Some(time) = &thought.time {
                            draw_time_label(
                                frame,
                                &p,
                                (col_x, y + line_count as f32 * 22.0 + 14.0),
                                time,
                                body,
                            );
                        }
                        hits.thoughts.push((card.intersect(body), thought.clone()));
                    }
                    y += row_h + 18.0;
                }
                let total = (y + scroll) - body.y + BOTTOM_ROOM;
                app.writing.day.thoughts_max_scroll = (total - body.h).max(0.0);
            }
        });
    }

    app.writing.day.thoughts_scroll = app
        .writing
        .day
        .thoughts_scroll
        .min(app.writing.day.thoughts_max_scroll);
    // Optional DayPicker popover below the date.
    if let Some((year, month)) = app.writing.day.day_picker {
        let within = Rect::new(area.x, area.y, area.w, body.bottom() - area.y);
        let bounds = day_picker_bounds(col_x, picker_btn, within, (year, month));
        app.writing.day.day_picker_hits = draw_day_picker(
            frame,
            &p,
            accent,
            bounds,
            (year, month),
            to_simple_date(today),
            Some(to_simple_date(day)),
            Some(app.mouse()),
        );
    }

    app.writing.day.hits = hits;
}
