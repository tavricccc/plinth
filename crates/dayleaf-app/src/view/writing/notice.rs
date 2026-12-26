//! Bottom undo toast pill (`Notice`) for writing actions.

use std::time::{Duration, Instant};

use dayleaf_render::{Color, FontKind, Frame, Rect};

use crate::theme::Palette;

/// Auto-dismiss timeout when the pointer is not hovering over the toast.
pub(crate) const NOTICE_DURATION: Duration = Duration::from_secs(5);

/// How long the toast stays after the pointer has left it.
const NOTICE_LINGER: Duration = Duration::from_millis(1500);

/// Active undo toast pill displayed at the bottom center of the content area.
#[derive(Debug, Clone)]
pub(crate) struct WritingNotice {
    pub text: String,
    pub undo_label: Option<String>,
    shown_at: Instant,
    until: Instant,
    /// Dismissed, only fading out.
    leaving: bool,
}

impl WritingNotice {
    pub(crate) fn new(text: impl Into<String>, with_undo: bool) -> Self {
        let now = Instant::now();
        Self {
            text: text.into(),
            undo_label: with_undo.then(|| "復原".to_owned()),
            shown_at: now,
            until: now + NOTICE_DURATION,
            leaving: false,
        }
    }

    pub(crate) fn until(&self) -> Instant {
        self.until
    }

    pub(crate) fn is_leaving(&self) -> bool {
        self.leaving
    }

    /// Keep the toast while the pointer is on it.
    pub(crate) fn hold(&mut self, now: Instant) {
        if !self.leaving {
            self.until = self.until.max(now + NOTICE_LINGER);
        }
    }

    /// Fade out from now on.
    pub(crate) fn leave(&mut self) {
        self.leaving = true;
        self.until = self
            .until
            .min(Instant::now() + crate::app::animation::POPUP_OUT);
    }

    /// Opacity at `now`: in over [`crate::app::animation::POPUP_IN`], out over [`crate::app::POPUP_OUT`].
    pub(crate) fn opacity(&self, now: Instant) -> f32 {
        let share =
            |span: Duration, of: Duration| (span.as_secs_f32() / of.as_secs_f32()).clamp(0.0, 1.0);
        let shown = share(
            now.saturating_duration_since(self.shown_at),
            crate::app::animation::POPUP_IN,
        );
        let left = share(
            self.until.saturating_duration_since(now),
            crate::app::animation::POPUP_OUT,
        );
        shown.min(left)
    }
}

/// Hit targets produced by drawing a [`WritingNotice`].
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct NoticeHit {
    pub pill: Rect,
    pub undo: Option<Rect>,
}

/// Draw the monochrome ink bottom toast pill (height 40, horizontal padding 20, 12px text,
/// `notice` shadow) and return its hit rectangles.
pub(crate) fn draw_notice(
    frame: &mut Frame<'_>,
    p: &Palette,
    content_area: Rect,
    bottom_clearance: f32,
    notice: &WritingNotice,
    mouse: (f32, f32),
) -> NoticeHit {
    let text_w = frame.measure(FontKind::Ui, 12.0, &notice.text);
    let undo_w = notice
        .undo_label
        .as_deref()
        .map(|u| 16.0 + frame.measure(FontKind::Ui, 12.0, u))
        .unwrap_or(0.0);
    let h = 40.0;
    let w = (40.0 + text_w + undo_w).min((content_area.w - 32.0).max(120.0));
    let x = content_area.x + (content_area.w - w) * 0.5;
    let y = content_area.bottom() - bottom_clearance - h - 16.0;
    let pill = Rect::new(x, y, w, h);
    let radius = h * 0.5;

    let covered = Some(frame.covered(pill, radius));
    frame.shadow(
        pill,
        radius,
        18.0,
        8.0,
        Color::hex(0x000000).alpha(0.20),
        covered,
    );
    frame.rect_clipped(pill, p.text, radius, content_area);

    let baseline = y + h * 0.5 + 4.0;
    // What happened is quieter than what can be done about it.
    let said = if notice.undo_label.is_some() {
        p.on_ink().alpha(0.72)
    } else {
        p.on_ink()
    };
    frame.text(
        FontKind::Ui,
        12.0,
        x + 20.0,
        baseline,
        &notice.text,
        said,
        pill,
    );

    let undo = notice.undo_label.as_deref().map(|label| {
        let uw = frame.measure(FontKind::Ui, 12.0, label);
        let ux = x + w - 20.0 - uw;
        let hit = Rect::new(ux - 10.0, y, uw + 20.0, h);
        if hit.contains(mouse.0, mouse.1) {
            let wash = Rect::new(hit.x, y + 7.0, hit.w, h - 14.0);
            frame.rect_clipped(wash, p.on_ink().alpha(0.14), wash.h * 0.5, pill);
        }
        frame.text(FontKind::Ui, 12.0, ux, baseline, label, p.on_ink(), pill);
        hit
    });

    NoticeHit { pill, undo }
}
