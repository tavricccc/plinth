//! 外观设置页的深浅卡片与强调色圆点布局。

use dayleaf_render::Rect;

use super::SETTINGS_INSET;

/// 卡片的个数。
const CARDS: usize = dayleaf_config::ThemeChoice::ALL.len();
const CARD_GAP: f32 = 12.0;
/// 卡片上色块的高度。
pub(crate) const CARD_PAGE_H: f32 = 56.0;
const CARD_NAME_H: f32 = 24.0;
const CARDS_PAD: f32 = 14.0;
/// 一个强调色圆点占的最大宽度。
const DOT_CELL: f32 = 30.0;
/// 强调色圆点的个数。
const DOTS: usize = dayleaf_theme::Hue::ALL.len();

/// 把深浅卡片等宽排在 `row` 中，并把 `row` 加高到放得下。
pub(crate) fn cards(row: &mut Rect) -> [Rect; CARDS] {
    let inner = row.w - SETTINGS_INSET * 2.0;
    let w = ((inner - CARD_GAP * (CARDS - 1) as f32) / CARDS as f32).max(0.0);
    let h = CARD_PAGE_H + CARD_NAME_H;
    row.h = CARDS_PAD * 2.0 + h;
    let (x, y) = (row.x + SETTINGS_INSET, row.y + CARDS_PAD);
    std::array::from_fn(|i| Rect::new(x + i as f32 * (w + CARD_GAP), y, w, h))
}

/// 强调色圆点靠右排在 `row` 中，窗口窄时收紧间距，不压到宽 `label_w` 的名称。
pub(crate) fn accent_dots(row: Rect, label_w: f32) -> Vec<Rect> {
    let room = (row.w - SETTINGS_INSET * 2.0 - label_w - 16.0).max(0.0);
    let cell = (room / DOTS as f32).min(DOT_CELL);
    let left = row.right() - SETTINGS_INSET - cell * DOTS as f32;
    (0..DOTS)
        .map(|i| {
            Rect::new(
                left + i as f32 * cell,
                row.y + (row.h - DOT_CELL) / 2.0,
                cell,
                DOT_CELL,
            )
        })
        .collect()
}
