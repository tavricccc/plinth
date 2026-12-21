//! Bottom undo toast pill (`Notice`) for writing actions (`docs/windows-redesign-plan.md` §4.4.5).

use std::time::{Duration, Instant};

use plinth_render::{Color, FontKind, Frame, Rect};

use crate::theme::Palette;

/// Auto-dismiss timeout when the pointer is not hovering over the toast.
pub(crate) const NOTICE_DURATION: Duration = Duration::from_secs(5);

/// Active undo toast pill displayed at the bottom center of the content area.
#[derive(Debug, Clone)]
pub(crate) struct WritingNotice {
    pub text: String,
    pub undo_label: Option<String>,
    pub shown_at: Instant,
    pub hovered: bool,
}

impl WritingNotice {
    pub(crate) fn new(text: impl Into<String>, with_undo: bool) -> Self {
        Self {
            text: text.into(),
            undo_label: with_undo.then(|| "復原".to_owned()),
            shown_at: Instant::now(),
            hovered: false,
        }
    }

    pub(crate) fn is_expired(&self, now: Instant) -> bool {
        !self.hovered && now.saturating_duration_since(self.shown_at) >= NOTICE_DURATION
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
    frame.text(
        FontKind::Ui,
        12.0,
        x + 20.0,
        baseline,
        &notice.text,
        p.on_ink(),
        pill,
    );

    let undo = notice.undo_label.as_deref().map(|label| {
        let uw = frame.measure(FontKind::Ui, 12.0, label);
        let ux = x + w - 20.0 - uw;
        frame.text(FontKind::Ui, 12.0, ux, baseline, label, p.on_ink(), pill);
        Rect::new(ux - 8.0, y, uw + 16.0, h)
    });

    NoticeHit { pill, undo }
}
