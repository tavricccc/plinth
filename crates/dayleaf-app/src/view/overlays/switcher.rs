//! 最近笔记的切换列表（`Ctrl+Tab`）的绘制。

use super::*;
use crate::app::PICKER_PAD;

const PAD: f32 = 16.0;
/// 右端标出未保存修改的圆点所占的宽度。
const DOT_ROOM: f32 = 14.0;

pub(in crate::view) fn draw_switcher(app: &App, frame: &mut Frame<'_>) {
    let (Some(card), Some(switcher)) = (app.switcher_card(), app.overlays.switcher.as_ref()) else {
        return;
    };
    let p = &app.palette;
    draw_card(frame, p, card, RADIUS_BAR, p.popup_bg);
    for i in switcher.visible() {
        let id = switcher.notes[i];
        let (Some(index), Some(doc)) = (app.editor.index_of(id), app.editor.document(id)) else {
            continue;
        };
        let row = app.switcher_row(card, i - switcher.first);
        if i == switcher.selected {
            let pill = row.inset(PICKER_PAD, 1.0);
            frame.rect_clipped(pill, p.selected_inactive, RADIUS_ROW, card);
        }
        let mut right = row.right() - PAD;
        if doc.is_dirty() && app.effective_auto_save() == dayleaf_config::AutoSave::Off {
            let y = row.y + row.h * 0.5 - 3.0;
            frame.rect_clipped(
                Rect::new(right - 6.0, y, 6.0, 6.0),
                p.modified_dot,
                3.0,
                card,
            );
            right -= DOT_ROOM;
        }
        let room = (right - row.x - PAD).max(0.0);
        let folder = app.note_folder(id, &switcher.notes);
        let share = if folder.is_some() { 0.6 } else { 1.0 };
        let title = app.note_title(index);
        let title = ellipsize(frame, &title, app.fonts.ui, room * share);
        let end = ui_text(frame, app, row.x + PAD, row, &title, p.text, card);
        if let Some(folder) = folder {
            let folder = ellipsize(frame, &folder, app.fonts.ui_small, right - end - 8.0);
            ui_text_small(frame, app, end + 8.0, row, &folder, p.text_dim, card);
        }
    }
}
