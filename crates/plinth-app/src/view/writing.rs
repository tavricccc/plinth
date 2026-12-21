//! Shared writing-mode UI primitives aligned with `docs/windows-redesign-plan.md` §4.

pub(crate) mod day_picker;
pub(crate) mod notice;
pub(crate) mod paper;
pub(crate) mod tiles;

use plinth_render::{Color, Faux, FontKind, Frame, Rect};

/// Bold face of a font, real when the family has one and drawn heavier when it has not.
pub(crate) const BOLD: Faux = Faux {
    bold: true,
    italic: false,
    weight: None,
};

/// Draw a bold heading in the interface font (which is the note font in the writing workspace)
/// with its baseline at `y`; returns the x where the text ends.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bold_text(
    frame: &mut Frame<'_>,
    size: f32,
    x: f32,
    y: f32,
    text: &str,
    color: Color,
    clip: Rect,
) -> f32 {
    frame.text_faux(FontKind::Ui, BOLD, size, x, y, text, color, clip)
}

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

/// Draw a 1-physical-pixel rounded outline just outside `rect`.
///
/// Only the ring itself is painted, so it can go over a fill that is already drawn, translucent
/// or not.
pub(crate) fn stroke_hairline_outside(
    frame: &mut Frame<'_>,
    rect: Rect,
    radius: f32,
    color: Color,
) {
    use std::f32::consts::{FRAC_PI_2, PI};

    use plinth_render::Stroke;

    let scale = frame.scale();
    let snapped = snap_rect(rect, scale);
    let px = hairline(scale);
    // The centre line of the ring, half a pixel outside the edge.
    let ring = snapped.inset(-px * 0.5, -px * 0.5);
    let r = (radius + px * 0.5)
        .min(ring.w * 0.5)
        .min(ring.h * 0.5)
        .max(0.0);
    let (x0, y0, x1, y1) = (ring.x, ring.y, ring.right(), ring.bottom());
    let shapes = [
        Stroke::Line(x0 + r, y0, x1 - r, y0),
        Stroke::Line(x1, y0 + r, x1, y1 - r),
        Stroke::Line(x1 - r, y1, x0 + r, y1),
        Stroke::Line(x0, y1 - r, x0, y0 + r),
        Stroke::Arc(x0 + r, y0 + r, r, -PI, -FRAC_PI_2),
        Stroke::Arc(x1 - r, y0 + r, r, -FRAC_PI_2, 0.0),
        Stroke::Arc(x1 - r, y1 - r, r, 0.0, FRAC_PI_2),
        Stroke::Arc(x0 + r, y1 - r, r, FRAC_PI_2, PI),
    ];
    let clip = snapped.inset(-2.0 * px - 1.0, -2.0 * px - 1.0);
    frame.stroke(&shapes, px, color, clip);
}
