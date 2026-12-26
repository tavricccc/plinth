//! Reusable graphical month date-picker popover (`DayPicker`, 320px wide).

use dayleaf_render::{FontKind, Frame, Rect};
use dayleaf_theme::Accent;

use super::paper::draw_floating;
use crate::icons::{self, Direction};
use crate::theme::{Palette, R_FLOATING};

/// Calendar date `(year, month 1..=12, day 1..=31)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct SimpleDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl SimpleDate {
    pub(crate) const fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    /// Number of days in `(year, month)`.
    pub(crate) const fn days_in_month(year: i32, month: u32) -> u32 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                    29
                } else {
                    28
                }
            }
            _ => 30,
        }
    }

    /// Day of week for `self` where `0 = Sunday .. 6 = Saturday` (Sakamoto's algorithm).
    pub(crate) const fn weekday_sun0(self) -> u32 {
        const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let y = if self.month < 3 {
            self.year - 1
        } else {
            self.year
        };
        let d = (y + y / 4 - y / 100 + y / 400 + T[(self.month - 1) as usize] + self.day as i32)
            .rem_euclid(7);
        d as u32
    }

    pub(crate) const fn prev_month(self) -> (i32, u32) {
        if self.month <= 1 {
            (self.year - 1, 12)
        } else {
            (self.year, self.month - 1)
        }
    }

    pub(crate) const fn next_month(self) -> (i32, u32) {
        if self.month >= 12 {
            (self.year + 1, 1)
        } else {
            (self.year, self.month + 1)
        }
    }
}

/// Interactive hit regions of a rendered `DayPicker` popover.
#[derive(Debug, Clone, Default)]
pub(crate) struct DayPickerHits {
    pub bounds: Rect,
    pub prev_month: Rect,
    pub next_month: Rect,
    pub days: Vec<(Rect, SimpleDate)>,
}

impl DayPickerHits {
    pub(crate) fn buttons(&self) -> impl Iterator<Item = Rect> {
        let days = self.days.iter().map(|(rect, _)| *rect);
        [self.prev_month, self.next_month].into_iter().chain(days)
    }
}

const WIDTH: f32 = 320.0;
const PAD: f32 = 12.0;
const HEADER_H: f32 = 32.0;
const WEEK_H: f32 = 24.0;
const CELL: f32 = (WIDTH - PAD * 2.0) / 7.0;

/// Empty cells before the first of the month, and rows needed for all its days.
fn month_grid((year, month): (i32, u32)) -> (usize, usize) {
    let lead = SimpleDate::new(year, month, 1).weekday_sun0() as usize;
    let days = SimpleDate::days_in_month(year, month) as usize;
    (lead, (lead + days).div_ceil(7))
}

/// The place of a picker that starts at `x`: below `anchor`, or above it when there is no room, and
/// always inside `within`.
pub(crate) fn day_picker_bounds(x: f32, anchor: Rect, within: Rect, showing: (i32, u32)) -> Rect {
    const GAP: f32 = 8.0;
    const MARGIN: f32 = 12.0;
    let h = PAD + HEADER_H + WEEK_H + month_grid(showing).1 as f32 * CELL + PAD;
    let lowest = within.bottom() - MARGIN - h;
    let below = anchor.bottom() + GAP;
    let above = anchor.y - GAP - h;
    let y = if below <= lowest || above < within.y + MARGIN {
        below.min(lowest)
    } else {
        above
    };
    Rect::new(
        x.min(within.right() - MARGIN - WIDTH)
            .max(within.x + MARGIN),
        y.max(within.y + MARGIN),
        WIDTH,
        h,
    )
}

const WEEKDAYS_ZH: [&str; 7] = ["日", "一", "二", "三", "四", "五", "六"];

/// Draw a graphical month popover in `bounds` (see [`day_picker_bounds`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_day_picker(
    frame: &mut Frame<'_>,
    p: &Palette,
    accent: Accent,
    bounds: Rect,
    showing: (i32, u32),
    today: SimpleDate,
    selected: Option<SimpleDate>,
    hovered: Option<(f32, f32)>,
) -> DayPickerHits {
    let (pad, cell) = (PAD, CELL);
    let (lead, _) = month_grid(showing);
    let total_days = SimpleDate::days_in_month(showing.0, showing.1) as usize;

    draw_floating(frame, p, bounds, R_FLOATING);

    let title = format!("{}年{}月", showing.0, showing.1);
    frame.text(
        FontKind::Ui,
        14.0,
        bounds.x + pad + 4.0,
        bounds.y + pad + 20.0,
        &title,
        p.text,
        bounds,
    );

    let btn_y = bounds.y + pad + 2.0;
    let next_month = Rect::new(bounds.right() - pad - 28.0, btn_y, 28.0, 28.0);
    let prev_month = Rect::new(next_month.x - 32.0, btn_y, 28.0, 28.0);
    for (rect, dir) in [
        (prev_month, Direction::Left),
        (next_month, Direction::Right),
    ] {
        let is_hover = hovered.is_some_and(|(hx, hy)| rect.contains(hx, hy));
        if is_hover {
            frame.rect_clipped(rect, p.ink_wash(), crate::theme::RADIUS_SMALL, bounds);
        }
        icons::chevron(
            frame,
            (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5),
            8.0,
            dir,
            p.text_muted,
            bounds,
        );
    }

    let week_y = bounds.y + pad + HEADER_H;
    for (i, label) in WEEKDAYS_ZH.iter().enumerate() {
        let cx = bounds.x + pad + (i as f32 + 0.5) * cell;
        let tw = frame.measure(FontKind::Ui, 11.0, label);
        frame.text(
            FontKind::Ui,
            11.0,
            cx - tw * 0.5,
            week_y + 15.0,
            label,
            p.text_muted,
            bounds,
        );
    }

    let grid_y = week_y + WEEK_H;
    let mut days = Vec::with_capacity(total_days);
    for d in 1..=total_days {
        let slot = lead + (d - 1);
        let col = slot % 7;
        let row = slot / 7;
        let cell_rect = Rect::new(
            bounds.x + pad + col as f32 * cell,
            grid_y + row as f32 * cell,
            cell,
            cell,
        );
        let date = SimpleDate::new(showing.0, showing.1, d as u32);
        let is_selected = selected == Some(date);
        let is_today = date == today;
        let is_hover = hovered.is_some_and(|(hx, hy)| cell_rect.contains(hx, hy));

        let circle = cell_rect.inset(4.0, 4.0);
        if is_selected {
            frame.rect_clipped(circle, accent.fill, circle.w * 0.5, bounds);
        } else if is_hover {
            frame.rect_clipped(circle, p.ink_wash(), circle.w * 0.5, bounds);
        }

        let fg = if is_selected {
            accent.on_fill
        } else if is_today {
            accent.text
        } else {
            p.text
        };
        let label = d.to_string();
        let tw = frame.measure(FontKind::Ui, 13.0, &label);
        let cx = cell_rect.x + cell_rect.w * 0.5;
        let cy = cell_rect.y + cell_rect.h * 0.5;
        frame.text(
            FontKind::Ui,
            13.0,
            cx - tw * 0.5,
            cy + 4.5,
            &label,
            fg,
            bounds,
        );
        days.push((cell_rect, date));
    }

    DayPickerHits {
        bounds,
        prev_month,
        next_month,
        days,
    }
}
