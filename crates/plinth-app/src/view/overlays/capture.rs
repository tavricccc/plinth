//! Floating Quick Capture panel (`docs/windows-redesign-plan.md` §4.4.5).

use plinth_markdown::daily::DateKey;
use plinth_render::{FontKind, Frame, Rect};

use crate::app::workspace::writing::capture::{
    CaptureChoice, CaptureHits, CaptureMode, DayChipAction, TagChipAction,
};
use crate::app::workspace::writing::{local_today, to_simple_date};
use crate::app::{App, Focus};
use crate::icons::{self, UiIcon};
use crate::theme::{R_FLOATING, R_TILE};
use crate::view::writing::day_picker::draw_day_picker;
use crate::view::writing::paper::draw_floating;
use crate::view::writing::tiles::{
    draw_checkmark, draw_chip, draw_segment_button, measure_chip, measure_segment_button,
};

/// Draw the floating Quick Capture overlay (scrim + 560px card in the upper part of the page).
pub(crate) fn draw_capture_overlay(app: &mut App, frame: &mut Frame<'_>) {
    if !app.writing.capture.open {
        return;
    }
    let window = app.layout.window;
    let content = if app.layout.editor.w > 0.0 {
        app.layout.editor
    } else {
        window
    };
    let p = app.palette;
    let accent = app.active_accent();
    let mouse = app.mouse();
    let in_diary = app.capture_in_diary();

    // Scrim backdrop across the entire window.
    let progress = app
        .writing
        .capture_motion
        .map_or(1.0, |clock| clock.progress());
    frame.with_opacity(progress, |frame| frame.rect(window, p.paper_tokens().scrim));

    let panel_w = 560.0_f32.min((content.w - 24.0).max(280.0));
    let mode = app.writing.capture.mode;
    let is_changing = app.writing.capture.is_changing();
    let is_empty = app.writing.capture.is_empty();
    let choosing = app.writing.capture.choosing;
    let has_options = mode == CaptureMode::Task
        && (choosing.is_some()
            || app.writing.capture.day.is_some()
            || !app.writing.capture.tags.is_empty()
            || app.writing.capture.new_tag_input.is_some());

    let field_h = if mode == CaptureMode::Task {
        42.0
    } else {
        84.0
    };
    let options_h = if has_options { 36.0 } else { 0.0 };
    let options_gap = if has_options { 10.0 } else { 0.0 };
    let bottom_h = 38.0;
    let panel_h = 18.0 + field_h + options_gap + options_h + 12.0 + bottom_h + 12.0;

    // Desktop: anchored in the upper part of the page like a command palette (the phone's
    // bottom sheet sits under the thumb, which a pointer does not need); options grow downward.
    let panel_x = content.x + (content.w - panel_w) * 0.5;
    let panel_y = (content.y + content.h * 0.16 + 18.0 * (1.0 - progress))
        .min(content.bottom() - 16.0 - panel_h)
        .max(content.y + 16.0)
        .round();
    let panel = Rect::new(panel_x, panel_y, panel_w, panel_h);

    draw_floating(frame, &p, panel, R_FLOATING);

    let mut hits = CaptureHits {
        panel,
        ..CaptureHits::default()
    };

    // 1. Input field.
    let field_rect = Rect::new(panel.x + 16.0, panel.y + 18.0, panel.w - 32.0, field_h);
    hits.field = field_rect;
    let mut input = std::mem::take(&mut app.writing.capture.input);
    let focused = app.focus == Focus::Capture && app.writing.capture.new_tag_input.is_none();
    let caret = draw_capture_field(app, frame, field_rect, &mut input, focused);
    app.writing.capture.input = input;
    if caret.is_some() {
        app.ime.cursor = caret;
    }

    // 2. Inline task options strip (date & tags).
    let mut cursor_y = field_rect.bottom() + 10.0;
    if has_options {
        let opt_rect = Rect::new(panel.x + 12.0, cursor_y, panel.w - 24.0, 32.0);
        if app.writing.capture.new_tag_input.is_some() {
            let mut tag_field = app.writing.capture.new_tag_input.take().unwrap();
            let tag_box = Rect::new(opt_rect.x, opt_rect.y, 200.0_f32.min(opt_rect.w), 30.0);
            frame.rect_clipped(tag_box, p.ink_tile(), R_TILE, panel);
            let tc = crate::view::draw_bar_field(
                app,
                frame,
                tag_box.inset(6.0, 0.0),
                &mut tag_field,
                "輸入標籤名稱後按 Enter…",
                app.focus == Focus::Capture,
            );
            if tc.is_some() {
                app.ime.cursor = tc;
            }
            app.writing.capture.new_tag_input = Some(tag_field);
        } else {
            let mut x = opt_rect.x;
            let today = local_today();
            match choosing {
                Some(CaptureChoice::Day) => {
                    let choices = [
                        ("今天", today),
                        ("明天", today.add_days(1)),
                        ("下週一", today.next_monday()),
                    ];
                    for (label, date) in choices {
                        let w = measure_chip(frame, label, false);
                        let r = Rect::new(x, opt_rect.y, w, 30.0);
                        let selected = app.writing.capture.day == Some(date);
                        let hovered = r.contains(mouse.0, mouse.1);
                        draw_chip(frame, &p, accent, r, None, label, selected, hovered, panel);
                        hits.day_chips.push((r, DayChipAction::Set(date)));
                        x += w + 8.0;
                    }
                    let pick_w = measure_chip(frame, "選日期", false);
                    let pick_r = Rect::new(x, opt_rect.y, pick_w, 30.0);
                    draw_chip(
                        frame,
                        &p,
                        accent,
                        pick_r,
                        None,
                        "選日期",
                        app.writing.capture.day_picker.is_some(),
                        pick_r.contains(mouse.0, mouse.1),
                        panel,
                    );
                    hits.day_chips.push((pick_r, DayChipAction::OpenPicker));
                    x += pick_w + 8.0;
                    if app.writing.capture.day.is_some() {
                        let clear_w = measure_chip(frame, "不設日期", false);
                        let clear_r = Rect::new(x, opt_rect.y, clear_w, 30.0);
                        draw_chip(
                            frame,
                            &p,
                            accent,
                            clear_r,
                            None,
                            "不設日期",
                            false,
                            clear_r.contains(mouse.0, mouse.1),
                            panel,
                        );
                        hits.day_chips.push((clear_r, DayChipAction::Clear));
                    }
                }
                Some(CaptureChoice::Tags) => {
                    let mut all_tags = app.writing.index.tags.clone();
                    for t in &app.writing.capture.tags {
                        if !all_tags.contains(t) {
                            all_tags.push(t.clone());
                        }
                    }
                    for tag in all_tags {
                        let w = measure_chip(frame, &tag, false);
                        if x + w > opt_rect.right() - 72.0 {
                            break;
                        }
                        let r = Rect::new(x, opt_rect.y, w, 30.0);
                        let selected = app.writing.capture.tags.contains(&tag);
                        draw_chip(
                            frame,
                            &p,
                            accent,
                            r,
                            None,
                            &tag,
                            selected,
                            r.contains(mouse.0, mouse.1),
                            panel,
                        );
                        hits.tag_chips.push((r, TagChipAction::Toggle(tag)));
                        x += w + 8.0;
                    }
                    let add_w = measure_chip(frame, "＋ 新增", false);
                    let add_r = Rect::new(x, opt_rect.y, add_w, 30.0);
                    draw_chip(
                        frame,
                        &p,
                        accent,
                        add_r,
                        None,
                        "＋ 新增",
                        false,
                        add_r.contains(mouse.0, mouse.1),
                        panel,
                    );
                    hits.tag_chips.push((add_r, TagChipAction::AddNew));
                }
                None => {
                    if let Some(day) = app.writing.capture.day {
                        let label = day.label_zh_tw(today);
                        let w = measure_chip(frame, &label, true);
                        let r = Rect::new(x, opt_rect.y, w, 30.0);
                        draw_chip(
                            frame,
                            &p,
                            accent,
                            r,
                            Some(UiIcon::Calendar),
                            &label,
                            true,
                            r.contains(mouse.0, mouse.1),
                            panel,
                        );
                        hits.day_chips.push((r, DayChipAction::ReopenDayChoice));
                        x += w + 8.0;
                    }
                    for tag in &app.writing.capture.tags {
                        let w = measure_chip(frame, tag, true);
                        if x + w > opt_rect.right() {
                            break;
                        }
                        let r = Rect::new(x, opt_rect.y, w, 30.0);
                        draw_chip(
                            frame,
                            &p,
                            accent,
                            r,
                            Some(UiIcon::Hash),
                            tag,
                            true,
                            r.contains(mouse.0, mouse.1),
                            panel,
                        );
                        hits.tag_chips.push((r, TagChipAction::ReopenTagChoice));
                        x += w + 8.0;
                    }
                }
            }
        }
        cursor_y += 36.0 + 10.0;
    }

    // 3. Bottom controls bar.
    let bar_y = cursor_y + 2.0;
    if is_changing {
        let del = Rect::new(panel.x + 12.0, bar_y + 3.0, 32.0, 32.0);
        if del.contains(mouse.0, mouse.1) {
            frame.rect_clipped(del, p.ink_wash(), 16.0, panel);
        }
        icons::ui(
            frame,
            UiIcon::Trash2,
            (del.x + 16.0, del.y + 16.0),
            16.0,
            p.error,
            panel,
        );
        hits.delete_btn = del;
    } else {
        let mut mx = panel.x + 12.0;
        for (i, m) in CaptureMode::ALL.iter().copied().enumerate() {
            let title = m.title_zh_tw(in_diary);
            let selected = mode == m;
            let w = measure_segment_button(frame, title, 0);
            let r = Rect::new(mx, bar_y + 3.0, w, 32.0);
            let icon = match m {
                CaptureMode::Thoughts => UiIcon::Pencil,
                CaptureMode::Task => UiIcon::SquareCheck,
                CaptureMode::Note if in_diary => UiIcon::Bookmark,
                CaptureMode::Note => UiIcon::FilePlus,
            };
            draw_segment_button(
                frame,
                &p,
                accent,
                r,
                icon,
                title,
                0,
                selected,
                r.contains(mouse.0, mouse.1),
                panel,
            );
            hits.modes[i] = (r, m);
            mx += w + 4.0;
        }
    }

    // Right side buttons: Send (always), Expand (Note), Date & Tag toggles (Task).
    let mut rx = panel.right() - 12.0 - 32.0;
    let send = Rect::new(rx, bar_y + 3.0, 32.0, 32.0);
    frame.with_opacity(if is_empty { 0.30 } else { 1.0 }, |frame| {
        frame.rect_clipped(send, p.text, 16.0, panel);
        let center = (send.x + 16.0, send.y + 16.0);
        if is_changing {
            draw_checkmark(frame, center, 11.0, 1.8, p.on_ink(), panel);
        } else {
            icons::ui(frame, UiIcon::ArrowUp, center, 15.0, p.on_ink(), panel);
        }
    });
    hits.send_btn = send;
    rx -= 40.0;

    if mode == CaptureMode::Note && !is_changing {
        let exp = Rect::new(rx, bar_y + 3.0, 32.0, 32.0);
        if exp.contains(mouse.0, mouse.1) {
            frame.rect_clipped(exp, p.ink_wash(), 16.0, panel);
        }
        icons::ui(
            frame,
            UiIcon::Fullscreen,
            (exp.x + 16.0, exp.y + 16.0),
            15.0,
            p.text,
            panel,
        );
        hits.expand_btn = exp;
    } else if mode == CaptureMode::Task {
        let tag_btn = Rect::new(rx, bar_y + 3.0, 32.0, 32.0);
        let tag_on = !app.writing.capture.tags.is_empty();
        let tag_choosing = choosing == Some(CaptureChoice::Tags);
        if tag_choosing {
            frame.rect_clipped(tag_btn, accent.soft, 16.0, panel);
        } else if tag_btn.contains(mouse.0, mouse.1) {
            frame.rect_clipped(tag_btn, p.ink_wash(), 16.0, panel);
        }
        icons::ui(
            frame,
            UiIcon::Hash,
            (tag_btn.x + 16.0, tag_btn.y + 16.0),
            15.0,
            if tag_on || tag_choosing {
                accent.text
            } else {
                p.text
            },
            panel,
        );
        hits.tag_toggle = tag_btn;
        rx -= 38.0;

        let day_btn = Rect::new(rx, bar_y + 3.0, 32.0, 32.0);
        let day_on = app.writing.capture.day.is_some();
        let day_choosing = choosing == Some(CaptureChoice::Day);
        if day_choosing {
            frame.rect_clipped(day_btn, accent.soft, 16.0, panel);
        } else if day_btn.contains(mouse.0, mouse.1) {
            frame.rect_clipped(day_btn, p.ink_wash(), 16.0, panel);
        }
        icons::ui(
            frame,
            UiIcon::Calendar,
            (day_btn.x + 16.0, day_btn.y + 16.0),
            15.0,
            if day_on || day_choosing {
                accent.text
            } else {
                p.text
            },
            panel,
        );
        hits.day_toggle = day_btn;
    }

    // Optional DayPicker popover anchored above the capture panel.
    if let Some((year, month)) = app.writing.capture.day_picker {
        let today = to_simple_date(local_today());
        let selected = app.writing.capture.day.map(to_simple_date);
        let picker_x = (panel.right() - 320.0).max(window.x + 12.0);
        let picker_y = (panel.y - 290.0).max(window.y + 12.0);
        hits.day_picker = draw_day_picker(
            frame,
            &p,
            accent,
            (picker_x, picker_y),
            (year, month),
            today,
            selected,
            Some(mouse),
        );
    }

    app.writing.capture.hits = hits;
}

fn draw_capture_field(
    app: &App,
    frame: &mut Frame<'_>,
    rect: Rect,
    field: &mut crate::field::TextField,
    focused: bool,
) -> Option<Rect> {
    let p = &app.palette;
    let accent = app.active_accent();
    let text = field.text();
    let size = 14.0;
    let line_h = 21.0;

    if text.is_empty() {
        let placeholder = match app.writing.capture.mode {
            CaptureMode::Thoughts => "記下一個念頭…",
            CaptureMode::Task => "新增待辦（按 Enter 繼續下一件）…",
            CaptureMode::Note => "開始寫一篇新筆記…",
        };
        frame.text(
            FontKind::Body,
            size,
            rect.x,
            rect.y + 16.0,
            placeholder,
            p.text_dim,
            rect,
        );
        if focused && app.blink.visible {
            let caret = Rect::new(rect.x, rect.y + 3.0, 1.8, 17.0);
            frame.rect_clipped(caret, accent.fill, 0.9, rect);
            return Some(caret);
        }
        return None;
    }

    let caret_byte = field.caret().min(text.len());
    let mut caret_rect = None;
    let mut y = rect.y;
    let mut offset = 0usize;
    for raw_line in text.split('\n') {
        let baseline = y + 16.0;
        if y + line_h >= rect.y && y <= rect.bottom() {
            frame.text(
                FontKind::Body,
                size,
                rect.x,
                baseline,
                raw_line,
                p.text,
                rect,
            );
        }
        let line_end = offset + raw_line.len();
        if focused && caret_byte >= offset && caret_byte <= line_end {
            let prefix = &raw_line[..(caret_byte - offset).min(raw_line.len())];
            let cx = rect.x + frame.measure(FontKind::Body, size, prefix);
            let cr = Rect::new(cx, y + 3.0, 1.8, 17.0);
            if app.blink.visible {
                frame.rect_clipped(cr, accent.fill, 0.9, rect);
            }
            caret_rect = Some(cr);
        }
        y += line_h;
        offset = line_end + 1;
    }
    caret_rect
}

/// Format a relative date label for display inside `CapturePanel` chips.
#[allow(dead_code)]
pub(crate) fn format_capture_day(day: DateKey) -> String {
    day.label_zh_tw(local_today())
}
