//! 顶栏右端文档操作按钮的绘制：展开大纲、更多操作（`⋯`）。

use super::*;
use crate::app::workspace::doc_chrome::DocActionButton;

/// 绘制顶栏右端的文档操作按钮；不在前台的窗格画得较淡。
pub(in crate::view) fn draw_doc_buttons(app: &App, frame: &mut Frame<'_>, front: bool) {
    let dim = if front { 1.0 } else { 0.72 };
    frame.with_opacity(dim, |frame| {
        draw_doc_outline_toggle(app, frame);
        draw_doc_actions(app, frame, front);
    });
}

/// 绘制展开大纲的按钮；大纲展开后不显示。
fn draw_doc_outline_toggle(app: &App, frame: &mut Frame<'_>) {
    let rect = app.layout.doc_outline_toggle;
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let p = &app.palette;
    let clip = rect.intersect(app.layout.window);
    let hovered = app.shell_hovered(rect, clip);
    draw_button(frame, p, rect, clip, hovered, false);
    let color = if hovered { p.text } else { p.chrome_icon() };
    let (cx, cy) = center(rect);
    let outline_right = app.config.ui_outline_side == Some(plinth_config::OutlineSide::Right);
    let left = cx - 6.5;
    let right = cx + 6.5;
    let bars = [(cy - 4.0, 13.0), (cy, 9.0), (cy + 4.0, 11.0)];
    let strokes = bars.map(|(y, len)| {
        if outline_right {
            plinth_render::Stroke::Line(right - len, y, right, y)
        } else {
            plinth_render::Stroke::Line(left, y, left + len, y)
        }
    });
    frame.stroke(&strokes, 1.4, color, clip);
}

/// 绘制更多操作按钮（`⋯`）。
fn draw_doc_actions(app: &App, frame: &mut Frame<'_>, front: bool) {
    let capsule = app.layout.doc_actions;
    if capsule.w <= 0.0 || capsule.h <= 0.0 {
        return;
    }
    let p = &app.palette;
    let rects = app.doc_action_rects();
    let clip = capsule.intersect(app.layout.window);
    for (rect, button) in rects {
        let hovered = app.shell_hovered(rect, clip);
        let active = front && app.overlays.menu_button == Some(MenuButton::DocMore);
        draw_button(frame, p, rect, clip, hovered, active);
        let color = if active || hovered {
            p.text
        } else {
            p.chrome_icon()
        };
        let icon = match button {
            DocActionButton::Outline => icons::UiIcon::List,
            DocActionButton::More => icons::UiIcon::Ellipsis,
        };
        icons::with_emphasized(active, || {
            icons::ui(frame, icon, center(rect), 14.5, color, clip);
        });
    }
}
