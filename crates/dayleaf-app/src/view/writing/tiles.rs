//! Reusable interactive writing controls (`ActionTile`, `SegmentButton`, `Chip`, `TodoBox`,
//! `SelectionDot`, `PlusButton`, `AddTaskButton`, the row that adds a todo, `DoneButton`, `CardLabel`, `EmptyMessage`,
//! `TimeLabel`).

use dayleaf_render::{Color, FontKind, Frame, Rect, Stroke};
use dayleaf_theme::Accent;

use super::{hairline, snap_rect, stroke_hairline_outside};
use crate::icons::{self, UiIcon};
use crate::theme::{Palette, R_BOX, R_CHIP};

/// Visual state for interactive tiles, chips, and buttons.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TileState {
    pub active: bool,
    pub hovered: bool,
    pub destructive: bool,
    pub disabled: bool,
}

/// Width of a desktop toolbar `ActionTile`: icon and label side by side.
pub(crate) fn measure_action_tile(frame: &mut Frame<'_>, label: &str) -> f32 {
    (10.0 + 15.0 + 6.0 + frame.measure(FontKind::Ui, 13.0, label) + 12.0).round()
}

/// Draw an `ActionTile` (toolbar button: icon 15 then a 13px label, washed on hover).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_action_tile(
    frame: &mut Frame<'_>,
    p: &Palette,
    accent: Accent,
    rect: Rect,
    icon: UiIcon,
    label: &str,
    state: TileState,
    clip: Rect,
) {
    let opacity = if state.disabled { 0.35 } else { 1.0 };
    frame.with_opacity(opacity, |frame| {
        if state.active {
            frame.rect_clipped(rect, accent.soft, R_CHIP, clip);
        } else if state.hovered && !state.disabled {
            frame.rect_clipped(rect, p.ink_wash(), R_CHIP, clip);
        }
        let fg = if state.active {
            accent.text
        } else if state.destructive {
            p.error
        } else {
            p.text
        };
        let cy = rect.y + rect.h * 0.5;
        icons::ui(frame, icon, (rect.x + 17.5, cy), 15.0, fg, clip);
        frame.text(FontKind::Ui, 13.0, rect.x + 31.0, cy + 4.5, label, fg, clip);
    });
}

/// Width of a `SegmentButton`.
pub(crate) fn measure_segment_button(frame: &mut Frame<'_>, title: &str, count: usize) -> f32 {
    let mut w = 24.0 + frame.measure(FontKind::Ui, 13.0, title);
    if count > 0 {
        let s = count.to_string();
        w += 5.0 + frame.measure(FontKind::Ui, 12.0, &s);
    }
    w.max(44.0)
}

/// Draw one of a few words to choose from (height 32, `R_CHIP`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_segment_button(
    frame: &mut Frame<'_>,
    p: &Palette,
    accent: Accent,
    rect: Rect,
    title: &str,
    count: usize,
    selected: bool,
    hovered: bool,
    clip: Rect,
) {
    if selected {
        frame.rect_clipped(rect, accent.soft, R_CHIP, clip);
    } else if hovered {
        frame.rect_clipped(rect, p.ink_wash(), R_CHIP, clip);
    }
    let fg = if selected { accent.text } else { p.text_muted };
    let cy = rect.y + rect.h * 0.5;
    let mut x = rect.x + 12.0;
    let total_w = measure_segment_button(frame, title, count);
    if total_w < rect.w {
        x = rect.x + (rect.w - (total_w - 24.0)) * 0.5;
    }
    frame.text(FontKind::Ui, 13.0, x, cy + 4.5, title, fg, clip);
    x += frame.measure(FontKind::Ui, 13.0, title);
    if count > 0 {
        x += 5.0;
        let s = count.to_string();
        frame.text(FontKind::Ui, 12.0, x, cy + 4.0, &s, fg.alpha(0.62), clip);
    }
}

/// Measure a `Chip` width (height >= 30, horizontal padding 12).
pub(crate) fn measure_chip(frame: &mut Frame<'_>, title: &str, has_icon: bool) -> f32 {
    let text_w = frame.measure(FontKind::Ui, 13.0, title);
    let icon_w = if has_icon { 13.0 + 6.0 } else { 0.0 };
    (24.0 + icon_w + text_w).max(40.0)
}

/// Place chips of `widths` one after the other in rows as wide as `room`: the x and the row of each,
/// and the number of rows.
pub(crate) fn flow_chips(widths: &[f32], room: f32) -> (Vec<(f32, usize)>, usize) {
    const GAP: f32 = 8.0;
    let (mut x, mut row) = (0.0, 0);
    let places = widths
        .iter()
        .map(|w| {
            if x > 0.0 && x + w > room {
                (x, row) = (0.0, row + 1);
            }
            let place = (x, row);
            x += w + GAP;
            place
        })
        .collect();
    (places, if widths.is_empty() { 0 } else { row + 1 })
}

/// Draw a selectable `Chip` (tag filter, date choice, capture option).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_chip(
    frame: &mut Frame<'_>,
    p: &Palette,
    accent: Accent,
    rect: Rect,
    icon: Option<UiIcon>,
    title: &str,
    selected: bool,
    hovered: bool,
    clip: Rect,
) {
    if selected {
        frame.rect_clipped(rect, accent.soft, R_CHIP, clip);
    } else {
        frame.rect_clipped(rect, p.popup_bg, R_CHIP, clip);
        if hovered {
            frame.rect_clipped(rect, p.ink_wash(), R_CHIP, clip);
        }
        stroke_hairline_outside(frame, rect, R_CHIP, p.paper_tokens().border);
    }
    let fg = if selected { accent.text } else { p.text };
    let cy = rect.y + rect.h * 0.5;
    let mut x = rect.x + 12.0;
    if let Some(icon) = icon {
        icons::ui(frame, icon, (x + 6.5, cy), 13.0, fg, clip);
        x += 19.0;
    }
    frame.text(FontKind::Ui, 13.0, x, cy + 4.5, title, fg, clip);
}

/// Draw a `TodoBox` (18×18 checkbox with `R_BOX` 5, accent fill + checkmark when done).
pub(crate) fn draw_todo_box(
    frame: &mut Frame<'_>,
    p: &Palette,
    accent: Accent,
    center: (f32, f32),
    done: bool,
    clip: Rect,
) {
    let size = 18.0;
    let rect = snap_rect(
        Rect::new(center.0 - size * 0.5, center.1 - size * 0.5, size, size),
        frame.scale(),
    );
    if done {
        frame.rect_clipped(rect, accent.fill, R_BOX, clip);
        draw_checkmark(frame, center, 9.5, 1.7, accent.on_fill, clip);
    } else {
        let stroke = 1.5;
        frame.rect_clipped(rect, p.text_dim, R_BOX, clip);
        let inner = rect.inset(stroke, stroke);
        frame.rect_clipped(inner, p.editor_bg, R_BOX - stroke, clip);
    }
}

/// Draw the mark beside a chosen block, as small as the checkboxes of the text.
pub(crate) fn draw_selection_dot(
    frame: &mut Frame<'_>,
    accent: Accent,
    center: (f32, f32),
    clip: Rect,
) {
    let d = 16.0;
    let rect = Rect::new(center.0 - d * 0.5, center.1 - d * 0.5, d, d);
    frame.rect_clipped(rect, accent.fill, d * 0.5, clip);
    draw_checkmark(frame, center, 7.5, 1.4, accent.on_fill, clip);
}

/// Draw the large monochrome ink `+` circular button (48px, `ink_button` shadow).
pub(crate) fn draw_plus_button(
    frame: &mut Frame<'_>,
    p: &Palette,
    center: (f32, f32),
    hovered: bool,
    clip: Rect,
) {
    let d = 48.0;
    let rect = Rect::new(center.0 - d * 0.5, center.1 - d * 0.5, d, d);
    let covered = Some(frame.covered(rect, d * 0.5));
    frame.shadow(
        rect,
        d * 0.5,
        12.0,
        6.0,
        Color::hex(0x000000).alpha(0.18),
        covered,
    );
    let bg = if hovered { p.text.alpha(0.88) } else { p.text };
    frame.rect_clipped(rect, bg, d * 0.5, clip);
    draw_plus_glyph(frame, center, 16.0, 2.2, p.on_ink(), clip);
}

/// Draw the small circular `+` task button (22px, `ink_wash` fill).
pub(crate) fn draw_add_task_button(
    frame: &mut Frame<'_>,
    p: &Palette,
    center: (f32, f32),
    hovered: bool,
    clip: Rect,
) {
    let d = 22.0;
    let rect = Rect::new(center.0 - d * 0.5, center.1 - d * 0.5, d, d);
    let bg = if hovered { p.ink_tile() } else { p.ink_wash() };
    frame.rect_clipped(rect, bg, d * 0.5, clip);
    let fg = if hovered { p.text } else { p.text_muted };
    draw_plus_glyph(frame, center, 9.0, 1.5, fg, clip);
}

/// Draw the row after the last todo that adds one more. Its plus stands where the others have
/// their checkbox, and its words where they have theirs.
pub(crate) fn draw_add_todo_row(
    frame: &mut Frame<'_>,
    p: &Palette,
    row: Rect,
    hovered: bool,
    clip: Rect,
) {
    if hovered {
        frame.rect_clipped(row, p.ink_wash(), crate::theme::RADIUS_SMALL, clip);
    }
    let fg = if hovered { p.text } else { p.text_muted };
    let cy = row.y + row.h * 0.5;
    draw_plus_glyph(frame, (row.x + 18.0, cy), 12.0, 1.5, fg, clip);
    let label = dayleaf_i18n::t!("todo-add");
    frame.text(
        FontKind::Body,
        14.0,
        row.x + 38.0,
        cy + 5.0,
        label,
        fg,
        clip,
    );
}

/// Draw the round monochrome `DoneButton` (28px circle with checkmark).
pub(crate) fn draw_done_button(
    frame: &mut Frame<'_>,
    p: &Palette,
    center: (f32, f32),
    hovered: bool,
    clip: Rect,
) {
    let d = 28.0;
    let rect = Rect::new(center.0 - d * 0.5, center.1 - d * 0.5, d, d);
    let bg = if hovered { p.text.alpha(0.88) } else { p.text };
    frame.rect_clipped(rect, bg, d * 0.5, clip);
    draw_checkmark(frame, center, 11.0, 1.8, p.on_ink(), clip);
}

/// Draw a centered empty-state message with a subtle icon and 14px muted label.
pub(crate) fn draw_empty_message(
    frame: &mut Frame<'_>,
    p: &Palette,
    area: Rect,
    icon: UiIcon,
    message: &str,
) {
    let cx = area.x + area.w * 0.5;
    let cy = area.y + area.h * 0.44;
    icons::ui(frame, icon, (cx, cy - 16.0), 28.0, p.text_dim, area);
    let w = frame.measure(FontKind::Ui, 14.0, message);
    frame.text(
        FontKind::Ui,
        14.0,
        cx - w * 0.5,
        cy + 16.0,
        message,
        p.text_muted,
        area,
    );
}

/// Draw a `TimeLabel` (12px muted timestamp such as `"14:20"`).
pub(crate) fn draw_time_label(
    frame: &mut Frame<'_>,
    p: &Palette,
    pos: (f32, f32),
    time: &str,
    clip: Rect,
) {
    frame.text(FontKind::Ui, 12.0, pos.0, pos.1, time, p.text_muted, clip);
}

/// Draw a 1-physical-pixel horizontal divider line.
pub(crate) fn draw_divider(frame: &mut Frame<'_>, p: &Palette, x: f32, y: f32, w: f32, clip: Rect) {
    let px = hairline(frame.scale());
    let rect = Rect::new(x, super::snap(y, frame.scale()), w, px);
    frame.rect_clipped(rect, p.paper_tokens().border, 0.0, clip);
}

/// Draw a crisp vector checkmark centered at `center`.
pub(crate) fn draw_checkmark(
    frame: &mut Frame<'_>,
    (cx, cy): (f32, f32),
    size: f32,
    width: f32,
    color: Color,
    clip: Rect,
) {
    let half = size * 0.5;
    let lines = [
        Stroke::Line(
            cx - half * 0.85,
            cy + half * 0.05,
            cx - half * 0.15,
            cy + half * 0.7,
        ),
        Stroke::Line(
            cx - half * 0.15,
            cy + half * 0.7,
            cx + half * 0.9,
            cy - half * 0.65,
        ),
    ];
    frame.stroke(&lines, width, color, clip);
}

/// Draw a crisp vector `+` glyph centered at `center`.
pub(crate) fn draw_plus_glyph(
    frame: &mut Frame<'_>,
    (cx, cy): (f32, f32),
    size: f32,
    width: f32,
    color: Color,
    clip: Rect,
) {
    let half = size * 0.5;
    let lines = [
        Stroke::Line(cx - half, cy, cx + half, cy),
        Stroke::Line(cx, cy - half, cx, cy + half),
    ];
    frame.stroke(&lines, width, color, clip);
}

/// Truncate `text` with `"…"` so it fits within `max_w` logical pixels.
pub(crate) fn truncate_to_width(
    frame: &mut Frame<'_>,
    font: FontKind,
    size: f32,
    text: &str,
    max_w: f32,
) -> String {
    if frame.measure(font, size, text) <= max_w {
        return text.to_owned();
    }
    let ellipsis = "…";
    let ellipsis_w = frame.measure(font, size, ellipsis);
    let budget = (max_w - ellipsis_w).max(0.0);
    let mut out = String::new();
    let mut used = 0.0;
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let cw = frame.measure(font, size, s);
        if used + cw > budget {
            break;
        }
        used += cw;
        out.push(ch);
    }
    out.push_str(ellipsis);
    out
}
