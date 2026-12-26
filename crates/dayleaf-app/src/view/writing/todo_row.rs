//! A task as a row, the same on every page: tick it at the left, write in it by pressing its words.

use dayleaf_markdown::daily::DateKey;
use dayleaf_markdown::task_words::day_name;
use dayleaf_markdown::todos::Todo;
use dayleaf_render::{Color, FontKind, Frame, Rect};

use super::page::{SMALL, TEXT};
use super::tiles::draw_todo_box;
use crate::app::workspace::writing::TodoHits;
use crate::app::{App, Focus};
use crate::theme::RADIUS_ROW;

/// How far the wash of a row reaches past its box and its last word.
pub(crate) const BLEED: f32 = 8.0;
const LINE: f32 = 23.0;
const PAD: f32 = 6.5;
const BOX: f32 = 19.0;
const GAP: f32 = 11.0;

/// What the rows of one list share.
#[derive(Clone, Copy)]
pub(crate) struct TodoRows {
    pub today: DateKey,
    /// The day the list is for, which its rows need not say again.
    pub on: Option<DateKey>,
    /// Column of the boxes and the words.
    pub x: f32,
    pub w: f32,
    pub clip: Rect,
}

impl TodoRows {
    /// Draw `todo` at `y`; returns the height of its row.
    pub(crate) fn draw(
        &self,
        app: &mut App,
        frame: &mut Frame<'_>,
        y: f32,
        todo: &Todo,
        hits: &mut TodoHits,
    ) -> f32 {
        let p = app.palette;
        let accent = app.active_accent();
        let clip = self.clip;
        let editing =
            (app.writing.editing.as_ref()).is_some_and(|(edited, _)| edited.id == todo.id);
        let text_x = self.x + BOX + GAP;
        let end = self.x + self.w;

        let meta = if editing {
            Vec::new()
        } else {
            self.meta(app, todo)
        };
        let meta_w: f32 = (meta.iter())
            .map(|(word, _)| frame.measure(FontKind::Ui, SMALL, word) + 10.0)
            .sum();
        let room = (end - meta_w - text_x).max(60.0);
        let lines =
            crate::layout::wrap_text(&todo.text, room, |s| frame.measure(FontKind::Ui, TEXT, s));
        let count = if editing { 1 } else { lines.len().max(1) };
        let h = count as f32 * LINE + PAD * 2.0;
        let row = Rect::new(self.x - BLEED, y, self.w + BLEED * 2.0, h);
        if row.bottom() < clip.y || row.y > clip.bottom() {
            return h;
        }

        let mouse = app.page_mouse();
        if !editing && row.contains(mouse.0, mouse.1) {
            frame.rect_clipped(row, p.ink_wash(), RADIUS_ROW, clip);
        }
        let middle = y + PAD + LINE * 0.5;
        let share = app.tick_share(&todo.id);
        let center = (self.x + BOX * 0.5, middle);
        draw_todo_box(frame, &p, accent, center, todo.done, share, clip);
        let boxed = Rect::new(row.x, row.y, text_x - row.x - 4.0, h);
        hits.boxes.push((boxed.intersect(clip), todo.clone()));

        let baseline = middle + 5.4;
        if editing && let Some((edited, mut field)) = app.writing.editing.take() {
            let edit = Rect::new(text_x - 8.0, row.y, end + BLEED - text_x + 8.0, h);
            frame.rect_clipped(edit, p.ink_wash(), RADIUS_ROW, clip);
            let caret = crate::view::fields::draw_bar_field_styled(
                app,
                frame,
                Rect::new(text_x, row.y, end - text_x, h),
                &mut field,
                "",
                app.focus == Focus::TaskInline,
                FontKind::Ui,
                TEXT,
                baseline,
            );
            if caret.is_some() {
                app.ime.cursor = caret;
            }
            hits.editor = edit;
            app.writing.editing = Some((edited, field));
            return h;
        }

        let color = if todo.done { p.text_dim } else { p.text };
        for (i, line) in lines.iter().enumerate() {
            let y = baseline + i as f32 * LINE;
            let right = frame.text(FontKind::Ui, TEXT, text_x, y, line, color, clip);
            if todo.done {
                let struck = Rect::new(text_x, y - 5.5, (right - text_x) * share, 1.0);
                frame.rect_clipped(struck, p.text_dim, 0.0, clip);
            }
        }
        let mut x = end - meta_w;
        for (word, color) in &meta {
            x += 10.0;
            x = frame.text(FontKind::Ui, SMALL, x, baseline - 0.6, word, *color, clip);
        }
        let words = Rect::new(boxed.right(), row.y, row.right() - boxed.right(), h);
        hits.rows.push((words.intersect(clip), todo.clone()));
        h
    }

    /// The tags and the day at the end of a row.
    fn meta(&self, app: &App, todo: &Todo) -> Vec<(String, Color)> {
        let p = &app.palette;
        let quiet = if todo.done { p.text_dim } else { p.text_muted };
        let mut meta = Vec::new();
        for tag in todo.tags.iter().take(2) {
            meta.push((format!("#{tag}"), quiet));
        }
        if todo.tags.len() > 2 {
            meta.push((format!("+{}", todo.tags.len() - 2), quiet));
        }
        if let Some(day) = todo.day.filter(|&day| self.on != Some(day)) {
            let late = !todo.done && day < self.today;
            let color = if late { p.late_color() } else { quiet };
            meta.push((day_name(day, self.today), color));
        }
        meta
    }
}
