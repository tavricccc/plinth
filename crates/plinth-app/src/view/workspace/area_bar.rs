//! Writing navigation and the shared quick capture button.

use plinth_render::{Frame, Rect};

use crate::app::App;
use crate::app::workspace::writing::{AreaBarHits, WritingArea};
use crate::icons::{self, UiIcon};
use crate::theme::SIDEBAR_AUTO_HIDE_WIDTH;
use crate::view::writing::paper::draw_floating;
use crate::view::writing::tiles::draw_plus_button;

/// Draw the narrow-window floating bottom area bar (`主頁 / 日曆 / 待辦` + `+`).
pub(crate) fn draw_area_bar(app: &mut App, frame: &mut Frame<'_>) {
    app.writing.area_bar_hits = AreaBarHits::default();
    if !app.writing_workspace() || app.library_root().is_none() || app.writing.capture.open {
        return;
    }

    let content = if app.layout.editor.w > 0.0 {
        app.layout.editor
    } else {
        app.layout.window
    };
    let p = &app.palette;
    let accent = app.active_accent();
    let mouse = app.mouse();

    if app.layout.window.w >= SIDEBAR_AUTO_HIDE_WIDTH {
        // An empty Home has its own primary action, and only notes leave the corner free.
        let shown = if app.library_shown() {
            !app.library.cards.is_empty()
        } else {
            app.calendar_shown() || app.tasks_shown() || app.active_is_markdown()
        };
        if !shown || content.w < 128.0 || content.h < 140.0 {
            return;
        }
        let rect = Rect::new(content.right() - 72.0, content.bottom() - 72.0, 48.0, 48.0);
        draw_plus_button(
            frame,
            p,
            (rect.x + 24.0, rect.y + 24.0),
            rect.contains(mouse.0, mouse.1),
            content,
        );
        app.writing.area_bar_hits.plus = rect;
        app.writing.area_bar_hits.bar = rect;
        return;
    }

    let bar_w = 520.0_f32.min((content.w - 24.0).max(240.0));
    let bar_x = content.x + (content.w - bar_w) * 0.5;
    let bar_y = content.bottom() - 12.0 - 48.0;

    // Soft fade backdrop behind the floating bar.
    let fade = Rect::new(content.x, bar_y - 16.0, content.w, 76.0);
    frame.rect_clipped(fade, p.editor_bg.alpha(0.86), 0.0, content);

    // Left 3-tab floating capsule (3 × 56×40 + 4px padding = 176×48).
    let pill = Rect::new(bar_x, bar_y, 176.0, 48.0);
    draw_floating(frame, p, pill, 24.0);

    let mut hits = AreaBarHits {
        bar: Rect::new(bar_x, bar_y, bar_w, 48.0),
        tabs: [
            (Rect::default(), WritingArea::Home),
            (Rect::default(), WritingArea::Calendar),
            (Rect::default(), WritingArea::Tasks),
        ],
        plus: Rect::default(),
    };

    for (i, area) in WritingArea::ALL.iter().copied().enumerate() {
        let tab = Rect::new(pill.x + 4.0 + i as f32 * 56.0, pill.y + 4.0, 56.0, 40.0);
        let active = app.writing.area == area && (app.writing.area_active || app.library_shown());
        let hovered = tab.contains(mouse.0, mouse.1);
        if active {
            frame.rect_clipped(tab, accent.soft, 20.0, pill);
        } else if hovered {
            frame.rect_clipped(tab, p.ink_wash(), 20.0, pill);
        }
        let icon = match area {
            WritingArea::Home => UiIcon::Home,
            WritingArea::Calendar => UiIcon::Calendar,
            WritingArea::Tasks => UiIcon::SquareCheck,
        };
        let fg = if active { accent.text } else { p.text };
        icons::with_emphasized(active && area != WritingArea::Calendar, || {
            icons::ui(
                frame,
                icon,
                (tab.x + tab.w * 0.5, tab.y + tab.h * 0.5),
                18.0,
                fg,
                pill,
            );
        });
        hits.tabs[i] = (tab, area);
    }

    // Right 48px monochrome ink `+` circular button.
    let plus_cx = bar_x + bar_w - 24.0;
    let plus_cy = bar_y + 24.0;
    let plus_rect = Rect::new(plus_cx - 24.0, plus_cy - 24.0, 48.0, 48.0);
    draw_plus_button(
        frame,
        p,
        (plus_cx, plus_cy),
        plus_rect.contains(mouse.0, mouse.1),
        content,
    );
    hits.plus = plus_rect;

    app.writing.area_bar_hits = hits;
}
