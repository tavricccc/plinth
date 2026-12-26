//! Markdown 预览的测试：各类块的排版、目录、链接和滚动。

use super::*;

#[test]
fn clicking_a_task_box_toggles_it() {
    let (mut app, dir) = live_doc("md-task", "开头\n\n- [ ] 甲\n- [x] 乙\n");
    let task = crate::app::preview::markdown::laid::TASK;
    let boxes = |app: &App| -> Vec<dayleaf_render::Rect> {
        app.hits
            .markdown_links
            .iter()
            .filter(|(_, url)| url.starts_with(task))
            .map(|(r, _)| *r)
            .collect()
    };
    let caret = app.editor.active().unwrap().selection;
    let first = boxes(&app)[0];
    super::click(&mut app, (first.x + first.w / 2.0, first.y + first.h / 2.0));
    settle(&mut app);
    assert_eq!(doc_text(&app), "开头\n\n- [x] 甲\n- [x] 乙\n");
    // 光标不移动，也不因此进入编辑状态：列表仍按排版显示，勾选框保留。
    assert_eq!(app.editor.active().unwrap().selection, caret);
    let second = boxes(&app)[1];
    super::click(&mut app, (second.x + 2.0, second.y + 2.0));
    settle(&mut app);
    assert_eq!(doc_text(&app), "开头\n\n- [x] 甲\n- [ ] 乙\n");
    app.run(dayleaf_editor::Command::Undo);
    assert_eq!(doc_text(&app), "开头\n\n- [x] 甲\n- [x] 乙\n");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn links_to_headings_in_other_files_open_there() {
    let dir = sample_folder("md-other-file");
    let path = dir.join("README.md");
    std::fs::write(&path, "见 [用法](docs/guide.md#用法)。\n").unwrap();
    let mut guide = String::from("# 指南\n\n");
    for i in 0..80 {
        guide.push_str(&format!("第 {i} 段。\n\n"));
    }
    guide.push_str("## 用法\n\n照着做。\n");
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("docs/guide.md"), guide).unwrap();
    let mut app = app_with(&path, false);
    paint(&mut app);
    app.set_preview_mode(PreviewMode::Preview);
    settle(&mut app);
    let (rect, _) = app.hits.markdown_links[0].clone();
    command_click(&mut app, (rect.x + 2.0, rect.y + 2.0));
    settle(&mut app);
    let doc = app.editor.active().unwrap();
    assert!(doc.path.as_ref().unwrap().ends_with("docs/guide.md"));
    assert_eq!(doc.preview_mode(), PreviewMode::Preview);
    let top = app.preview.markdown.anchor_top("用法").unwrap();
    assert!(top > 0.0);
    assert!(app.preview.markdown.pending_anchor.is_none());
    let max = app.preview.markdown.height - app.preview.markdown.area.h;
    assert_eq!(app.preview.markdown.scroll(), top.min(max));

    let _ = std::fs::remove_dir_all(&dir);
}

/// 块的开头按删除键、块的末尾按向前删除键：隔着空行的两段正文合并为一段；上一块是代码块时
/// 不合并，光标移到代码的末尾。
#[test]
fn deleting_at_a_block_edge_joins_the_neighbouring_block() {
    use winit::keyboard::{Key, NamedKey};
    let text = "甲\n\n乙\n\n```\nc\n```\n\n丙\n";
    let (mut app, dir) = live_doc("md-join-blocks", text);
    put_caret(&mut app, "乙", false);
    assert!(app.markdown_key(&Key::Named(NamedKey::Backspace), false));
    settle(&mut app);
    assert!(
        with_caret(&app).starts_with("甲|乙\n\n```"),
        "{}",
        with_caret(&app)
    );
    app.run(dayleaf_editor::Command::Undo);
    assert_eq!(doc_text(&app), text);
    put_caret(&mut app, "甲", true);
    assert!(app.markdown_key(&Key::Named(NamedKey::Delete), false));
    settle(&mut app);
    assert!(
        with_caret(&app).starts_with("甲|乙\n\n```"),
        "{}",
        with_caret(&app)
    );
    app.run(dayleaf_editor::Command::Undo);
    put_caret(&mut app, "丙", false);
    assert!(app.markdown_key(&Key::Named(NamedKey::Backspace), false));
    settle(&mut app);
    assert_eq!(with_caret(&app), "甲\n\n乙\n\n```\nc|\n```\n\n丙\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Tab、⇧Tab 调整列表项的层级时，子项和续行随该项移动。
#[test]
fn tab_moves_a_list_item_with_its_children() {
    use winit::keyboard::{Key, NamedKey};
    let tab = Key::Named(NamedKey::Tab);
    let text = "- 一\n- 二\n  - 子\n\n    续行\n- 三\n";
    let (mut app, dir) = live_doc("md-tab-subtree", text);
    put_caret(&mut app, "二", true);
    assert!(app.markdown_key(&tab, false));
    settle(&mut app);
    assert_eq!(
        with_caret(&app),
        "- 一\n  - 二|\n    - 子\n\n      续行\n- 三\n"
    );
    app.pointer.modifiers = winit::keyboard::ModifiersState::SHIFT;
    assert!(app.markdown_key(&tab, false));
    app.pointer.modifiers = winit::keyboard::ModifiersState::empty();
    settle(&mut app);
    assert_eq!(with_caret(&app), text.replace("二", "二|"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 代码块的新建与删除：输入第三个反引号即补上闭围栏；回车进入代码块；空的代码块按一次删除键
/// 整块删除；有内容时在开围栏上删除只移除两行围栏；Ctrl+Enter 在代码块之后另起一段。
#[test]
fn code_blocks_are_created_and_removed_as_a_whole() {
    use winit::keyboard::{Key, NamedKey};
    let tick = Key::Character("`".into());
    let back = Key::Named(NamedKey::Backspace);
    let (mut app, dir) = live_doc("md-code-whole", "前文\n\n\n\n后文\n");
    let doc = app.editor.active_mut().unwrap();
    doc.selection = dayleaf_core::Selection::point(4);
    settle(&mut app);
    assert!(app.markdown_key(&tick, false));
    assert!(app.markdown_key(&tick, false));
    paint(&mut app);
    app.preview.markdown.cost = Some(std::time::Duration::MAX);
    assert!(app.markdown_key(&tick, false));
    paint(&mut app);
    assert_eq!(with_caret(&app), "前文\n\n```|\n```\n\n后文\n");
    // 后文没有成为代码。
    let shown = app.preview.markdown.full_text().unwrap();
    assert!(
        shown.ends_with("后文\n") || shown.ends_with("后文"),
        "{shown}"
    );
    assert!(!app.markdown_key(&Key::Named(NamedKey::Enter), false));
    app.run(dayleaf_editor::Command::Newline);
    settle(&mut app);
    assert_eq!(with_caret(&app), "前文\n\n```\n|\n```\n\n后文\n");
    // 有内容：在内容开头按删除键不删除；Ctrl+Enter 到代码块之后。
    app.run(dayleaf_editor::Command::Insert("x".into()));
    app.run(dayleaf_editor::Command::MoveLeft {
        word: false,
        extend: false,
    });
    settle(&mut app);
    assert!(app.markdown_key(&back, false));
    assert_eq!(with_caret(&app), "前文\n\n```\n|x\n```\n\n后文\n");
    app.pointer.modifiers = command_modifiers();
    assert!(app.markdown_key(&Key::Named(NamedKey::Enter), true));
    app.pointer.modifiers = winit::keyboard::ModifiersState::empty();
    settle(&mut app);
    assert_eq!(with_caret(&app), "前文\n\n```\nx\n```\n\n|\n\n后文\n");
    app.run(dayleaf_editor::Command::Undo);
    // 在开围栏上删除：移除两行围栏，保留内容。
    put_caret(&mut app, "```", true);
    assert!(app.markdown_key(&back, false));
    settle(&mut app);
    assert_eq!(with_caret(&app), "前文\n\n|x\n\n后文\n");
    app.run(dayleaf_editor::Command::Undo);
    // 空的代码块：按一次删除键整块删除。
    put_caret(&mut app, "x\n", false);
    app.run(dayleaf_editor::Command::Delete { word: false });
    settle(&mut app);
    assert!(app.markdown_key(&back, false));
    settle(&mut app);
    assert_eq!(with_caret(&app), "前文\n\n|\n\n后文\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn leaving_code_accepts_a_closer_at_least_as_long_as_its_fence() {
    use dayleaf_editor::Command;
    use winit::keyboard::{Key, NamedKey};
    for (name, source, expected) in [
        (
            "long-backticks",
            "````md\n```\n内容\n````",
            "````md\n```\n内容\n````\n\n下文",
        ),
        (
            "longer-tildes-crlf",
            "~~~text\r\n内容\r\n~~~~~",
            "~~~text\r\n内容\r\n~~~~~\r\n\r\n下文",
        ),
        (
            "quoted",
            "> ````text\n> 内容\n> `````",
            "> ````text\n> 内容\n> `````\n\n下文",
        ),
    ] {
        let (mut app, dir) = live_doc(&format!("md-fence-leave-{name}"), source);
        put_caret(&mut app, "内容", true);
        assert!(
            app.markdown_key(&Key::Named(NamedKey::Enter), true),
            "{name}"
        );
        app.run(Command::Insert("下文".into()));
        settle(&mut app);
        assert_eq!(doc_text(&app), expected);
        use dayleaf_preview::markdown::Block;
        let parsed = app.preview.markdown.session.parsed.as_ref().unwrap();
        assert!(matches!(parsed.blocks.last(), Some(Block::Paragraph(_))));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_false_closing_fence_cannot_be_used_to_leave_open_code() {
    use winit::keyboard::{Key, NamedKey};
    for (name, source) in [
        ("too-short", "````md\n内容\n```"),
        ("trailing-text", "```text\n内容\n```>"),
    ] {
        let (mut app, dir) = live_doc(&format!("md-open-fence-{name}"), source);
        put_caret(&mut app, "内容", true);
        assert!(
            !app.markdown_key(&Key::Named(NamedKey::Enter), true),
            "{name}"
        );
        app.run(dayleaf_editor::Command::DocEnd { extend: false });
        settle(&mut app);
        assert!(app.markdown_key(&Key::Named(NamedKey::ArrowDown), false));
        assert_eq!(doc_text(&app), source, "{name}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_fence_with_a_literal_quote_marker_is_not_empty() {
    use winit::keyboard::{Key, NamedKey};
    for (name, source) in [
        ("standalone", "```\n>\n```"),
        ("quoted", "> ```\n> >\n> ```"),
    ] {
        let (mut app, dir) = live_doc(&format!("md-fence-literal-greater-{name}"), source);
        app.run(dayleaf_editor::Command::DocEnd { extend: false });
        settle(&mut app);
        assert!(app.markdown_key(&Key::Named(NamedKey::Backspace), false));
        assert_eq!(doc_text(&app), source);
        assert!(with_caret(&app).contains(">|\n"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// Scrolling past the edge moves only what is drawn: the reading position stays, and a press lands
/// on the text or the row under the pointer.
#[test]
fn pulling_past_the_edge_keeps_positions_and_hit_targets() {
    use crate::app::ScrollTarget;
    use winit::event::{MouseScrollDelta, TouchPhase};
    let (mut app, dir) = live_doc("edge-pull", &"Heading and text\n\n".repeat(160));
    let area = app.preview.markdown.area;
    let (x, y) = super::point_of(&app, 1);
    app.pointer.mouse = (area.x + area.w * 0.5, area.y + area.h * 0.5);
    let pixel = |dy| MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(0.0, dy));
    app.config.ui_animations = Some(true);

    // A mouse wheel stops at the edge.
    app.on_wheel_event(MouseScrollDelta::LineDelta(0.0, 3.0), TouchPhase::Moved);
    assert_eq!(app.edge_offset(ScrollTarget::Markdown), 0.0);
    app.scroll.wheel.glide = None;

    app.on_wheel_event(pixel(160.0), TouchPhase::Started);
    assert!(app.edge_offset(ScrollTarget::Markdown) > 0.0);
    assert_eq!(app.edge_offset(ScrollTarget::Tree), 0.0);
    paint(&mut app);
    assert_eq!(app.preview.markdown.scroll(), 0.0);
    let moved = y + app.edge_offset(ScrollTarget::Markdown);
    assert_eq!(app.preview.markdown.offset_at(x, moved), Some(1));
    app.on_wheel_event(pixel(-280.0), TouchPhase::Moved);
    assert!(app.preview.markdown.scroll() > 0.0);
    assert_eq!(app.edge_offset(ScrollTarget::Markdown), 0.0);

    app.config.ui_animations = Some(false);
    app.on_wheel_event(pixel(500.0), TouchPhase::Started);
    assert_eq!(app.edge_offset(ScrollTarget::Markdown), 0.0);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A finger holds the pulled content for as long as it stays down.
#[test]
fn a_finger_holds_the_pull_until_it_lifts() {
    use crate::app::ScrollTarget;
    use winit::event::{DeviceId, Touch, TouchPhase};
    let (mut app, dir) = live_doc("edge-touch", &"Heading and text\n\n".repeat(160));
    let area = app.preview.markdown.area;
    app.config.ui_animations = Some(true);
    let (x, top) = (area.x + area.w * 0.5, area.y + 60.0);
    let touch = |app: &mut App, phase, y: f32| {
        app.on_touch(Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: winit::dpi::PhysicalPosition::new(f64::from(x), f64::from(y)),
            force: None,
            id: 1,
        });
    };
    touch(&mut app, TouchPhase::Started, top);
    touch(&mut app, TouchPhase::Moved, top + 150.0);
    let held = app.edge_offset(ScrollTarget::Markdown);
    assert!(held > 0.0);
    std::thread::sleep(std::time::Duration::from_millis(150));
    app.settle_pull();
    assert_eq!(app.edge_offset(ScrollTarget::Markdown), held);
    touch(&mut app, TouchPhase::Ended, top + 150.0);
    std::thread::sleep(std::time::Duration::from_millis(350));
    app.settle_pull();
    assert_eq!(app.edge_offset(ScrollTarget::Markdown), 0.0);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Rows pulled down in the sidebar are hit where they are drawn.
#[test]
fn a_pulled_sidebar_opens_the_row_under_the_pointer() {
    use crate::app::ScrollTarget;
    use winit::event::{MouseScrollDelta, TouchPhase};
    let root = sample_folder("edge-sidebar").join("notes");
    std::fs::create_dir_all(&root).unwrap();
    for i in 0..80 {
        std::fs::write(root.join(format!("{i:02}.md")), "# Note\n").unwrap();
    }
    let mut app = blank_app(false);
    app.config.ui_animations = Some(false);
    app.open_path(&root);
    app.set_sidebar(true);
    app.panels.sidebar.motion = None;
    app.pointer.cursor_inside = true;
    settle(&mut app);
    let tree = app.layout.tree;
    let x = tree.x + tree.w * 0.45;
    app.on_mouse_move(x, tree.y + 100.0);
    app.config.ui_animations = Some(true);
    app.on_wheel_event(
        MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(0.0, 3000.0)),
        TouchPhase::Started,
    );
    let offset = app.edge_offset(ScrollTarget::Tree);
    assert!(offset > app.tree_row_height());
    assert_eq!(app.panels.tree.scroll, 0.0);
    assert_eq!(app.tree_row_at(tree.y + offset * 0.5), None);
    let y = tree.y + offset + app.tree_row_height() * 0.5;
    assert_eq!(app.tree_row_at(y), Some(0));
    app.on_mouse_move(x, y);
    app.on_mouse_down(winit::event::MouseButton::Left);
    assert_eq!(app.edge_offset(ScrollTarget::Tree), 0.0);
}
