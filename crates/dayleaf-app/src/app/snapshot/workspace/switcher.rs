//! 一个窗格只显示一篇笔记，其余留在后台：未保存的内容、位置和撤销记录，`Ctrl+Tab` 切换，
//! `Ctrl+W` 关闭，以及读入有多个标签的旧现场。

use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::*;
use crate::keymap::{Action, KeyCode};

/// 打开着 `names` 这几篇笔记（最后一篇显示着）的笔记库。
fn notes(name: &str, names: &[&str]) -> (App, PathBuf) {
    let (mut app, root) = note_app(name);
    app.config.auto_save = Some(dayleaf_config::AutoSave::Off);
    for name in names {
        let path = root.join(format!("{name}.md"));
        std::fs::write(&path, format!("# {name}\n\n{}", "内容。\n\n".repeat(80))).unwrap();
        app.open_path(&path);
        app.editor.load_active();
        app.poll_loads();
        paint(&mut app);
    }
    (app, root)
}

fn shown(app: &App) -> String {
    (app.editor.active).map_or(String::new(), |i| app.note_title(i).into_owned())
}

fn hold_ctrl(app: &mut App) {
    app.pointer.modifiers = ModifiersState::CONTROL;
}

fn release_ctrl(app: &mut App) {
    app.pointer.modifiers = ModifiersState::empty();
    app.switcher_modifiers();
    paint(app);
}

fn ctrl_tab(app: &mut App) {
    hold_ctrl(app);
    if !app.switcher_key(&Key::Named(NamedKey::Tab)) {
        assert!(super::super::editor::navigation::press(
            app,
            &["ctrl"],
            KeyCode::Tab
        ));
    }
}

#[test]
fn switching_keeps_unsaved_text_place_and_undo() {
    let (mut app, root) = notes("switch-keeps", &["甲", "乙"]);
    let first = app.editor.recent()[1];
    app.show_document(app.editor.index_of(first).unwrap());
    app.editor.active_mut().unwrap().selection = dayleaf_core::Selection::point(3);
    app.run(Command::Insert("未保存".into()));
    app.preview.markdown.set_scroll(240.0);
    let scroll = app.preview.markdown.scroll();
    let before = app.editor.active().unwrap().selection;

    app.open_path(&root.join("乙.md"));
    paint(&mut app);
    app.new_file();
    let disk = std::fs::read_to_string(root.join("甲.md")).unwrap();
    assert!(!disk.contains("未保存"), "关了自动保存时不写磁盘");

    app.open_path(&root.join("甲.md"));
    paint(&mut app);
    let doc = app.editor.active().unwrap();
    assert_eq!((doc.id, doc.is_dirty()), (first, true));
    assert_eq!(doc.selection, before);
    assert_eq!(app.preview.markdown.scroll(), scroll);
    app.run_action(Action::Undo);
    let text = app
        .editor
        .active()
        .unwrap()
        .text()
        .rope()
        .unwrap()
        .to_string();
    assert!(!text.contains("未保存"));
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn leaving_a_note_saves_it_with_auto_save_on() {
    let (mut app, root) = notes("switch-autosave", &["甲", "乙"]);
    app.config.auto_save = Some(dayleaf_config::AutoSave::AfterDelay);
    app.run(Command::Insert("自动保存".into()));
    app.open_path(&root.join("甲.md"));
    app.wait_for_saves();
    let disk = std::fs::read_to_string(root.join("乙.md")).unwrap();
    assert!(disk.contains("自动保存"));
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn ctrl_tab_walks_recent_notes_and_opens_on_release() {
    let (mut app, root) = notes("switch-order", &["甲", "乙", "丙"]);

    // 按一下：回到上一篇；再按一下又回来。
    ctrl_tab(&mut app);
    assert_eq!(shown(&app), "丙", "松开之前不切换");
    release_ctrl(&mut app);
    assert_eq!(shown(&app), "乙");
    ctrl_tab(&mut app);
    release_ctrl(&mut app);
    assert_eq!(shown(&app), "丙");

    // 按住时继续按 Tab 往下走，方向键往回走。
    ctrl_tab(&mut app);
    ctrl_tab(&mut app);
    release_ctrl(&mut app);
    assert_eq!(shown(&app), "甲");
    ctrl_tab(&mut app);
    ctrl_tab(&mut app);
    app.switcher_key(&Key::Named(NamedKey::ArrowUp));
    release_ctrl(&mut app);
    assert_eq!(shown(&app), "丙");

    // Esc 取消；之后松开 Ctrl 也不切换。
    ctrl_tab(&mut app);
    app.switcher_key(&Key::Named(NamedKey::Escape));
    release_ctrl(&mut app);
    assert_eq!(shown(&app), "丙");

    // 磁盘上已删除、没有修改的笔记不列出；有修改的仍然列出。
    app.show_document(app.editor.index_of(app.editor.recent()[1]).unwrap());
    app.run(Command::Insert("还没存".into()));
    app.open_path(&root.join("丙.md"));
    std::fs::remove_file(root.join("甲.md")).unwrap();
    std::fs::remove_file(root.join("乙.md")).unwrap();
    ctrl_tab(&mut app);
    assert_eq!(app.overlays.switcher.as_ref().unwrap().notes.len(), 2);
    release_ctrl(&mut app);
    assert!(app.editor.active().unwrap().is_dirty());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn ctrl_tab_to_a_note_in_the_other_pane_goes_to_that_pane() {
    let (mut app, root) = notes("switch-pane", &["甲", "乙"]);
    let left = app.editor.panes.focused;
    app.run_action(Action::SplitRight);
    app.open_path(&root.join("甲.md"));
    let right = app.editor.panes.focused;
    assert_ne!(left, right);
    ctrl_tab(&mut app);
    release_ctrl(&mut app);
    assert_eq!(app.editor.panes.focused, left);
    assert_eq!(shown(&app), "乙");
    assert!(app.editor.panes.is_split());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn ctrl_w_goes_home_and_never_closes_the_window_over_open_notes() {
    let (mut app, root) = notes("close-home", &["甲", "乙"]);
    app.run_action(Action::CloseTab);
    paint(&mut app);
    assert!(app.library_shown());
    assert_eq!(app.editor.documents.len(), 1);

    // 主页上再按：后台还有笔记，什么也不做；Ctrl+Tab 从主页回到最近的一篇。
    app.run_action(Action::CloseTab);
    assert!(app.library_shown() && !app.window.closed && app.closing.prompt.is_none());
    ctrl_tab(&mut app);
    release_ctrl(&mut app);
    assert_eq!(shown(&app), "甲");

    // 有未保存修改时先询问，取消则留在原处。
    app.run(Command::Insert("x".into()));
    app.run_action(Action::CloseTab);
    assert!(app.closing.prompt.is_some());
    app.answer_save_prompt(SaveChoice::Cancel);
    assert_eq!(shown(&app), "甲");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn old_notes_are_released_but_unsaved_ones_stay() {
    let (mut app, root) = notes("release-old", &["甲"]);
    app.run(Command::Insert("没存".into()));
    let unsaved = app.editor.active().unwrap().id;
    app.new_file_from_template("草稿");
    let draft = app.editor.active().unwrap().id;
    for i in 0..45 {
        let path = root.join(format!("n{i}.md"));
        std::fs::write(&path, "正文\n").unwrap();
        app.open_path(&path);
    }
    // 显示着的一篇、后台没有修改的三十篇，加上有修改的两篇。
    assert_eq!(app.editor.documents.len(), 33);
    assert!(app.editor.document(unsaved).unwrap().is_dirty());
    assert!(app.editor.document(draft).unwrap().is_dirty());
    // 退出时仍然会问到后台的这两篇。
    app.request_close(crate::app::CloseRequest::Quit);
    assert_eq!(app.closing.prompt.as_ref().unwrap().dirty.len(), 2);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn a_session_with_many_tabs_opens_the_shown_note_of_each_pane() {
    let (mut app, root) = notes("old-session", &["甲", "乙", "丙", "丁"]);
    app.run_action(Action::SplitRight);
    app.save_session();
    let mut session = app.state.session_for(&root).cloned().unwrap();
    // 旧版每个窗格记着好几个标签，各有一个是当前标签。
    let at = |name: &str| {
        let path = root.join(format!("{name}.md"));
        (session.tabs.iter())
            .position(|tab| matches!(tab, dayleaf_config::Tab::File(p) if *p == path))
            .unwrap()
    };
    let (a, b, c, d) = (at("甲"), at("乙"), at("丙"), at("丁"));
    session.active = Some(c);
    let panes = session.panes.as_mut().unwrap();
    panes.panes[0].tabs = vec![a, b];
    panes.panes[0].active = Some(b);
    panes.panes[1].tabs = vec![c, d];
    panes.panes[1].active = Some(c);
    panes.focused = 1;

    let mut editor = dayleaf_editor::Editor::default();
    editor.open_folder(&root).unwrap();
    crate::app::lifecycle::backup::restore_tabs(&mut editor, Some(&session), None);
    let name = |id| editor.document(id).unwrap().name().into_owned();
    assert_eq!(editor.documents.len(), 4);
    let shown: Vec<_> = (editor.panes.tree.panes().iter())
        .map(|&pane| name(editor.pane_doc(pane).unwrap()))
        .collect();
    assert_eq!(shown, ["乙.md", "丙.md"]);
    assert_eq!(name(editor.recent()[0]), "丙.md");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
