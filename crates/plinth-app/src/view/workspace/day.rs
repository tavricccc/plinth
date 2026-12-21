//! Daily page chrome: floating `WeekStrip`, `DayHeader` (date + cross-note todos + Diary/Thoughts
//! segmented switcher), and `ThoughtsView` card stream (`docs/windows-redesign-plan.md` §4.4.4).

use plinth_markdown::daily::{DateKey, DayPart, day_path};
use plinth_markdown::todos::due_on;
use plinth_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::app::workspace::writing::{
    DayPartState, DayViewHits, active_diary_day, local_today, to_simple_date,
};
use crate::icons::{self, Direction, UiIcon};
use crate::theme::{PAPER_MAX_WIDTH, R_CHIP, R_SHEET};
use crate::view::workspace::calendar::draw_compact_todo_row;
use crate::view::writing::bold_text;
use crate::view::writing::day_picker::draw_day_picker;
use crate::view::writing::paper::draw_floating;
use crate::view::writing::tiles::{
    draw_add_task_button, draw_divider, draw_empty_message, draw_segment_button, draw_time_label,
    measure_segment_button, truncate_to_width,
};

/// Height of the floating `WeekStrip` above a daily page.
pub(crate) const WEEK_STRIP_H: f32 = 56.0;
/// Vertical gap between `WeekStrip` and the page beneath.
pub(crate) const WEEK_STRIP_GAP: f32 = 6.0;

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

    let area = app.layout.editor;
    if area.w <= 0.0 || area.h <= 0.0 {
        return;
    }
    let p = app.palette;
    let accent = app.active_accent();
    let mouse = app.mouse();
    let today = local_today();

    let strip_w = PAPER_MAX_WIDTH.min((area.w - 32.0).max(280.0));
    let strip_x = area.x + (area.w - strip_w) * 0.5;
    let strip_rect = Rect::new(strip_x, area.y + 8.0, strip_w, WEEK_STRIP_H);

    // When showing the Thoughts stream, paint the full backdrop before WeekStrip so the underlying
    // diary editor never peeks through around the floating strip.
    if app.writing.day.part == DayPartState::Thoughts {
        if app.is_sheet_theme() && area.w >= crate::theme::PAPER_FULL_BLEED_WIDTH {
            frame.rect(area, p.frame_bg);
            let sheet_w = (PAPER_MAX_WIDTH + 64.0).min((area.w - 32.0).max(320.0));
            let sheet_x = (area.x + (area.w - sheet_w) * 0.5).round();
            let sheet_top = strip_rect.bottom() + WEEK_STRIP_GAP;
            let sheet = Rect::new(sheet_x, sheet_top, sheet_w, area.h + R_SHEET + 24.0);
            frame.within(area, |frame| {
                crate::view::writing::paper::draw_paper(frame, &p, sheet, R_SHEET, p.editor_bg);
            });
        } else {
            frame.rect(area, p.editor_bg);
        }
    }

    let mut hits = DayViewHits::default();

    // 1. Floating WeekStrip (7 days starting Sunday + prev/next week + calendar picker).
    draw_floating(frame, &p, strip_rect, R_SHEET);

    let prev_btn = Rect::new(strip_rect.x + 8.0, strip_rect.y + 14.0, 28.0, 28.0);
    let picker_btn = Rect::new(
        strip_rect.right() - 8.0 - 28.0,
        strip_rect.y + 14.0,
        28.0,
        28.0,
    );
    let next_btn = Rect::new(picker_btn.x - 4.0 - 28.0, strip_rect.y + 14.0, 28.0, 28.0);

    for (btn, dir) in [(prev_btn, Direction::Left), (next_btn, Direction::Right)] {
        if btn.contains(mouse.0, mouse.1) {
            frame.rect_clipped(btn, p.ink_wash(), 8.0, strip_rect);
        }
        icons::chevron(
            frame,
            (btn.x + 14.0, btn.y + 14.0),
            8.0,
            dir,
            p.text_muted,
            strip_rect,
        );
    }
    if picker_btn.contains(mouse.0, mouse.1) {
        frame.rect_clipped(picker_btn, p.ink_wash(), 8.0, strip_rect);
    }
    icons::ui(
        frame,
        UiIcon::Calendar,
        (picker_btn.x + 14.0, picker_btn.y + 14.0),
        15.0,
        p.text_muted,
        strip_rect,
    );
    hits.prev_week = prev_btn;
    hits.next_week = next_btn;
    hits.day_picker_btn = picker_btn;

    let days_x = prev_btn.right() + 6.0;
    let days_w = (next_btn.x - 6.0 - days_x).max(140.0);
    let cell_w = days_w / 7.0;
    let week = day.week(app.writing.day.week_offset);

    for (i, d) in week.into_iter().enumerate() {
        let cell = Rect::new(
            days_x + i as f32 * cell_w,
            strip_rect.y + 4.0,
            cell_w,
            WEEK_STRIP_H - 8.0,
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
            cell.y + 12.0,
            wd,
            p.text_muted,
            strip_rect,
        );

        let num_cy = cell.y + 30.0;
        let circle = Rect::new(cx - 14.0, num_cy - 14.0, 28.0, 28.0);
        if is_open {
            frame.rect_clipped(circle, accent.soft, 14.0, strip_rect);
        } else if cell.contains(mouse.0, mouse.1) {
            frame.rect_clipped(circle, p.ink_wash(), 14.0, strip_rect);
        }

        let num = d.day.to_string();
        let nw = frame.measure(FontKind::Ui, 14.0, &num);
        let fg = if is_open || is_today {
            accent.text
        } else {
            p.text
        };
        frame.text(
            FontKind::Ui,
            14.0,
            cx - nw * 0.5,
            num_cy + 5.0,
            &num,
            fg,
            strip_rect,
        );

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

    // 2. DayHeader bar (right beneath WeekStrip: Diary / Thoughts segmented toggle + `+` task).
    let header_y = strip_rect.bottom() + WEEK_STRIP_GAP;
    let thoughts = app.writing.index.thoughts_on(day).to_vec();
    let diary_rel = day_path(day, DayPart::Diary);
    let cross_todos: Vec<_> = due_on(
        &app.writing.index.todos,
        day,
        &app.writing.day.ticked,
        today,
    )
    .into_iter()
    .filter(|t| t.note != diary_rel)
    .collect();

    if app.writing.day.part == DayPartState::Thoughts {
        // Full paper surface for DayHeader + ThoughtsView stream (backdrop already painted above).
        let body = Rect::new(
            area.x,
            header_y,
            area.w,
            (area.bottom() - header_y).max(0.0),
        );

        let col_w = PAPER_MAX_WIDTH.min((body.w - 32.0).max(280.0));
        let col_x = body.x + (body.w - col_w) * 0.5 + 24.0;
        let col_inner_w = (col_w - 48.0).max(160.0);
        let scroll = app.writing.day.thoughts_scroll.max(0.0);
        let mut y = body.y + 18.0 - scroll;

        frame.within(body, |frame| {
            y = draw_day_header_block(
                frame,
                &p,
                accent,
                day,
                today,
                &cross_todos,
                thoughts.len(),
                app.writing.day.part,
                (col_x, y, col_inner_w),
                mouse,
                body,
                &mut hits,
            );

            if thoughts.is_empty() {
                draw_empty_message(
                    frame,
                    &p,
                    Rect::new(body.x, y + 40.0, body.w, 160.0),
                    UiIcon::Pencil,
                    "還沒有隨手記",
                );
                app.writing.day.thoughts_max_scroll = 0.0;
            } else {
                for thought in thoughts.iter().rev() {
                    let line_count = thought.text.lines().count().clamp(1, 6);
                    let row_h = line_count as f32 * 22.0 + 22.0;
                    let card = Rect::new(col_x - 8.0, y - 4.0, col_inner_w + 16.0, row_h + 8.0);
                    if card.bottom() >= body.y && card.y <= body.bottom() {
                        if card.contains(mouse.0, mouse.1) {
                            frame.rect_clipped(card, p.ink_wash(), 12.0, body);
                        }
                        for (li, line) in thought.text.lines().take(6).enumerate() {
                            let fit =
                                truncate_to_width(frame, FontKind::Body, 15.0, line, col_inner_w);
                            frame.text(
                                FontKind::Body,
                                15.0,
                                col_x,
                                y + 16.0 + li as f32 * 22.0,
                                &fit,
                                p.text,
                                body,
                            );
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
                        hits.thoughts.push((card, thought.clone()));
                    }
                    y += row_h + 18.0;
                }
                let total = (y + scroll) - body.y + 80.0;
                app.writing.day.thoughts_max_scroll = (total - body.h).max(0.0);
            }
        });
    } else {
        // Compact segmented Diary / Thoughts toggle strip tucked cleanly below WeekStrip.
        let bar_x = strip_rect.x + 8.0;
        let bar_y = header_y + 2.0;
        let dw = measure_segment_button(frame, "日記", 0);
        let diary_btn = Rect::new(bar_x, bar_y, dw, 32.0);
        draw_segment_button(
            frame,
            &p,
            accent,
            diary_btn,
            UiIcon::Bookmark,
            "日記",
            0,
            true,
            diary_btn.contains(mouse.0, mouse.1),
            area,
        );
        let tw = measure_segment_button(frame, "隨手記", thoughts.len());
        let thoughts_btn = Rect::new(diary_btn.right() + 4.0, bar_y, tw, 32.0);
        draw_segment_button(
            frame,
            &p,
            accent,
            thoughts_btn,
            UiIcon::Pencil,
            "隨手記",
            thoughts.len(),
            false,
            thoughts_btn.contains(mouse.0, mouse.1),
            area,
        );
        let plus_cx = strip_rect.right() - 20.0;
        let plus_cy = bar_y + 16.0;
        let plus_hit = Rect::new(plus_cx - 15.0, plus_cy - 15.0, 30.0, 30.0);
        draw_add_task_button(
            frame,
            &p,
            (plus_cx, plus_cy),
            plus_hit.contains(mouse.0, mouse.1),
            area,
        );
        hits.part_diary = diary_btn;
        hits.part_thoughts = thoughts_btn;
        hits.add_task_btn = plus_hit;
    }

    // Optional DayPicker popover anchored below the WeekStrip calendar icon.
    if let Some((year, month)) = app.writing.day.day_picker {
        let ox = (picker_btn.right() - 320.0).max(area.x + 12.0);
        let oy = picker_btn.bottom() + 8.0;
        app.writing.day.day_picker_hits = draw_day_picker(
            frame,
            &p,
            accent,
            (ox, oy),
            (year, month),
            to_simple_date(today),
            Some(to_simple_date(day)),
            Some(mouse),
        );
    }

    app.writing.day.hits = hits;
}

#[allow(clippy::too_many_arguments)]
fn draw_day_header_block(
    frame: &mut Frame<'_>,
    p: &crate::theme::Palette,
    accent: plinth_theme::Accent,
    day: DateKey,
    today: DateKey,
    todos: &[plinth_markdown::todos::Todo],
    thoughts_count: usize,
    active_part: DayPartState,
    (x, mut y, w): (f32, f32, f32),
    mouse: (f32, f32),
    clip: Rect,
    hits: &mut DayViewHits,
) -> f32 {
    let title = day.name_zh_tw(today);
    bold_text(frame, 18.0, x, y + 18.0, &title, p.text, clip);
    let plus_cx = x + w - 11.0;
    let plus_cy = y + 13.0;
    let plus_hit = Rect::new(plus_cx - 15.0, plus_cy - 15.0, 30.0, 30.0);
    draw_add_task_button(
        frame,
        p,
        (plus_cx, plus_cy),
        plus_hit.contains(mouse.0, mouse.1),
        clip,
    );
    hits.add_task_btn = plus_hit;
    y += 30.0;

    if !todos.is_empty() {
        for todo in todos {
            let row = Rect::new(x - 10.0, y, w + 10.0, 36.0);
            draw_compact_todo_row(
                frame,
                p,
                accent,
                row,
                todo,
                Some(day),
                today,
                mouse,
                clip,
                &mut hits.todo_boxes,
                &mut hits.todo_rows,
            );
            y += 36.0;
        }
        draw_divider(frame, p, x, y + 6.0, w, clip);
        y += 14.0;
    }

    let diary_on = active_part == DayPartState::Diary;
    let dw = measure_segment_button(frame, "日記", 0);
    let diary_btn = Rect::new(x, y + 4.0, dw, 32.0);
    draw_segment_button(
        frame,
        p,
        accent,
        diary_btn,
        UiIcon::Bookmark,
        "日記",
        0,
        diary_on,
        diary_btn.contains(mouse.0, mouse.1),
        clip,
    );
    let tw = measure_segment_button(frame, "隨手記", thoughts_count);
    let thoughts_btn = Rect::new(diary_btn.right() + 4.0, y + 4.0, tw, 32.0);
    draw_segment_button(
        frame,
        p,
        accent,
        thoughts_btn,
        UiIcon::Pencil,
        "隨手記",
        thoughts_count,
        !diary_on,
        thoughts_btn.contains(mouse.0, mouse.1),
        clip,
    );
    hits.part_diary = diary_btn;
    hits.part_thoughts = thoughts_btn;

    // Desktop keeps "add a thought" inline with the switcher instead of a floating phone button.
    if !diary_on {
        let label = "新增隨手記";
        let lw = frame.measure(FontKind::Ui, 13.0, label);
        let btn = Rect::new(x + w - lw - 38.0, y + 4.0, lw + 38.0, 32.0);
        let cy = btn.y + btn.h * 0.5;
        if btn.contains(mouse.0, mouse.1) {
            frame.rect_clipped(btn, p.ink_wash(), R_CHIP, clip);
        }
        icons::plus(frame, (btn.x + 17.0, cy), 9.0, p.text_muted, clip);
        frame.text(
            FontKind::Ui,
            13.0,
            btn.x + 29.0,
            cy + 4.5,
            label,
            p.text_muted,
            clip,
        );
        hits.add_thought_btn = btn;
    }
    y + 52.0
}
