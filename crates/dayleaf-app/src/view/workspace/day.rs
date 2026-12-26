//! An open day: its week above the diary, and the panel with its tasks and thoughts.

mod thought;

use dayleaf_i18n::t;
use dayleaf_markdown::daily::DateKey;
use dayleaf_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::app::workspace::writing::{DayViewHits, active_diary_day, local_today};
use crate::icons::Direction;
use crate::theme::{R_DAYCARD, R_PANEL, RADIUS_ROW};
use crate::view::writing::page::{
    ENTRY_GAP, ENTRY_H, HEAD_H, HeadTools, LABEL_H, NARROW, SMALL, TEXT, draw_arrow, draw_entry,
    draw_label, draw_none, draw_title, margin, week_height,
};
use crate::view::writing::todo_row::{BLEED, TodoRows};
use crate::view::writing::{BOLD, bold_text};

const THOUGHT_LINE: f32 = 23.0;
const TIME_W: f32 = 50.0;

pub(crate) fn draw(app: &mut App, frame: &mut Frame<'_>) {
    app.writing.day.hits = DayViewHits::default();
    let area = app.layout.day_header;
    let Some(day) = active_diary_day(app).filter(|_| area.h > 0.0) else {
        return;
    };
    let mut hits = DayViewHits::default();
    frame.rect(area, app.palette.editor_bg);
    let today = local_today();

    draw_title(
        app,
        frame,
        area,
        &day.name_zh_tw(today),
        day.weekday_zh_tw(),
    );
    if day != today {
        let title = t!("writing-back-to-today");
        hits.back_to_today = HeadTools::new(area).chip(app, frame, title);
    }
    draw_week(app, frame, area, day, today, &mut hits);
    draw_panel(app, frame, day, today, &mut hits);
    app.writing.day.hits = hits;
}

fn draw_week(
    app: &App,
    frame: &mut Frame<'_>,
    area: Rect,
    day: DateKey,
    today: DateKey,
    hits: &mut DayViewHits,
) {
    let p = &app.palette;
    let accent = app.active_accent();
    let mouse = app.page_mouse();
    let narrow = area.w < NARROW;
    let (y, h) = (area.y + HEAD_H, week_height(area.w));
    let (side, arrow, gap) = if narrow {
        (margin(area) - 8.0, 22.0, 3.0)
    } else {
        (margin(area) - 8.0, 30.0, 6.0)
    };
    hits.prev_week = Rect::new(area.x + side, y, arrow, h);
    hits.next_week = Rect::new(area.right() - side - arrow, y, arrow, h);
    draw_arrow(app, frame, hits.prev_week, Direction::Left);
    draw_arrow(app, frame, hits.next_week, Direction::Right);

    let left = hits.prev_week.right() + gap;
    let cell_w = (hits.next_week.x - left) / 7.0;
    for (i, d) in day
        .week(app.writing.day.week_offset)
        .into_iter()
        .enumerate()
    {
        let cell = Rect::new(left + i as f32 * cell_w, y, (cell_w - gap).max(1.0), h);
        let shown = d == day;
        let written = app.writing.index.written_days.contains(&d);
        if shown {
            frame.rounded(cell, accent.fill, R_DAYCARD);
        } else if written {
            frame.rounded(cell, accent.soft, R_DAYCARD);
        }
        if !shown && cell.contains(mouse.0, mouse.1) {
            frame.rounded(cell, p.ink_wash(), R_DAYCARD);
        }

        let name = d.weekday_short_zh_tw();
        let number = d.day.to_string();
        let name_w = frame.measure(FontKind::Ui, SMALL, name);
        let number_w = frame.measure_faux(FontKind::Ui, BOLD, 18.0, &number);
        let cx = cell.x + cell.w * 0.5;
        let ((name_x, name_y), (number_x, number_y)) = if narrow {
            (
                (cx - name_w * 0.5, y + 19.0),
                (cx - number_w * 0.5, y + 40.0),
            )
        } else {
            let x = cx - (name_w + 8.0 + number_w) * 0.5;
            ((x, y + 27.0), (x + name_w + 8.0, y + 29.0))
        };
        let (quiet, ink) = match (shown, d == today) {
            (true, _) => (accent.on_fill.alpha(0.85), accent.on_fill),
            (false, true) => (p.text_muted, accent.text),
            (false, false) => (p.text_muted, p.text),
        };
        frame.text(FontKind::Ui, SMALL, name_x, name_y, name, quiet, cell);
        bold_text(frame, 18.0, number_x, number_y, &number, ink, cell);

        // One small leaf for each open task, up to three.
        let due = (app.writing.index.todos.iter())
            .filter(|todo| !todo.done && todo.day == Some(d))
            .count()
            .min(3);
        let mut x = cx - (due as f32 * 7.0 - 3.0) * 0.5;
        for _ in 0..due {
            let bud = Rect::new(x, cell.bottom() - 9.0, 4.0, 4.0);
            let color = if shown { accent.on_fill } else { p.text_muted };
            frame.rounded(bud, color.alpha(0.75), crate::theme::R_BUD);
            x += 7.0;
        }
        hits.week_days.push((cell, d));
    }
}

fn draw_panel(
    app: &mut App,
    frame: &mut Frame<'_>,
    day: DateKey,
    today: DateKey,
    hits: &mut DayViewHits,
) {
    let panel = app.layout.day_panel;
    if panel.h <= 0.0 {
        return;
    }
    let p = app.palette;
    frame.rounded(panel, p.paper_tokens().card_bg, R_PANEL);
    let bar = Rect::new(
        panel.x + ENTRY_GAP,
        panel.bottom() - ENTRY_GAP - ENTRY_H,
        panel.w - ENTRY_GAP * 2.0,
        ENTRY_H,
    );
    let list = Rect::new(
        panel.x,
        panel.y + 4.0,
        panel.w,
        (bar.y - 4.0 - panel.y).max(0.0),
    );
    let scroll = app.writing.day.panel_scroll;
    let (x, w) = (panel.x + 20.0, panel.w - 40.0);
    let mut y = list.y + 12.0 - scroll;
    let thoughts = app.writing.index.thoughts_on(day).to_vec();
    let todos = app.day_todos(day, today);
    let rows = TodoRows {
        today,
        on: Some(day),
        x,
        w,
        clip: list,
    };
    frame.within(list, |frame| {
        draw_label(app, frame, x, y, t!("writing-area-tasks"), list);
        y += LABEL_H;
        if todos.is_empty() {
            let text = if day < today {
                t!("writing-day-no-tasks-past")
            } else {
                t!("writing-day-no-tasks")
            };
            draw_none(app, frame, x, y, text, list);
            y += 36.0;
        }
        for todo in &todos {
            y += rows.draw(app, frame, y, todo, &mut hits.todos);
        }
        if !thoughts.is_empty() {
            y += 14.0;
            draw_label(app, frame, x, y, t!("writing-entry-thought"), list);
            y += LABEL_H;
        }
        for thought in &thoughts {
            y += draw_thought(app, frame, (x, y, w), thought, list, hits);
        }
    });
    hits.todos.clip(list);
    let max = (y + scroll + 12.0 - list.bottom()).max(0.0);
    let state = &mut app.writing.day;
    state.panel_max_scroll = max;
    if state.panel_scroll > max {
        state.panel_scroll = max;
        app.request_redraw();
    }
    crate::view::writing::tiles::draw_thumb(frame, &p, list, scroll, max);
    draw_entry(app, frame, bar);
}

/// Draw a thought with its time beside it; returns the height of its row.
fn draw_thought(
    app: &App,
    frame: &mut Frame<'_>,
    (x, y, w): (f32, f32, f32),
    thought: &dayleaf_markdown::daily::Thought,
    clip: Rect,
    hits: &mut DayViewHits,
) -> f32 {
    let p = &app.palette;
    let left = x + TIME_W;
    let sources: Vec<_> = thought.text.lines().map(thought::Line::new).collect();
    let lines: Vec<_> = sources
        .iter()
        .flat_map(|line| line.wrap(w - TIME_W, |s| frame.measure(FontKind::Ui, TEXT, s)))
        .collect();
    let h = lines.len().max(1) as f32 * THOUGHT_LINE + 13.0;
    let row = Rect::new(x - BLEED, y, w + BLEED * 2.0, h);
    if row.bottom() < clip.y || row.y > clip.bottom() {
        return h;
    }
    let mouse = app.page_mouse();
    if row.contains(mouse.0, mouse.1) {
        frame.rect_clipped(row, p.ink_wash(), RADIUS_ROW, clip);
    }
    let baseline = y + 6.5 + THOUGHT_LINE * 0.5 + 5.4;
    if let Some(time) = &thought.time {
        frame.text(
            FontKind::Ui,
            SMALL,
            x,
            baseline - 0.6,
            time,
            p.text_muted,
            clip,
        );
    }
    for (i, line) in lines.into_iter().enumerate() {
        let baseline = baseline + i as f32 * THOUGHT_LINE;
        let mut x = left;
        for (text, url) in line {
            let color = if url.is_some() {
                app.active_accent().text
            } else {
                p.text
            };
            let end = frame.text(FontKind::Ui, TEXT, x, baseline, text, color, clip);
            if let Some(url) = url {
                let link = Rect::new(x, baseline - 17.0, end - x, THOUGHT_LINE);
                let under = Rect::new(x, baseline + 2.5, end - x, 1.0);
                frame.rect_clipped(under, color.alpha(0.6), 0.0, clip);
                hits.links.push((link.intersect(clip), url.to_owned()));
            }
            x = end;
        }
    }
    hits.thoughts.push((row.intersect(clip), thought.clone()));
    h
}
