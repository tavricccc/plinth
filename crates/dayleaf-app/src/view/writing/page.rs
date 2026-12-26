//! What the four pages have in common: their margins, the title, the labels, and the round-less
//! buttons beside a title.

use dayleaf_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::icons::{self, Direction, UiIcon};
use crate::theme::{R_CHIP, RADIUS_ROW};
use crate::view::writing::bold_text;
use crate::view::writing::tiles::{draw_chip, measure_chip};

/// Height of the title line, down to what follows it.
pub(crate) const HEAD_H: f32 = 42.0;
/// Height of the small words over a group of rows.
pub(crate) const LABEL_H: f32 = 28.0;
/// Text size of the pages, and of the quiet words on them.
pub(crate) const TEXT: f32 = 15.0;
pub(crate) const SMALL: f32 = 13.0;
/// Below this width a page is laid out like on a phone.
pub(crate) const NARROW: f32 = 600.0;

/// Height of a leaf of the week, and in a narrow window with the weekday over the number.
const WEEK_H: f32 = 46.0;
const WEEK_H_NARROW: f32 = 56.0;
/// Height of the line to write in, and the space around it.
pub(crate) const ENTRY_H: f32 = 46.0;
pub(crate) const ENTRY_GAP: f32 = 10.0;
/// Height of the tabs below the sheet of a narrow window.
pub(crate) const TABS_H: f32 = 58.0;

pub(crate) fn week_height(w: f32) -> f32 {
    if w < NARROW { WEEK_H_NARROW } else { WEEK_H }
}

/// Height of the title and the week over a day `w` wide.
pub(crate) fn header_height(w: f32) -> f32 {
    HEAD_H + week_height(w) + 14.0
}

/// Space on both sides of the text of a page.
pub(crate) fn margin(area: Rect) -> f32 {
    if area.w < NARROW { 20.0 } else { 36.0 }
}

/// Draw the title of a page with a quiet word beside it; returns where they end.
pub(crate) fn draw_title(
    app: &App,
    frame: &mut Frame<'_>,
    area: Rect,
    title: &str,
    sub: &str,
) -> f32 {
    let p = &app.palette;
    let (size, baseline) = (if area.w < NARROW { 24.0 } else { 26.0 }, area.y + 24.0);
    let end = bold_text(
        frame,
        size,
        area.x + margin(area),
        baseline,
        title,
        p.text,
        area,
    );
    frame.text(
        FontKind::Ui,
        TEXT,
        end + 11.0,
        baseline,
        sub,
        p.text_muted,
        area,
    )
}

/// The buttons at the right end of the title line, laid out from right to left.
pub(crate) struct HeadTools {
    right: f32,
    y: f32,
}

impl HeadTools {
    pub(crate) fn new(area: Rect) -> Self {
        Self {
            right: area.right() - margin(area) + 8.0,
            y: area.y - 1.0,
        }
    }

    fn place(&mut self, w: f32) -> Rect {
        let rect = Rect::new(self.right - w, self.y, w, 32.0);
        self.right = rect.x - 6.0;
        rect
    }

    pub(crate) fn icon(&mut self, app: &App, frame: &mut Frame<'_>, icon: UiIcon) -> Rect {
        let rect = self.place(34.0);
        let color = wash_when_hovered(app, frame, rect);
        icons::ui(frame, icon, center(rect), 18.0, color, rect);
        rect
    }

    pub(crate) fn arrow(&mut self, app: &App, frame: &mut Frame<'_>, dir: Direction) -> Rect {
        let rect = self.place(34.0);
        draw_arrow(app, frame, rect, dir);
        rect
    }

    pub(crate) fn chip(&mut self, app: &App, frame: &mut Frame<'_>, title: &str) -> Rect {
        let rect = self.place(measure_chip(frame, title, false));
        let (x, y) = app.page_mouse();
        let (p, accent) = (&app.palette, app.active_accent());
        draw_chip(
            frame,
            p,
            accent,
            rect,
            None,
            title,
            false,
            rect.contains(x, y),
            rect,
        );
        rect
    }
}

/// Draw an arrow that turns a page.
pub(crate) fn draw_arrow(app: &App, frame: &mut Frame<'_>, rect: Rect, dir: Direction) {
    let color = wash_when_hovered(app, frame, rect);
    icons::chevron(frame, center(rect), 9.0, dir, color, rect);
}

fn wash_when_hovered(app: &App, frame: &mut Frame<'_>, rect: Rect) -> dayleaf_render::Color {
    let (x, y) = app.page_mouse();
    if rect.contains(x, y) {
        frame.rounded(rect, app.palette.ink_wash(), RADIUS_ROW);
        app.palette.text
    } else {
        app.palette.text_muted
    }
}

fn center(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
}

/// Draw the quiet words over a group of rows, whose text starts at `x`.
pub(crate) fn draw_label(app: &App, frame: &mut Frame<'_>, x: f32, y: f32, text: &str, clip: Rect) {
    let color = app.palette.text_muted;
    frame.text(FontKind::Ui, SMALL, x, y + 17.0, text, color, clip);
}

/// One short sentence where there is nothing yet.
pub(crate) fn draw_none(app: &App, frame: &mut Frame<'_>, x: f32, y: f32, text: &str, clip: Rect) {
    let color = app.palette.text_dim;
    frame.text(FontKind::Ui, TEXT, x, y + 23.0, text, color, clip);
}

/// Draw the line to write in inside `bar` and remember where it is.
pub(crate) fn draw_entry(app: &mut App, frame: &mut Frame<'_>, bar: Rect) {
    use crate::app::Focus;
    use crate::app::workspace::writing::local_today;
    use dayleaf_i18n::t;

    let p = &app.palette.clone();
    let accent = app.active_accent();
    let mouse = app.page_mouse();
    crate::view::writing::paper::draw_raised(frame, p, bar, crate::theme::RADIUS_BAR);

    let mut entry = std::mem::take(&mut app.writing.entry);
    let (title, hint) = if entry.thought {
        (
            t!("writing-entry-thought"),
            t!("writing-entry-thought-hint"),
        )
    } else {
        (t!("writing-entry-task"), t!("writing-entry-task-hint"))
    };
    let w = frame.measure(FontKind::Ui, SMALL, title) + 20.0;
    let kind = Rect::new(bar.x + 6.0, bar.y + 6.0, w, bar.h - 12.0);
    frame.rounded(kind, accent.soft, R_CHIP);
    if kind.contains(mouse.0, mouse.1) {
        frame.rounded(kind, p.ink_wash(), R_CHIP);
    }
    let middle = bar.y + bar.h * 0.5;
    frame.text(
        FontKind::Ui,
        SMALL,
        kind.x + 10.0,
        middle + 4.7,
        title,
        accent.text,
        kind,
    );

    let mut right = bar.right() - 14.0;
    if let Some(day) = entry.understood_day(local_today()) {
        let x = right - frame.measure(FontKind::Ui, SMALL, &day);
        frame.text(FontKind::Ui, SMALL, x, middle + 4.7, &day, accent.text, bar);
        right = x - 10.0;
    }
    let x = kind.right() + 10.0;
    let field = Rect::new(x, bar.y + 6.0, (right - x).max(0.0), bar.h - 12.0);
    let caret = crate::view::fields::draw_bar_field_styled(
        app,
        frame,
        field,
        &mut entry.input,
        hint,
        app.focus == Focus::Entry,
        FontKind::Ui,
        TEXT,
        middle + 5.4,
    );
    if caret.is_some() {
        app.ime.cursor = caret;
    }
    entry.hits = crate::app::workspace::writing::entry::EntryHits { bar, kind };
    app.writing.entry = entry;
}
