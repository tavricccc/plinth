//! 外观设置页的主题卡片、强调色圆点与主题包按钮布局。

#[cfg(not(target_arch = "wasm32"))]
use plinth_i18n::t;
use plinth_render::Rect;

use super::SETTINGS_INSET;

const CARD_MIN_W: f32 = 80.0;
const CARD_GAP: f32 = 12.0;
/// 卡片上色块的高度。
pub(crate) const CARD_PAGE_H: f32 = 56.0;
const CARD_NAME_H: f32 = 24.0;
const CARDS_PAD: f32 = 14.0;
/// 一个强调色圆点占的最大宽度。
const DOT_CELL: f32 = 30.0;
/// 强调色圆点的个数：跟随主题与各色相。
const DOTS: usize = plinth_theme::Hue::ALL.len() + 1;

#[cfg(not(target_arch = "wasm32"))]
const BAR_H: f32 = 28.0;
#[cfg(not(target_arch = "wasm32"))]
const BAR_GAP: f32 = 8.0;
#[cfg(not(target_arch = "wasm32"))]
const BAR_TOP_GAP: f32 = 10.0;
#[cfg(not(target_arch = "wasm32"))]
const BAR_MIN_BTN_W: f32 = 52.0;
#[cfg(not(target_arch = "wasm32"))]
const BAR_BTN_PAD_X: f32 = 24.0;

/// 主题一组下方的两个按钮。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ThemeBarLayout {
    pub install: Rect,
    pub open_dir: Rect,
}

/// 把 `count` 张主题卡片从左到右、从上到下排在 `row` 中，并把 `row` 加高到放得下全部卡片。
pub(crate) fn cards(row: &mut Rect, count: usize) -> Vec<Rect> {
    let inner = (row.w - SETTINGS_INSET * 2.0).max(1.0);
    let columns = ((inner + CARD_GAP) / (CARD_MIN_W + CARD_GAP))
        .floor()
        .max(1.0);
    let w = (inner - CARD_GAP * (columns - 1.0)) / columns;
    let h = CARD_PAGE_H + CARD_NAME_H;
    let columns = columns as usize;
    let lines = count.div_ceil(columns).max(1) as f32;
    row.h = CARDS_PAD * 2.0 + lines * h + (lines - 1.0) * CARD_GAP;
    (0..count)
        .map(|i| {
            let (line, column) = ((i / columns) as f32, (i % columns) as f32);
            Rect::new(
                row.x + SETTINGS_INSET + column * (w + CARD_GAP),
                row.y + CARDS_PAD + line * (h + CARD_GAP),
                w,
                h,
            )
        })
        .collect()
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

/// 在 `(x, *y)` 下方排出主题包按钮，并将 `*y` 推进到按钮下缘。
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn bar(
    x: f32,
    y: &mut f32,
    group_w: f32,
    measure: &mut dyn FnMut(&str) -> f32,
) -> ThemeBarLayout {
    let top = *y + BAR_TOP_GAP;
    let mut left = x;
    let mut take = |label: &str| {
        let room = (x + group_w - left).max(0.0);
        let w = (measure(label) + BAR_BTN_PAD_X)
            .max(BAR_MIN_BTN_W)
            .min(room);
        let rect = Rect::new(left, top, w, BAR_H);
        left += w + BAR_GAP;
        rect
    };
    let install = take(t!("settings-install-theme"));
    let open_dir = take(t!("settings-themes-open"));
    *y = top + BAR_H;
    ThemeBarLayout { install, open_dir }
}
