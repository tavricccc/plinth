//! Daily page chrome: floating `WeekStrip`, `DayHeader` (date + cross-note todos + Diary/Thoughts
//! segmented switcher), and `ThoughtsView` card stream.

use plinth_markdown::web_link::WebLink;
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
use crate::view::writing::paper::draw_paper_with_blur;
use crate::view::writing::tiles::{
    draw_add_task_button, draw_empty_message, draw_segment_button, draw_time_label,
    measure_segment_button,
};

/// Height of the floating `WeekStrip` above a daily page.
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
    let mouse = app.mouse();
    let today = local_today();

    let strip_w = 740.0_f32.min((area.w - 24.0).max(0.0));
    let strip_x = area.x + (area.w - strip_w) * 0.5;
    let strip_rect = Rect::new(strip_x, area.y + 8.0, strip_w, WEEK_STRIP_H);

    let sheet_mode = app.is_sheet_theme() && body.w >= crate::theme::PAPER_FULL_BLEED_WIDTH;
    let background = if sheet_mode { p.frame_bg } else { p.editor_bg };
    frame.rect(area, background);
    if app.writing.day.part == DayPartState::Thoughts {
        frame.rect(body, background);
        if sheet_mode {
            let w = (PAPER_MAX_WIDTH + 64.0).min(body.w - 32.0);
            let sheet = Rect::new(
                (body.x + (body.w - w) * 0.5).round(),
                body.y,
                w,
                body.h + R_SHEET,
            );
            frame.within(body, |frame| {
                crate::view::writing::paper::draw_paper(frame, &p, sheet, R_SHEET, p.editor_bg)
            });
        }
    }

    let mut hits = DayViewHits::default();

    // 1. Floating WeekStrip (7 days starting Sunday + prev/next week + calendar picker).
    draw_paper_with_blur(frame, &p, strip_rect, 22.0, p.popup_bg, 9.0);
    let prev_btn = Rect::new(strip_x + 4.0, strip_rect.y + 18.0, 28.0, 28.0);
    let next_btn = Rect::new(strip_rect.right() - 32.0, prev_btn.y, 28.0, 28.0);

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
    hits.prev_week = prev_btn;
    hits.next_week = next_btn;

    let days_x = prev_btn.right() + 6.0;
    let days_w = (next_btn.x - 6.0 - days_x).max(0.0);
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

    // 2. DayHeader bar (right beneath WeekStrip: Diary / Thoughts segmented toggle + `+` task).
    let header_y = strip_rect.bottom() + 9.0;
    let thoughts = app.writing.index.thoughts_on(day).to_vec();
    let clip = area;
    let x = strip_x + 6.0;
    let w = strip_w - 12.0;
    let diary_on = app.writing.day.part == DayPartState::Diary;
    let dw = measure_segment_button(frame, "日記", 0);
    let diary_btn = Rect::new(x, header_y, dw, 32.0);
    draw_segment_button(
        frame,
        &p,
        accent,
        diary_btn,
        UiIcon::Bookmark,
        "日記",
        0,
        diary_on,
        diary_btn.contains(mouse.0, mouse.1),
        clip,
    );
    let tw = measure_segment_button(frame, "隨手記", thoughts.len());
    let thoughts_btn = Rect::new(diary_btn.right() + 4.0, header_y, tw, 32.0);
    draw_segment_button(
        frame,
        &p,
        accent,
        thoughts_btn,
        UiIcon::Pencil,
        "隨手記",
        thoughts.len(),
        !diary_on,
        thoughts_btn.contains(mouse.0, mouse.1),
        clip,
    );
    hits.part_diary = diary_btn;
    hits.part_thoughts = thoughts_btn;

    // Desktop keeps "add a thought" inline with the switcher instead of a floating phone button.
    if !diary_on && w > 370.0 {
        let label = "新增隨手記";
        let lw = frame.measure(FontKind::Ui, 13.0, label);
        let btn = Rect::new(x + w - lw - 38.0, header_y, lw + 38.0, 32.0);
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

    let right = if hits.add_thought_btn.w > 0.0 {
        hits.add_thought_btn.x - 4.0
    } else {
        x + w
    };
    let plus = Rect::new(right - 32.0, header_y, 32.0, 32.0);
    if plus.x >= thoughts_btn.right() + 32.0 {
        draw_add_task_button(
            frame,
            &p,
            (plus.x + 16.0, plus.y + 16.0),
            plus.contains(mouse.0, mouse.1),
            area,
        );
        hits.add_task_btn = plus;
    }
    let end = if hits.add_task_btn.w > 0.0 {
        plus.x
    } else {
        right
    };
    let label = day.name_zh_tw(today);
    let width = frame.measure(FontKind::Ui, 14.0, &label) + 40.0;
    let picker_width = if end - thoughts_btn.right() > width {
        width
    } else {
        32.0
    };
    let picker_btn = Rect::new(end - picker_width, header_y, picker_width, 32.0);
    if picker_btn.contains(mouse.0, mouse.1) {
        frame.rect_clipped(picker_btn, p.ink_wash(), R_CHIP, area);
    }
    icons::ui(
        frame,
        UiIcon::Calendar,
        (picker_btn.x + 16.0, header_y + 16.0),
        16.0,
        p.text_muted,
        area,
    );
    if picker_btn.w > 32.0 {
        frame.text(
            FontKind::Ui,
            14.0,
            picker_btn.x + 30.0,
            header_y + 21.0,
            &label,
            p.text,
            area,
        );
    }
    hits.day_picker_btn = picker_btn;
    let col_w = PAPER_MAX_WIDTH.min((body.w - 32.0).max(80.0));
    let col_x = body.x + (body.w - col_w) * 0.5 + 24.0;
    let col_inner_w = (col_w - 48.0).max(32.0);
    let todos = app.day_header_todos(day, today);
    let top = area.y + crate::app::workspace::writing::DAY_HEADER_H;
    let list = Rect::new(
        col_x - 10.0,
        top,
        col_inner_w + 10.0,
        (area.bottom() - top).max(0.0),
    );
    hits.todo_clip = list;
    hits.todo_max_scroll = (todos.len() as f32 * 36.0 - list.h).max(0.0);
    app.writing.day.todo_scroll = app.writing.day.todo_scroll.min(hits.todo_max_scroll);
    if list.h > 0.0 {
        frame.within(list, |frame| {
            for (index, todo) in todos.iter().enumerate() {
                let y = top + index as f32 * 36.0 - app.writing.day.todo_scroll;
                if y + 36.0 <= top || y >= list.bottom() {
                    continue;
                }
                let row = Rect::new(list.x, y, list.w, 36.0);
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
                    let mut lines = Vec::new();
                    for line in thought.text.lines() {
                        let link = WebLink::parse(line);
                        let label = link
                            .as_ref()
                            .filter(|l| l.titled)
                            .map_or(line, |l| &line[l.title_range.clone()]);
                        for part in crate::layout::wrap_text(label, col_inner_w, |s| {
                            frame.measure(FontKind::Body, 15.0, s)
                        }) {
                            lines.push((part, link.as_ref().map(|l| l.url.clone())));
                        }
                    }
                    let line_count = lines.len().max(1);
                    let row_h = line_count as f32 * 22.0 + 22.0;
                    let card = Rect::new(col_x - 8.0, y - 4.0, col_inner_w + 16.0, row_h + 8.0);
                    if card.bottom() >= body.y && card.y <= body.bottom() {
                        if card.contains(mouse.0, mouse.1) {
                            frame.rect_clipped(card, p.ink_wash(), 12.0, body);
                        }
                        for (li, (line, url)) in lines.into_iter().enumerate() {
                            let top = y + li as f32 * 22.0;
                            if top + 22.0 < body.y || top > body.bottom() {
                                continue;
                            }
                            let color = if let Some(url) = url {
                                let width = frame.measure(FontKind::Body, 15.0, line);
                                hits.links.push((
                                    Rect::new(col_x, top, width, 22.0).intersect(body),
                                    url,
                                ));
                                p.accent
                            } else {
                                p.text
                            };
                            frame.text(FontKind::Body, 15.0, col_x, top + 16.0, line, color, body);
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
                let total = (y + scroll) - body.y + 80.0;
                app.writing.day.thoughts_max_scroll = (total - body.h).max(0.0);
            }
        });
    }

    app.writing.day.thoughts_scroll = app
        .writing
        .day
        .thoughts_scroll
        .min(app.writing.day.thoughts_max_scroll);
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
