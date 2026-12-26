//! 笔记库的磁盘、卡片点击、滚动与保留编辑现场的集成测试。

use super::*;
use crate::app::workspace::library::{CardContent, LibraryTarget, PreviewLine};
use crate::theme::TREE_ROW;

fn hit(app: &App, target: LibraryTarget) -> Rect {
    app.hits
        .library
        .iter()
        .find(|(_, t)| *t == target)
        .unwrap()
        .0
}

fn press(app: &mut App, rect: Rect) {
    click(app, (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0));
    paint(app);
}

#[test]
fn library_browses_real_folders_and_returns_to_the_same_notes() {
    let dir = sample_folder("library-browse");
    let notes = dir.join("笔记库");
    std::fs::create_dir(&notes).unwrap();
    let root = dayleaf_config::files::canonicalize(&notes).unwrap();
    let folder = root.join("博客");
    let note = folder.join("随笔.md");
    std::fs::create_dir_all(&folder).unwrap();
    let source = "---\ntags: [日记]\n---\n\n# 随笔\n\n第一段。\n下一行。\n\n第二段。\n";
    std::fs::write(&note, source).unwrap();
    std::fs::write(root.join(".private.md"), "hidden").unwrap();
    std::fs::write(root.join("说明.MD"), "这是根目录的说明。").unwrap();

    let mut app = blank_app(false);
    App::apply_preview_state(&mut app.editor, &app.state);
    app.open_path(&root);
    paint(&mut app);
    assert!(app.library_shown());
    assert_eq!(app.library.folder.as_deref(), Some(root.as_path()));
    assert!(app.editor.documents.is_empty());
    assert!(app.library_home_button().bottom() <= app.layout.tree.y);
    assert_eq!(app.library.cards.len(), 2);
    assert_eq!(app.library.cards[0].name, "博客");
    let CardContent::Folder(Some(count)) = &app.library.cards[0].content else {
        panic!("文件夹没有数量")
    };
    assert_eq!(*count, 1);
    assert_eq!(app.library.cards[1].name, "说明");
    assert!(matches!(app.library.cards[1].content, CardContent::Note(_)));

    let folder_card = hit(&app, LibraryTarget::Card(0));
    let paper = hit(&app, LibraryTarget::Card(1));
    // A folder is a chip over the cards of the notes.
    assert_eq!((folder_card.h, paper.h), (40.0, 172.0));
    assert!(folder_card.bottom() < paper.y && folder_card.w < paper.w);
    press(&mut app, folder_card);
    assert_eq!(
        app.editor.root(),
        Some(root.as_path()),
        "浏览不会切换笔记库"
    );
    assert_eq!(app.library.folder.as_deref(), Some(folder.as_path()));
    let CardContent::Note(lines) = &app.library.cards[0].content else {
        panic!("缺少笔记预览")
    };
    assert_eq!(
        lines.as_slice(),
        [
            PreviewLine::Heading("随笔".into()),
            PreviewLine::Text("第一段。下一行。".into()),
            PreviewLine::Text("第二段。".into())
        ]
    );
    assert_eq!(app.library.cards.len(), 1);
    let home = app.library_home_button();
    press(&mut app, home);
    assert_eq!(app.library.folder.as_deref(), Some(root.as_path()));

    // 在主页使用现有的文件树浏览文件夹，仍能展开和定位原目录。
    let row = row_of(&app, "博客");
    let tree = app.layout.tree;
    press(
        &mut app,
        Rect::new(
            tree.x + 10.0,
            tree.y + row as f32 * TREE_ROW,
            80.0,
            TREE_ROW,
        ),
    );
    assert_eq!(app.library.folder.as_deref(), Some(folder.as_path()));
    let note_card = hit(&app, LibraryTarget::Card(0));
    press(&mut app, note_card);
    assert!(app.markdown_live());
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.path.as_ref(), Some(&note));
    let id = doc.id;
    app.config.auto_save = Some(dayleaf_config::AutoSave::Off);
    app.run(Command::Insert("未保存".into()));
    assert!(app.editor.active().unwrap().is_dirty());

    let home = app.library_home_button();
    press(&mut app, home);
    assert!(app.library_shown());
    assert_eq!(app.library.folder.as_deref(), Some(root.as_path()));
    assert_eq!(app.editor.documents.len(), 1);
    assert!(app.editor.document(id).unwrap().is_dirty());
    press(&mut app, home);
    assert!(app.library_shown() && app.editor.active.is_none());
    app.show_document(app.editor.index_of(id).unwrap());
    paint(&mut app);
    assert_eq!(app.editor.active().unwrap().id, id);
    assert!(app.editor.active().unwrap().is_dirty());
    assert_eq!(
        std::fs::read_to_string(note).unwrap(),
        source,
        "浏览不会改写笔记"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn library_card_drag_drops_into_folder_reorders_grid_and_cancels_on_escape() {
    let (mut app, root) = note_app("library-card-drag");
    app.browse_library();
    paint(&mut app);

    let folder = root.join("Recipes");
    let cfg = root.join("config.txt");
    let mint = root.join("薄荷.md");

    let card_rect = |app: &App, target_path: &Path| -> Rect {
        let index = app
            .library
            .cards
            .iter()
            .position(|c| c.path == target_path)
            .unwrap();
        hit(app, LibraryTarget::Card(index))
    };

    // 1. Short click (< 5px) still opens a note card on mouse_up.
    let mint_rect = card_rect(&app, &mint);
    app.on_mouse_move(
        mint_rect.x + mint_rect.w * 0.5,
        mint_rect.y + mint_rect.h * 0.5,
    );
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_move(
        mint_rect.x + mint_rect.w * 0.5 + 2.0,
        mint_rect.y + mint_rect.h * 0.5 + 2.0,
    );
    app.on_mouse_up(MouseButton::Left);
    paint(&mut app);
    assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&mint));

    // Return to library root.
    app.browse_library_folder(root.clone(), Focus::Editor);
    paint(&mut app);

    // 2. Pressing Escape during an active card drag cancels without moving files or changing order.
    let before_names: Vec<_> = app.library.cards.iter().map(|c| c.name.clone()).collect();
    let r_cfg = card_rect(&app, &cfg);
    let r_folder = card_rect(&app, &folder);
    app.on_mouse_move(r_cfg.x + r_cfg.w * 0.5, r_cfg.y + r_cfg.h * 0.5);
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_move(r_folder.x + r_folder.w * 0.5, r_folder.y + r_folder.h * 0.5);
    assert!(app.library.has_card_drag());
    assert_eq!(app.library.drop_over_folder(), Some(folder.as_path()));
    app.on_key_press(
        &crate::app::input::keyboard::KeyPress {
            state: winit::event::ElementState::Pressed,
            logical_key: winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape),
            physical_key: winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape),
            location: winit::keyboard::KeyLocation::Standard,
            text: None,
            repeat: false,
        },
        "",
    );
    assert!(!app.library.has_card_drag());
    assert!(cfg.exists());
    let after_escape: Vec<_> = app.library.cards.iter().map(|c| c.name.clone()).collect();
    assert_eq!(after_escape, before_names);

    // 3. Dragging config.txt onto the middle of Recipes moves the file into Recipes.
    let r_cfg = card_rect(&app, &cfg);
    let r_folder = card_rect(&app, &folder);
    app.on_mouse_move(r_cfg.x + r_cfg.w * 0.5, r_cfg.y + r_cfg.h * 0.5);
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_move(r_folder.x + r_folder.w * 0.5, r_folder.y + r_folder.h * 0.5);
    assert_eq!(app.library.drop_over_folder(), Some(folder.as_path()));
    app.on_mouse_up(MouseButton::Left);
    paint(&mut app);
    assert!(!cfg.exists());
    assert!(folder.join("config.txt").exists());

    // 4. Dropping 薄荷.md beside another note changes the order of the notes; the folders stay over
    // them.
    std::fs::write(root.join("海鹽.md"), "# 海鹽\n").unwrap();
    app.refresh_library();
    paint(&mut app);
    let notes: Vec<_> = (app.library.cards.iter())
        .filter(|card| !card.is_folder())
        .map(|card| card.path.clone())
        .collect();
    let from = notes.iter().position(|path| *path == mint).unwrap();
    let other = if from == 0 { 1 } else { from - 1 };
    let r_mint = card_rect(&app, &mint);
    let r_other = card_rect(&app, &notes[other]);
    let edge = if from == 0 { 0.8 } else { 0.2 };
    app.on_mouse_move(r_mint.x + r_mint.w * 0.5, r_mint.y + r_mint.h * 0.5);
    app.on_mouse_down(MouseButton::Left);
    app.on_mouse_move(r_other.x + r_other.w * edge, r_other.y + r_other.h * 0.5);
    assert!(app.library.drop_over_folder().is_none());
    app.on_mouse_up(MouseButton::Left);
    paint(&mut app);

    assert!(app.panels.sidebar.manual_sort);
    let saved = app.panels.sidebar.manual_orders.get(&root).unwrap();
    let place = |name: &str| saved.iter().position(|n| n == name).unwrap();
    let other_name = notes[other].file_name().unwrap().to_str().unwrap();
    assert!(place("Recipes") < place("薄荷.md"), "{saved:?}");
    assert_eq!(
        place("薄荷.md") < place(other_name),
        from != 0,
        "薄荷.md should change places with its neighbour: {saved:?}"
    );

    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn card_previews_keep_the_state_of_tasks() {
    use crate::app::workspace::library::{PreviewLine, preview_lines};
    assert_eq!(
        preview_lines("- [ ] 未讀\n- [x] 讀完\n- 一般\n"),
        [
            PreviewLine::Task("未讀".into(), false),
            PreviewLine::Task("讀完".into(), true),
            PreviewLine::List("一般".into()),
        ]
    );
}
