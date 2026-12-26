//! 编辑区窗格的测试：拆分、点击换前台、拖动分隔线、关掉窗格时合并，以及随现场保存
//! 和恢复。

use super::*;
use crate::keymap::Action;
use dayleaf_editor::panes::PaneId;

#[test]
fn panes_take_focus_on_click_resize_and_close() {
    let dir = sample_folder("panes-split");
    let mut app = app_with(&dir.join("short.rs"), false);
    paint(&mut app);
    let whole = app.layout.editor;

    app.run_action(Action::SplitRight);
    paint(&mut app);
    let [left, right] = app.panes.rects[..] else {
        panic!("{:?}", app.panes.rects);
    };
    assert_eq!(app.editor.panes.focused, right.id);
    assert_eq!(app.layout.editor, right.editor);
    assert!(left.editor.right() < right.editor.x);
    assert_eq!(app.editor.documents.len(), 1);
    // 两个窗格的名称都在顶栏上，各占自己那一列。
    assert_eq!(left.head.y, right.head.y);
    assert!(left.head.right() <= right.head.x);

    // 点另一个窗格：它换到前台。
    click(&mut app, (left.editor.x + 120.0, left.editor.y + 60.0));
    assert_eq!(app.editor.panes.focused, left.id);
    assert_eq!(app.layout.editor, left.editor);

    // 拖动分隔线：左边变窄。
    let line = app.panes.dividers[0].line;
    let y = line.y + 80.0;
    app.on_mouse_move(line.x, y);
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_move(line.x - 120.0, y);
    app.on_mouse_up(MouseButton::Left);
    assert!(app.panes.rects[0].whole.w < whole.w / 2.0 - 100.0);

    // Ctrl+W 关掉右边的窗格，文件仍然开着。
    app.focus_pane(right.id);
    app.run_action(Action::CloseTab);
    assert!(!app.editor.panes.is_split());
    assert!(app.panes.rects.is_empty());
    assert_eq!(app.editor.documents.len(), 1);
    assert_eq!(app.layout.editor, whole);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn splits_are_saved_with_the_session_and_restored() {
    let dir = sample_folder("panes-session");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.open_path(&dir.join("src/main.rs"));
    app.run_action(Action::SplitDown);
    app.save_session();
    let root = app.editor.root().unwrap().to_path_buf();
    let session = app.state.session_for(&root).cloned().unwrap();
    let panes = session.panes.clone().unwrap();
    assert_eq!(panes.panes.len(), 2);
    assert_eq!(panes.focused, 1);
    assert_eq!(panes.panes[1].tabs.len(), 1);

    let mut editor = dayleaf_editor::Editor::default();
    editor.open_folder(&root).unwrap();
    crate::app::lifecycle::backup::restore_tabs(&mut editor, Some(&session), None);
    assert!(editor.panes.is_split());
    assert_eq!(editor.panes.focused, PaneId(1));
    // 两个窗格显示同一份；之前看过的那一份留在后台。
    assert_eq!(editor.documents.len(), 2);
    assert!(
        editor
            .active()
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .ends_with("src/main.rs")
    );
    editor.focus_pane(PaneId(0));
    assert!(editor.active().is_some());
    assert_eq!(editor.documents.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_a_split_pane_keeps_its_unsaved_note() {
    let dir = sample_folder("panes-close");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.config.auto_save = Some(dayleaf_config::AutoSave::Off);
    let short = app.editor.active().unwrap().id;
    app.run_action(Action::SplitRight);
    app.open_path(&dir.join("src/main.rs"));
    let main = app.editor.active().unwrap().id;
    app.run(Command::Insert("// 没存\n".into()));

    // 关掉的是窗格：不询问，另一个窗格占满，有修改的笔记留在后台。
    app.run_action(Action::CloseTab);
    assert!(app.closing.prompt.is_none());
    assert!(!app.editor.panes.is_split());
    assert_eq!(app.editor.active().unwrap().id, short);
    assert!(app.editor.document(main).unwrap().is_dirty());

    // 文件删掉后，两边都显示着的笔记从两个窗格里消失。
    app.run_action(Action::SplitRight);
    app.close_documents(&[short]);
    assert!(app.editor.document(short).is_none());
    assert!((app.editor.panes.tree.panes().iter()).all(|&p| app.editor.pane_doc(p) != Some(short)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reopening_a_closed_note_restores_drafts_and_the_caret() {
    let dir = sample_folder("reopen-closed");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.new_file();
    app.run(Command::Insert("draft text".into()));
    app.editor.active_mut().unwrap().selection = dayleaf_core::Selection::point(5);
    app.close_document(app.editor.active.unwrap());
    app.answer_save_prompt(crate::app::SaveChoice::Discard);

    // 空白的草稿不计入关闭历史。
    app.new_file();
    app.close_document(app.editor.active.unwrap());

    app.reopen_closed();
    let reopened = app.editor.active().unwrap();
    assert!(reopened.path.is_none());
    assert_eq!(reopened.text().rope().unwrap().to_string(), "draft text");
    assert_eq!(reopened.selection.head, 5);

    let path = dayleaf_editor::canonical_path(&dir.join("a.txt"));
    app.open_path(&path);
    app.close_document(app.editor.active.unwrap());
    app.reopen_closed();
    assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&path));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn splitting_keeps_the_sheet_and_opens_the_outline_in_the_front_pane_only() {
    let (mut app, root) = note_app("panes-sheet");
    app.open_path(&root.join("薄荷.md"));
    app.panels.outline.open = false;
    app.relayout();
    let (sheet, head) = (app.layout.card, app.layout.head);
    assert!(sheet.w > 0.0);

    app.run_action(Action::SplitRight);
    assert_eq!(app.layout.card, sheet);
    let panes = app.panes.rects.clone();
    assert_eq!((panes[0].head.x, panes[0].head.y), (head.x, head.y));
    for pane in &panes {
        assert!(pane.whole.y >= sheet.y && pane.whole.bottom() <= sheet.bottom());
        assert!(pane.whole.x >= sheet.x && pane.whole.right() <= sheet.right());
    }

    // The outline opens on the side of its button, over or beside the front pane.
    app.panels.outline.open = true;
    app.relayout();
    let front = app.editor.panes.focused;
    let front = *panes.iter().find(|p| p.id == front).unwrap();
    assert_eq!(app.layout.outline.right(), front.editor.right());
    let back = panes.iter().find(|p| p.id != front.id).unwrap();
    app.with_pane(back.id, |app| {
        assert_eq!(app.layout.outline.w, 0.0);
        assert_eq!(app.layout.editor.w, back.editor.w);
        assert!(app.layout.doc_outline_toggle.w > 0.0);
    });
    assert!(app.layout.outline.w > 0.0);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
