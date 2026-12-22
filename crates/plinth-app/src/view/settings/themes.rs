//! 外观设置页主题卡片与强调色圆点的绘制，与 iPhone 的外观设置相同。

use plinth_render::{FontKind, Frame, Rect, StrokeStyle};
use plinth_theme::{Accent, Hue};

use super::*;
use crate::app::settings::themes::ThemeCard;
use crate::layout::SettingsLayout;
use crate::layout::themes::CARD_PAGE_H;

const CARD_RADIUS: f32 = 10.0;
/// 色块上的示例文字。
const SAMPLE: &str = "文";
const SAMPLE_SIZE: f32 = 18.0;
const DOT: f32 = 18.0;
const DOT_RING: f32 = 26.0;

pub(super) fn draw(app: &App, frame: &mut Frame<'_>, layout: &SettingsLayout) {
    let clip = layout.body;
    for (card, &rect) in app.theme_cards().into_iter().zip(&layout.theme_cards) {
        if rect.bottom() >= clip.y && rect.y <= clip.bottom() {
            draw_card(app, frame, card, rect, clip);
        }
    }
    let active = app.active_accent_dot();
    for (i, &rect) in layout.accent_dots.iter().enumerate() {
        draw_dot(app, frame, i, rect, active == Some(i), clip);
    }
}

fn draw_card(app: &App, frame: &mut Frame<'_>, card: ThemeCard, rect: Rect, clip: Rect) {
    let p = &app.palette;
    let active = app.theme_card_active(card);
    let page = Rect::new(rect.x, rect.y, rect.w, CARD_PAGE_H);
    let colors = app.theme_card_colors(card);
    let part_w = page.w / colors.len().max(1) as f32;
    for (i, &(background, text)) in colors.iter().enumerate() {
        let part = Rect::new(page.x + i as f32 * part_w, page.y, part_w, page.h);
        let left = if i == 0 { CARD_RADIUS } else { 0.0 };
        let right = if i + 1 == colors.len() {
            CARD_RADIUS
        } else {
            0.0
        };
        frame.rect_corners(part, background, [left, right, right, left], clip);
        let w = frame.measure_faux(FontKind::Ui, widgets::BOLD, SAMPLE_SIZE, SAMPLE);
        let x = part.x + (part.w - w) / 2.0;
        widgets::label_bold(frame, app, SAMPLE_SIZE, (x, part), SAMPLE, text, clip);
    }
    let (border, width) = if active {
        (p.accent, 2.5)
    } else {
        (p.border, 1.0)
    };
    frame.stroke_rounded(
        page.inset(width / 2.0, width / 2.0),
        CARD_RADIUS,
        StrokeStyle::new(width),
        border,
        clip,
    );

    let size = app.fonts.ui_small;
    let name = app.theme_card_name(card);
    let name = truncate_end(frame, &name, size, rect.w);
    let w = frame.measure(FontKind::Ui, size, &name);
    let line = Rect::new(
        rect.x,
        page.bottom() + 4.0,
        rect.w,
        rect.bottom() - page.bottom() - 4.0,
    );
    let color = if active {
        widgets::title_color(p)
    } else {
        p.text_muted
    };
    ui_text_small(
        frame,
        app,
        rect.x + (rect.w - w) / 2.0,
        line,
        &name,
        color,
        clip,
    );
}

/// 第 0 个圆点是主题自己的强调色，中间留空，与固定的色相区分。
fn draw_dot(app: &App, frame: &mut Frame<'_>, index: usize, rect: Rect, active: bool, clip: Rect) {
    let p = &app.palette;
    let hue = index.checked_sub(1).and_then(|i| Hue::ALL.get(i));
    let fill = match hue {
        Some(&hue) => Accent::of(hue, p.dark).fill,
        None => app.theme_accent(),
    };
    let circle = |size: f32| {
        Rect::new(
            rect.x + (rect.w - size) / 2.0,
            rect.y + (rect.h - size) / 2.0,
            size,
            size,
        )
    };
    frame.rect_clipped(circle(DOT), fill, DOT / 2.0, clip);
    if hue.is_none() {
        let hole = DOT * 0.45;
        frame.rect_clipped(circle(hole), widgets::card_bg(p), hole / 2.0, clip);
    }
    if active {
        let ring = circle(DOT_RING.min(rect.w)).inset(1.0, 1.0);
        frame.stroke_rounded(ring, ring.w / 2.0, StrokeStyle::new(2.0), fill, clip);
    }
}
