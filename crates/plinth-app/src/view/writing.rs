//! Shared writing-mode UI primitives aligned with `docs/windows-redesign-plan.md` §4.

pub(crate) mod day_picker;
pub(crate) mod notice;
pub(crate) mod paper;
pub(crate) mod tiles;

use plinth_render::{Color, Frame, Rect};

/// Return the logical width of exactly 1 physical pixel at `scale` (e.g. `0.667` at 150%).
pub(crate) fn hairline(scale: f32) -> f32 {
    1.0 / scale.max(1.0)
}

/// Snap a logical coordinate to the nearest physical pixel boundary.
pub(crate) fn snap(value: f32, scale: f32) -> f32 {
    let s = scale.max(1.0);
    (value * s).round() / s
}

/// Snap all four edges of `rect` to the physical pixel grid.
pub(crate) fn snap_rect(rect: Rect, scale: f32) -> Rect {
    let x0 = snap(rect.x, scale);
    let y0 = snap(rect.y, scale);
    let x1 = snap(rect.right(), scale);
    let y1 = snap(rect.bottom(), scale);
    Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

/// Draw a 1-physical-pixel border around the outside of `rect` clipped cleanly against `rect`'s interior.
pub(crate) fn stroke_hairline_outside(
    frame: &mut Frame<'_>,
    rect: Rect,
    radius: f32,
    color: Color,
) {
    let scale = frame.scale();
    let snapped = snap_rect(rect, scale);
    let px = hairline(scale);
    let covered = frame.covered(snapped, radius);
    frame.rect_except(snapped.inset(-px, -px), color, radius + px, covered);
}

/// Draw a 1-physical-pixel border inside `rect`.
pub(crate) fn stroke_hairline_inside(
    frame: &mut Frame<'_>,
    rect: Rect,
    radius: f32,
    fill: Color,
    border: Color,
) {
    let scale = frame.scale();
    let snapped = snap_rect(rect, scale);
    let px = hairline(scale);
    frame.rounded(snapped, border, radius);
    let inner = snapped.inset(px, px);
    if inner.w > 0.0 && inner.h > 0.0 {
        frame.rounded(inner, fill, (radius - px).max(0.0));
    }
}

/// Draw a solid stroke ring of `width` logical pixels around `rect` (e.g. 2px focus/selection ring).
pub(crate) fn stroke_ring(
    frame: &mut Frame<'_>,
    rect: Rect,
    radius: f32,
    width: f32,
    color: Color,
) {
    let scale = frame.scale();
    let snapped = snap_rect(rect, scale);
    let w = snap(width, scale).max(hairline(scale));
    let covered = frame.covered(snapped, radius);
    frame.rect_except(snapped.inset(-w, -w), color, radius + w, covered);
}
