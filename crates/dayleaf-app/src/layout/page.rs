//! Measures the four pages share.

use dayleaf_render::Rect;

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
