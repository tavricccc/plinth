//! 独立文档窗口适配与笔记置顶测试。

use crate::app::input::context_menu::MenuCommand;
use crate::keymap::Action;
use crate::layout::SidebarView;
use crate::plinth::Request;

use super::*;

fn center(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

#[test]
fn double_clicking_file_requests_standalone_window_with_minimal_chrome() {
    let dir = plinth_config::files::canonicalize(sample_folder("doc-chrome-standalone")).unwrap();
    let first = dir.join("first.md");
    let second = dir.join("second.md");
    std::fs::write(&first, "# First\n").unwrap();
    std::fs::write(&second, "# Second\n").unwrap();

    let mut plinth = crate::Plinth::new(None, None);
    let key = plinth.add_detached(blank_app(false));
    {
        let app = plinth.app(key);
        app.panels.sidebar.legacy_chrome = false;
        app.panels.sidebar.file_mode = crate::app::workspace::SidebarFileMode::Tree;
        app.open_path(&dir);
        app.open_path(&first);
        app.show_files();
        paint(app);
    }

    // 侧栏文件树中双击 `second.md` 发出 `Request::OpenStandaloneFile`。
    let app = plinth.app(key);
    let ws = app.editor.workspace.as_ref().unwrap();
    let row = ws
        .rows()
        .iter()
        .position(|e| e.path == second)
        .expect("second.md row");
    let (rx, ry) = (
        app.layout.tree.x + 60.0,
        app.tree_row_top(row) + TREE_ROW / 2.0,
    );
    app.pointer.last_click = None;
    for _ in 0..2 {
        app.on_mouse_move(rx, ry);
        app.on_mouse_down(MouseButton::Left);
        app.on_mouse_up(MouseButton::Left);
    }
    let (requests, _) = plinth.settle_for_test();
    assert_eq!(requests, [Request::OpenStandaloneFile(second.clone())]);

    // 验证独立文档窗口（`window.standalone_doc = true`）默认保持纯净：隐藏侧栏、标签栏与状态栏，
    // 但常驻保留左上角大纲切换图标与右上角 `⋮`。
    let mut solo = blank_app(false);
    solo.panels.sidebar.legacy_chrome = false;
    solo.init_standalone_doc();
    solo.config.status_bar = Some(true);
    solo.open_path(&second);
    solo.relayout();
    paint(&mut solo);

    assert!(!solo.sidebar_open());
    assert!(solo.sidebar_button_shown());
    assert!(solo.layout.sidebar_button.w > 0.0);
    assert!(!solo.status_bar_shown());
    assert_eq!(solo.layout.sidebar.right(), 0.0);
    assert!(solo.hits.tabs.is_empty());
    assert_eq!(solo.tabs.new_tab, Rect::default());
    assert!(solo.layout.doc_actions.w > 0.0);

    // 点击常驻大纲图标可在独立窗口中展开纯大纲侧栏，同时隐藏工作区目录切换。
    let outline_btn = center(solo.layout.sidebar_button);
    click(&mut solo, outline_btn);
    paint(&mut solo);
    assert!(solo.sidebar_open());
    assert!(solo.sidebar_button_shown());
    assert_eq!(solo.panels.sidebar.view, SidebarView::Outline);
    assert!(solo.layout.outline.h > 100.0);
    assert!(solo.outline_list().h > 100.0);
    assert_eq!(solo.panels.outline.items.len(), 1);
    assert_eq!(solo.hits.outline.len(), 1);

    // 再次点击常驻大纲图标收起大纲侧栏，图标仍保持可见。
    let outline_btn = center(solo.layout.sidebar_button);
    click(&mut solo, outline_btn);
    paint(&mut solo);
    assert!(!solo.sidebar_open());
    assert!(solo.sidebar_button_shown());

    // `ToggleStatusBar` 在独立窗口内独立生效，不改写全局 `config.status_bar`。
    let saved_global_status = solo.config.status_bar;
    assert!(solo.run_action(Action::ToggleStatusBar));
    paint(&mut solo);
    assert!(solo.status_bar_shown());
    assert_eq!(solo.config.status_bar, saved_global_status);
    assert!(!solo.hits.status_capsules.is_empty());
    assert!(!solo.hits.status.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn note_pinning_floats_in_tree_and_flat_list_relocates_prunes_and_persists_locally() {
    let dir = sample_folder("doc-chrome-note-pin");
    std::fs::write(dir.join("alpha.md"), "# alpha\n").unwrap();
    std::fs::write(dir.join("zeta.md"), "# zeta\n").unwrap();
    let dir = plinth_config::files::canonicalize(&dir).unwrap();
    let alpha = dir.join("alpha.md");
    let zeta = dir.join("zeta.md");

    let mut app = blank_app(false);
    app.panels.sidebar.legacy_chrome = false;
    app.open_path(&dir);
    paint(&mut app);

    // Pin `zeta.md` via context menu command; it floats above `alpha.md` in tree & flat list.
    app.run_tree_command(MenuCommand::TreePinNote(true), Some(zeta.clone()));
    paint(&mut app);
    let tree_names: Vec<&str> = app
        .editor
        .workspace
        .as_ref()
        .unwrap()
        .rows()
        .iter()
        .filter(|e| e.kind == plinth_editor::EntryKind::File)
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(tree_names[0], "zeta.md");
    assert!(
        tree_names
            .iter()
            .position(|&n| n == "alpha.md")
            .is_some_and(|i| i > 0)
    );
    assert!(
        app.tree_menu_entries(Some(zeta.as_path()))
            .iter()
            .any(|entry| matches!(
                entry,
                crate::app::input::context_menu::MenuEntry::Item(
                    MenuCommand::TreePinNote(false),
                    true
                )
            ))
    );

    app.sync_flat_notes();
    assert_eq!(app.panels.sidebar.flat_notes.items[0].stem, "zeta");
    assert!(app.panels.sidebar.flat_notes.items[0].pinned);

    // Pinned path lives in local state.json Session, never in `.plinth/`.
    let session = app.state.session_for(&dir).unwrap();
    assert_eq!(session.pinned_notes, vec![zeta.clone()]);
    assert!(!dir.join(".plinth").exists());

    // Renaming updates pinned note path in workspace and session state.
    let renamed = dir.join("beta.md");
    std::fs::rename(&zeta, &renamed).unwrap();
    app.paths_moved(&zeta, &renamed);
    app.editor.workspace.as_mut().unwrap().refresh();
    app.sync_flat_notes();
    assert_eq!(app.panels.sidebar.flat_notes.items[0].stem, "beta");
    assert!(app.panels.sidebar.flat_notes.items[0].pinned);
    assert_eq!(
        app.state.session_for(&dir).unwrap().pinned_notes,
        vec![renamed.clone()]
    );

    // Reopening folder restores pinned notes from state.json.
    app.close_folder();
    app.open_path(&dir);
    assert!(app.is_note_pinned(&renamed));

    // Unpinning returns note to alphabetical order.
    app.run_tree_command(MenuCommand::TreePinNote(false), Some(alpha.clone()));
    assert!(app.is_note_pinned(&renamed));
    app.run_tree_command(MenuCommand::TreePinNote(false), Some(renamed.clone()));
    assert!(!app.is_note_pinned(&renamed));
    assert!(app.state.session_for(&dir).unwrap().pinned_notes.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

/// A note opened from outside the app shows the notes beside it, without making their folder the
/// workspace.
#[test]
fn a_note_opened_from_outside_lists_the_notes_beside_it() {
    let dir = plinth_config::files::canonicalize(sample_folder("nearby-notes"))
        .unwrap()
        .join("beside");
    std::fs::create_dir_all(dir.join("deeper")).unwrap();
    for name in ["first.md", "second.md", "third.md", "deeper/hidden.md"] {
        std::fs::write(dir.join(name), format!("# {name}\n\nSome text here.\n")).unwrap();
    }
    let mut app = blank_app(false);
    app.panels.sidebar.legacy_chrome = false;
    app.init_standalone_doc();
    app.open_path(&dir.join("first.md"));
    app.browse_nearby_notes();
    app.relayout();
    paint(&mut app);

    assert!(app.sidebar_open());
    let mut names: Vec<_> = (app.panels.sidebar.flat_notes.items.iter())
        .map(|item| item.stem.clone())
        .collect();
    names.sort();
    assert_eq!(names, ["first", "second", "third"]);
    crate::app::snapshot::shoot(&mut app, "nearby-notes");

    // A click opens the note in this window. The folder stays outside the workspace.
    let row = (app.panels.sidebar.flat_notes.items.iter())
        .position(|item| item.stem == "second")
        .unwrap();
    let tree = app.layout.tree;
    let at = (
        tree.x + 60.0,
        tree.y + (row as f32 + 0.5) * crate::app::workspace::flat_list::FLAT_ROW,
    );
    click(&mut app, at);
    paint(&mut app);
    assert_eq!(
        app.editor.active().unwrap().path.as_deref(),
        Some(dir.join("second.md").as_path())
    );
    assert_eq!(app.editor.tab_count(), 1);
    assert!(app.editor.workspace.is_none());

    // The two tabs switch between the list and the headings.
    let outline = center(app.panels.sidebar.navigation.outline);
    click(&mut app, outline);
    paint(&mut app);
    assert_eq!(app.panels.sidebar.view, SidebarView::Outline);
    assert!(app.layout.outline.h > 100.0);
    let files = center(app.panels.sidebar.navigation.files_tab);
    click(&mut app, files);
    paint(&mut app);
    assert!(app.nearby_notes_shown());

    // Closing the list is remembered for the next note opened this way.
    let toggle = center(app.layout.sidebar_button);
    click(&mut app, toggle);
    assert!(app.state.nearby_notes_hidden);
    app.browse_nearby_notes();
    assert!(!app.sidebar_open());
    std::fs::remove_dir_all(&dir).unwrap();
}
