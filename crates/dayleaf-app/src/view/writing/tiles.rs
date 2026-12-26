//! Small controls the writing pages share: tiles, chips, checkboxes, segment buttons, marks.

use dayleaf_render::{Color, FontKind, Frame, Rect, Stroke};
use dayleaf_theme::Accent;

use super::snap_rect;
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
        frame.rect_clipped(rect, p.ink_wash(), R_CHIP, clip);
        if hovered {
            frame.rect_clipped(rect, p.ink_wash(), R_CHIP, clip);
        }
    }
    let fg = if selected { accent.text } else { p.text_muted };
    let cy = rect.y + rect.h * 0.5;
    let mut x = rect.x + 12.0;
    if let Some(icon) = icon {
        icons::ui(frame, icon, (x + 6.5, cy), 13.0, fg, clip);
        x += 19.0;
    }
    frame.text(FontKind::Ui, 13.0, x, cy + 4.5, title, fg, clip);
}

/// Side of a checkbox.
const BOX: f32 = 19.0;

/// Draw a checkbox: a leaf with a thin edge, filled with its mark once done. `share` is how much
/// of the mark is drawn already.
pub(crate) fn draw_todo_box(
    frame: &mut Frame<'_>,
    p: &Palette,
    accent: Accent,
    center: (f32, f32),
    done: bool,
    share: f32,
    clip: Rect,
) {
    let rect = snap_rect(
        Rect::new(center.0 - BOX * 0.5, center.1 - BOX * 0.5, BOX, BOX),
        frame.scale(),
    );
    if done {
        frame.rect_clipped(rect, accent.fill, R_BOX, clip);
        draw_mark(frame, center, 9.5, 1.8, share, accent.on_fill, clip);
    } else {
        let line = 1.25;
        let edge = rect.inset(line * 0.5, line * 0.5);
        let shape =
            dayleaf_render::rounded_outline(edge.x, edge.y, edge.w, edge.h, R_BOX - line * 0.5);
        frame.stroke(&shape, line, p.text_dim, clip);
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

/// Draw a crisp vector checkmark centered at `center`.
pub(crate) fn draw_checkmark(
    frame: &mut Frame<'_>,
    center: (f32, f32),
    size: f32,
    width: f32,
    color: Color,
    clip: Rect,
) {
    draw_mark(frame, center, size, width, 1.0, color, clip);
}

/// The first `share` of a checkmark, in the order a hand draws it.
fn draw_mark(
    frame: &mut Frame<'_>,
    (cx, cy): (f32, f32),
    size: f32,
    width: f32,
    share: f32,
    color: Color,
    clip: Rect,
) {
    /// Where the short stroke ends and the long one begins.
    const TURN: f32 = 0.35;
    let half = size * 0.5;
    let points =
        [(-0.85, 0.05), (-0.15, 0.7), (0.9, -0.65)].map(|(x, y)| (cx + half * x, cy + half * y));
    let stroke = |from: (f32, f32), to: (f32, f32), part: f32| {
        let part = part.clamp(0.0, 1.0);
        let (x, y) = (
            from.0 + (to.0 - from.0) * part,
            from.1 + (to.1 - from.1) * part,
        );
        Stroke::Line(from.0, from.1, x, y)
    };
    if share <= 0.0 {
        return;
    }
    let mut lines = vec![stroke(points[0], points[1], share / TURN)];
    if share > TURN {
        lines.push(stroke(points[1], points[2], (share - TURN) / (1.0 - TURN)));
    }
    frame.stroke(&lines, width, color, clip);
}

/// Draw the thumb of a list scrolled by `scroll` of at most `max`.
pub(crate) fn draw_thumb(frame: &mut Frame<'_>, p: &Palette, list: Rect, scroll: f32, max: f32) {
    if max <= 0.0 || list.h <= 0.0 {
        return;
    }
    let h = (list.h * list.h / (list.h + max)).max(24.0);
    let y = list.y + (list.h - h) * (scroll / max).clamp(0.0, 1.0);
    let thumb = Rect::new(list.right() - 7.0, y, 4.0, h);
    frame.rect_clipped(thumb, p.text.alpha(0.16), 2.0, list);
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
