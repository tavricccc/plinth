//! 文件树的测试：放不下的名称、横向滚动、新建条目的输入行、工具栏、固定在顶部的目录，
//! 紧凑目录。

use super::*;

mod rows;

#[test]
fn tree_tools_create_a_file_and_collapse_folders() {
    let dir = sample_folder("tools");
    let mut app = app_with(&dir.join("a.txt"), false);
    paint(&mut app);

    let button = |app: &App, tool: TreeTool| {
        app.hits
            .tree_tools
            .iter()
            .find(|(_, t)| *t == tool)
            .map(|(r, _)| *r)
            .unwrap()
    };

    // 新建文件：输入名称并回车，文件被创建并打开。
    let new_file = button(&app, TreeTool::NewFile);
    app.on_mouse_move(new_file.x + 4.0, new_file.y + 4.0);
    app.on_mouse_down(MouseButton::Left);
    assert!(matches!(
        app.panels.name_input.as_ref().map(|e| e.kind),
        Some(EntryKind::File)
    ));
    app.edit_field(|f| f.insert("deep/hello.rs"));
    app.submit_prompt();
    assert!(dir.join("deep/hello.rs").exists());
    assert_eq!(app.editor.active().unwrap().name(), "hello.rs");
    assert!(app.panels.name_input.is_none());

    // 新建目录：创建在选中文件所在的目录中（`hello.rs` 在 `deep` 里），焦点留在文件树。
    paint(&mut app);
    let new_folder = button(&app, TreeTool::NewFolder);
    app.on_mouse_move(new_folder.x + 4.0, new_folder.y + 4.0);
    app.on_mouse_down(MouseButton::Left);
    app.edit_field(|f| f.insert("docs"));
    app.submit_prompt();
    assert!(dir.join("deep/docs").is_dir());
    assert_eq!(app.focus, Focus::Tree);

    // 点击「刷新」后文件树仍然存在，没有报错。
    let refresh = button(&app, TreeTool::Refresh);
    app.on_mouse_move(refresh.x + 4.0, refresh.y + 4.0);
    app.on_mouse_down(MouseButton::Left);
    assert!(app.editor.workspace.is_some());

    // 全部折叠：只剩根目录下的行；选中的文件被收起时，改为选中包含它的最外层目录。
    let collapse = button(&app, TreeTool::CollapseAll);
    app.on_mouse_move(collapse.x + 4.0, collapse.y + 4.0);
    app.on_mouse_down(MouseButton::Left);
    let ws = app.editor.workspace.as_ref().unwrap();
    assert!(ws.rows().iter().all(|e| e.depth == 0));

    std::fs::remove_dir_all(&dir).unwrap();
}

/// 打开含 `src/main/java/{a,b}` 的目录，展开 `src`，并绘制一帧。
fn compact_app(name: &str) -> (App, PathBuf, usize) {
    let dir = sample_folder(name);
    let root = dir.join("project");
    std::fs::create_dir_all(root.join("src/main/java/a")).unwrap();
    std::fs::create_dir_all(root.join("src/main/java/b")).unwrap();
    let mut app = app_with(&root, true);
    let root = app.editor.root().unwrap().to_path_buf();
    let row = row_of(&app, "src");
    let ws = app.editor.workspace.as_mut().unwrap();
    ws.toggle(row);
    ws.select(None);
    paint(&mut app);
    (app, root, row)
}
