//! Paper and floating surfaces with two-layer paper shadows and crisp physical-pixel hairlines.

use plinth_render::{Color, Frame, Rect};

use super::{hairline, snap_rect};
use crate::theme::Palette;

/// Draw the two-layer paper shadow behind `rect` without painting `rect`'s interior.
///
/// Mirrors `docs/windows-redesign-plan.md` §4.1:
/// - Tight contact layer: black 6% light / 50% dark, blur 1.5, offset y +1
/// - Ambient layer: black 8% light / 45% dark, blur `ambient_blur` (14 for paper/cards, 10 for small day cards), offset y +7
pub(crate) fn draw_paper_shadow(
    frame: &mut Frame<'_>,
    p: &Palette,
    rect: Rect,
    radius: f32,
    ambient_blur: f32,
) {
    let covered = Some(frame.covered(rect, radius));
    let (tight_a, ambient_a) = if p.dark { (0.50, 0.45) } else { (0.06, 0.08) };
    frame.shadow(
        rect,
        radius,
        1.5,
        1.0,
        Color::hex(0x000000).alpha(tight_a),
        covered,
    );
    frame.shadow(
        rect,
        radius,
        ambient_blur,
        7.0,
        Color::hex(0x000000).alpha(ambient_a),
        covered,
    );
}

/// Draw a paper card/sheet: two-layer paper shadow, opaque fill, and 1-physical-pixel border.
pub(crate) fn draw_paper(frame: &mut Frame<'_>, p: &Palette, rect: Rect, radius: f32, fill: Color) {
    draw_paper_with_blur(frame, p, rect, radius, fill, 14.0);
}

/// Draw a paper card with a custom ambient shadow blur (e.g. `10.0` for compact calendar `DayCards`).
pub(crate) fn draw_paper_with_blur(
    frame: &mut Frame<'_>,
    p: &Palette,
    rect: Rect,
    radius: f32,
    fill: Color,
    ambient_blur: f32,
) {
    let scale = frame.scale();
    let snapped = snap_rect(rect, scale);
    let px = hairline(scale);
    draw_paper_shadow(frame, p, snapped, radius, ambient_blur);
    let covered = frame.covered(snapped, radius);
    let edge = snapped.inset(-px, -px);
    frame.rect_except(edge, fill, radius + px, covered);
    frame.rect_except(edge, p.paper_tokens().border, radius + px, covered);
    frame.rounded(snapped, fill, radius);
}

/// Draw a floating surface (96% `popup_bg` + 1-physical-pixel `border` + `floating` shadow).
///
/// Desktop replacement for iOS Liquid Glass (`docs/windows-redesign-plan.md` §4.1 & §6.2).
pub(crate) fn draw_floating(frame: &mut Frame<'_>, p: &Palette, rect: Rect, radius: f32) {
    let scale = frame.scale();
    let snapped = snap_rect(rect, scale);
    let px = hairline(scale);
    let covered = frame.covered(snapped, radius);
    let shadow_a = if p.dark { 0.50 } else { 0.14 };
    frame.shadow(
        snapped,
        radius,
        24.0,
        10.0,
        Color::hex(0x000000).alpha(shadow_a),
        Some(covered),
    );
    // Opaque: without a backdrop blur, see-through panels just show garbled text underneath.
    let fill = p.popup_bg.alpha(1.0);
    let edge = snapped.inset(-px, -px);
    frame.rect_except(edge, p.paper_tokens().border, radius + px, covered);
    frame.rounded(snapped, fill, radius);
}
