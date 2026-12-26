//! 外观设置页深浅卡片与强调色叶形色块的绘制，与 iPhone 的外观设置相同。

use dayleaf_config::ThemeChoice;
use dayleaf_render::{FontKind, Frame, Rect, StrokeStyle};
use dayleaf_theme::{Accent, Hue, Palette};

use super::*;
use crate::app::settings::themes::theme_choice_label;
use crate::layout::SettingsLayout;
use crate::layout::themes::CARD_PAGE_H;

const CARD_RADIUS: dayleaf_render::Corners = crate::theme::R_DAYCARD;
/// 色块上的示例文字。
const SAMPLE: &str = "文";
const SAMPLE_SIZE: f32 = 18.0;
const DOT: f32 = 18.0;
const DOT_RING: f32 = 26.0;
const DOT_RADIUS: dayleaf_render::Corners = dayleaf_render::Corners::leaf(9.0, 3.0);
const RING_RADIUS: dayleaf_render::Corners = dayleaf_render::Corners::leaf(12.0, 5.0);

pub(super) fn draw(app: &App, frame: &mut Frame<'_>, layout: &SettingsLayout) {
    let clip = layout.body;
    for (card, &rect) in ThemeChoice::ALL.into_iter().zip(&layout.theme_cards) {
        if rect.bottom() >= clip.y && rect.y <= clip.bottom() {
            draw_card(app, frame, card, rect, clip);
        }
    }
    let active = app.configured_accent_hue();
    for (hue, &rect) in Hue::ALL.into_iter().zip(&layout.accent_dots) {
        draw_dot(app, frame, hue, rect, hue == active, clip);
    }
}

fn draw_card(app: &App, frame: &mut Frame<'_>, card: ThemeChoice, rect: Rect, clip: Rect) {
    let p = &app.palette;
    let active = app.theme_choice == card;
    let page = Rect::new(rect.x, rect.y, rect.w, CARD_PAGE_H);
    let sides: &[bool] = match card {
        ThemeChoice::Auto => &[false, true],
        ThemeChoice::Light => &[false],
        ThemeChoice::Dark => &[true],
    };
    let part_w = page.w / sides.len() as f32;
    for (i, &dark) in sides.iter().enumerate() {
        let palette = Palette::for_dark(dark);
        let part = Rect::new(page.x + i as f32 * part_w, page.y, part_w, page.h);
        let corners = match (sides.len(), i) {
            (1, _) => CARD_RADIUS,
            (_, 0) => CARD_RADIUS.left(),
            _ => CARD_RADIUS.right(),
        };
        frame.rect_clipped(part, palette.editor_bg, corners, clip);
        let w = frame.measure_faux(FontKind::Ui, widgets::BOLD, SAMPLE_SIZE, SAMPLE);
        let x = part.x + (part.w - w) / 2.0;
        widgets::label_bold(
            frame,
            app,
            SAMPLE_SIZE,
            (x, part),
            SAMPLE,
            palette.text,
            clip,
        );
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
    let name = theme_choice_label(card);
    let w = frame.measure(FontKind::Ui, size, name);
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
        name,
        color,
        clip,
    );
}

fn draw_dot(app: &App, frame: &mut Frame<'_>, hue: Hue, rect: Rect, active: bool, clip: Rect) {
    let p = &app.palette;
    let fill = Accent::of(hue, p.dark).fill;
    let leaf = |size: f32| {
        Rect::new(
            rect.x + (rect.w - size) / 2.0,
            rect.y + (rect.h - size) / 2.0,
            size,
            size,
        )
    };
    frame.rect_clipped(leaf(DOT), fill, DOT_RADIUS, clip);
    if active {
        let ring = leaf(DOT_RING.min(rect.w)).inset(1.0, 1.0);
        frame.stroke_rounded(ring, RING_RADIUS, StrokeStyle::new(2.0), fill, clip);
    }
}
