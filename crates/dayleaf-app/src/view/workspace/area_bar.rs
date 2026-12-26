//! The four places as tabs below the page of a narrow window.

use dayleaf_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::app::workspace::writing::WritingArea;
use crate::icons;
use crate::theme::R_DAYCARD;

const LABEL: f32 = 11.0;

pub(crate) fn draw(app: &mut App, frame: &mut Frame<'_>) {
    app.writing.tabs.clear();
    let area = app.layout.tabs;
    if area.h <= 0.0 {
        return;
    }
    let p = &app.palette;
    let accent = app.active_accent();
    let mouse = app.page_mouse();
    frame.rect(area, p.editor_bg);
    let inner = area.inset(12.0, 4.0);
    let w = inner.w / WritingArea::ALL.len() as f32;
    let place = app.writing_place();
    let mut tabs = Vec::with_capacity(WritingArea::ALL.len());
    for (i, area) in WritingArea::ALL.into_iter().enumerate() {
        let tab = Rect::new(
            inner.x + i as f32 * w + 2.0,
            inner.y,
            w - 4.0,
            inner.h - 2.0,
        );
        let active = place == area;
        if active {
            frame.rounded(tab, accent.soft, R_DAYCARD);
        } else if tab.contains(mouse.0, mouse.1) {
            frame.rounded(tab, p.ink_wash(), R_DAYCARD);
        }
        let color = if active { accent.text } else { p.text_muted };
        let cx = tab.x + tab.w * 0.5;
        icons::ui(frame, area.icon(), (cx, tab.y + 17.0), 20.0, color, tab);
        let title = area.title();
        let x = cx - frame.measure(FontKind::Ui, LABEL, title) * 0.5;
        frame.text(FontKind::Ui, LABEL, x, tab.y + 40.0, title, color, tab);
        tabs.push((tab, area));
    }
    app.writing.tabs = tabs;
}
