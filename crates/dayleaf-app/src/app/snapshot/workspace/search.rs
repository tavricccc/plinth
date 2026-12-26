//! 侧栏全局搜索面板与查找条行筛选的测试：搜索与结果行、单个与全部替换、「只显示匹配的
//! 行」、结果菜单、滚动条，以及悬停与按下的目标一致。

use super::*;
use crate::keymap::Action;

#[test]
fn first_search_hits_are_visible_on_the_next_draw_before_the_wake_event() {
    let dir = search_folder("first-search-frame");
    let mut app = app_with(&dir, false);
    paint(&mut app);
    app.open_global_search(false);
    app.panels.global.query.set_text("config");
    let query = app.global_query();
    let (sent, ready) = std::sync::mpsc::channel();
    app.panels
        .global
        .engine
        .start(&dir, &query, vec![], move || {
            let _ = sent.send(());
        });
    // The first hits are in, but the `Searched` event has not been handled.
    ready
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    assert!(app.panels.global.engine.results.is_empty());
    app.redraw();
    assert!(!app.panels.global.rows().is_empty());
    finish_search(&mut app);
    assert_eq!(app.panels.global.engine.total(), 8);
}

#[test]
fn global_search_finds_opens_and_replaces() {
    let dir = search_folder("global");
    let mut app = app_with(&dir, false);
    paint(&mut app);

    // 点击侧栏顶部的「搜索」：侧栏切换为搜索面板，焦点在查找输入框，文件树高度变为 0。
    let (search_tab, _) = app.sidebar_tabs()[1];
    app.on_mouse_move(search_tab.x + 4.0, search_tab.y + 4.0);
    assert_eq!(app.pointer.hover, Hover::ViewTab(SidebarView::Search));
    app.on_mouse_down(MouseButton::Left);
    assert_eq!(app.panels.sidebar.view, SidebarView::Search);
    assert_eq!(app.focus, Focus::GlobalQuery);
    assert_eq!(app.layout.tree.h, 0.0);

    // 输入后延迟一段时间才搜索（`due` 记录触发时间）；回车（这里直接调用）立即搜索。
    app.edit_field(|f| f.insert("config"));
    assert!(app.panels.global.due.is_some());
    app.run_global_search();
    finish_search(&mut app);
    let files: Vec<_> = app
        .panels
        .global
        .engine
        .results
        .iter()
        .map(|f| f.relative.as_str())
        .collect();
    assert_eq!(files, ["Cargo.toml", "src/config.rs", "src/main.rs"]);
    assert_eq!(app.panels.global.engine.total(), 8);
    assert_eq!(app.panels.global.rows().len(), 3 + 8);

    // 点击文件行收起其下的匹配，再次点击展开。
    let file_row = app.result_row_rect(0);
    app.on_mouse_move(file_row.x + 40.0, file_row.y + 10.0);
    app.on_mouse_down(MouseButton::Left);
    assert_eq!(app.panels.global.rows().len(), 3 + 7);
    app.on_mouse_down(MouseButton::Left);
    assert_eq!(app.panels.global.rows().len(), 3 + 8);

    // 点击一处匹配：打开文件并选中该匹配，焦点仍在结果列表。
    let index = app
        .panels
        .global
        .rows()
        .iter()
        .position(|&r| r == ResultRow::Match(1, 1))
        .unwrap();
    let row = app.result_row_rect(index);
    app.on_mouse_move(row.x + 60.0, row.y + 10.0);
    assert_eq!(app.pointer.hover, Hover::Result(index));
    app.on_mouse_down(MouseButton::Left);
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.name(), "config.rs");
    let selected = doc
        .text_range(doc.selection.from(), doc.selection.to())
        .unwrap();
    assert_eq!(selected, "config");
    assert_eq!(doc.text().line_of(doc.selection.head), 2);
    assert_eq!(app.focus, Focus::Results);

    // F4 跳到下一处匹配。
    app.next_result(false);
    let doc = app.editor.active().unwrap();
    assert_eq!(
        doc.text_range(doc.selection.from(), doc.selection.to())
            .unwrap(),
        "Config"
    );

    // 从结果中移除 `Cargo.toml`（不改动文件），再全部替换：未打开的文件直接写盘，
    // 已打开的文件在文档中修改。
    let cargo = app.result_row_rect(0);
    paint(&mut app);
    let (_, dismiss) = row_actions(cargo, false);
    app.on_mouse_move(dismiss.x + 4.0, dismiss.y + 4.0);
    assert_eq!(app.pointer.hover, Hover::RowAction(0, RowAction::Dismiss));
    app.on_mouse_down(MouseButton::Left);
    assert_eq!(app.panels.global.engine.results.len(), 2);

    // 弹出确认框后替换文字变了时不替换，等待用户重新确认。
    app.panels.global.replace_open = true;
    app.panels.global.replace.set_text("settings");
    // Painting the replacement rows must preview every match before confirmation.
    let before = std::fs::read(dir.join("src/main.rs")).unwrap();
    paint(&mut app);
    let preview = app
        .panels
        .global
        .cached_preview()
        .expect("replacement rows");
    for file in &app.panels.global.engine.results {
        for hit in &file.matches {
            assert_eq!(
                preview.apply(&hit.preview, hit.highlight.clone()),
                "settings"
            );
        }
    }
    assert_eq!(std::fs::read(dir.join("src/main.rs")).unwrap(), before);
    let total = app.panels.global.engine.total();
    app.ask_replace_all();
    app.panels.global.replace.set_text("unconfirmed");
    accept_replacement(&mut app);
    app.panels.global.replace.set_text("settings");
    assert_eq!(app.panels.global.engine.total(), total);
    assert!(
        std::fs::read_to_string(dir.join("src/main.rs"))
            .unwrap()
            .contains("config")
    );

    app.ask_replace_all();
    accept_replacement(&mut app);
    // 没有打开的文件原来的内容留在版本历史中。
    let root = app.history.local_history_root.clone().unwrap();
    let kept =
        crate::app::workspace::local_history::list_snapshots(&root, &dir.join("src/main.rs"));
    assert!(kept[0].preview.contains("fn main"));

    assert_eq!(
        std::fs::read_to_string(dir.join("src/main.rs")).unwrap(),
        "fn main() {\n    let settings = load_settings();\n    println!(\"{settings:?}\");\n}\n"
    );
    assert!(
        std::fs::read_to_string(dir.join("Cargo.toml"))
            .unwrap()
            .contains("config-demo")
    );
    // `config.rs` 已打开：替换发生在文档中，可以撤销；尚未保存，磁盘上的文件不变。
    let config = app.editor.active().unwrap();
    assert!(config.is_dirty());
    assert!(
        config
            .text()
            .substring(0, config.text().end_pos())
            .contains("load_settings")
    );
    assert!(
        std::fs::read_to_string(dir.join("src/config.rs"))
            .unwrap()
            .contains("load_config")
    );
    // 替换后重新搜索：被移除（因而未被替换）的 `Cargo.toml` 仍有匹配，其余文件已没有匹配。
    let left: Vec<_> = app
        .panels
        .global
        .engine
        .results
        .iter()
        .map(|f| f.relative.as_str())
        .collect();
    assert_eq!(left, ["Cargo.toml"]);

    // 点击「文件」回到文件树，焦点在文件树。
    let (files_tab, _) = app.sidebar_tabs()[0];
    app.on_mouse_move(files_tab.x + 4.0, files_tab.y + 4.0);
    app.on_mouse_down(MouseButton::Left);
    assert_eq!(app.panels.sidebar.view, SidebarView::Files);
    assert_eq!(app.focus, Focus::Tree);
    assert!(app.layout.tree.h > 0.0);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn showing_only_matching_lines_hides_the_rest_until_turned_off() {
    let dir = std::env::temp_dir().join(format!("dayleaf-filter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("app.git.log");
    // 样本：200 行日志，第 7、57、107、157 行（从 0 起）为 `ERROR`，其余为 `INFO`。
    let mut log = String::new();
    for i in 0..200 {
        let level = if i % 50 == 7 { "ERROR" } else { "INFO" };
        log.push_str(&format!("{i:03} {level} message\n"));
    }
    std::fs::write(&file, &log).unwrap();
    let mut app = app_with(&file, false);
    let rows = |app: &App| app.editor.active().unwrap().row_count();

    // Ctrl+F 搜索 `ERROR` 并开启「只显示匹配的行」：只剩四行。
    app.run_action(Action::Find);
    app.bars.find.input.set_text("ERROR");
    app.bars.search.set_query("ERROR");
    app.search_changed();
    app.run_action(Action::FilterLines);
    app.advance_search();
    paint(&mut app);
    assert!(app.bars.find.filter_lines);
    assert_eq!(rows(&app), 4);
    let doc = app.editor.active().unwrap();
    let shown: Vec<usize> = (0..4).map(|r| doc.line_of_row(r)).collect();
    assert_eq!(shown, [7, 57, 107, 157]);

    // 修改查询：显示的行随之变化；清空查询：显示全部行（200 行加末尾的空行，共 201 行）。
    app.bars.search.set_query("157");
    app.search_changed();
    app.advance_search();
    paint(&mut app);
    assert_eq!(rows(&app), 1);
    app.bars.search.clear_query();
    app.search_changed();
    app.advance_search();
    paint(&mut app);
    assert_eq!(rows(&app), 201);

    // 筛选状态下修改文本：等重新搜索完成后再筛选，被修改的行仍有匹配时保持显示。
    app.bars.search.set_query("ERROR");
    app.search_changed();
    app.advance_search();
    paint(&mut app);
    app.focus = Focus::Editor;
    let end = app.editor.active().unwrap().text().line_end(7);
    app.select(end, end);
    app.run(Command::Insert("!".into()));
    app.advance_search();
    paint(&mut app);
    assert_eq!(rows(&app), 4);

    // 关闭查找条：取消筛选，恢复显示全部行。
    app.close_search();
    app.advance_search();
    paint(&mut app);
    assert!(!app.bars.find.filter_lines);
    assert_eq!(rows(&app), 201);

    let _ = std::fs::remove_dir_all(&dir);
}

/// 建一个有两篇笔记的文件夹，各有一处 `needle`，搜索它并填好替换文字。
fn needles(name: &str) -> (App, PathBuf) {
    let dir = std::env::temp_dir().join(format!("dayleaf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for note in ["a.md", "b.md"] {
        std::fs::write(dir.join(note), "needle\n").unwrap();
    }
    let mut app = blank_app(false);
    app.open_folder(&dir);
    app.focus_global_search(true, Some("needle".into()));
    app.panels.global.replace.set_text("changed");
    app.run_global_search();
    finish_search(&mut app);
    (app, dir)
}

fn accept_replacement(app: &mut App) {
    use winit::keyboard::{Key, NamedKey};
    assert!(app.alert_key(&Key::Named(NamedKey::Enter), false));
    app.poll_replace_all();
    finish_search(app);
}

#[test]
fn replace_all_only_applies_to_what_was_confirmed() {
    for change in [
        "none",
        "refresh",
        "query",
        "replacement",
        "opened",
        "edited",
        "disk",
    ] {
        let (mut app, dir) = needles(&format!("replace-plan-{change}"));
        let (a, b) = (dir.join("a.md"), dir.join("b.md"));
        if change == "edited" {
            app.open_path(&b);
        }
        app.ask_replace_all();
        assert!(app.overlays.alert.is_some(), "{change}");
        match change {
            "refresh" => {
                app.panels.global.engine.refresh_files([(b.clone(), None)]);
                finish_search(&mut app);
            }
            "query" => app.panels.global.query.set_text("other"),
            "replacement" => app.panels.global.replace.set_text("unseen"),
            "opened" => app.open_path(&b),
            "edited" => app.run(dayleaf_editor::Command::Insert("prefix ".into())),
            // 文件变了，但通知还没到：没变的照常替换，变了的跳过。
            "disk" => std::fs::write(&b, "needle, then more\n").unwrap(),
            _ => {}
        }
        accept_replacement(&mut app);
        let read = |path: &Path| std::fs::read_to_string(path).unwrap();
        let (first, second) = match change {
            "none" => ("changed\n", "changed\n"),
            "disk" => ("changed\n", "needle, then more\n"),
            _ => ("needle\n", "needle\n"),
        };
        assert_eq!(
            (read(&a).as_str(), read(&b).as_str()),
            (first, second),
            "{change}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn an_incomplete_search_cannot_replace_everything() {
    let (mut app, dir) = needles("replace-incomplete");
    std::fs::remove_dir_all(&dir).unwrap();
    app.run_global_search();
    finish_search(&mut app);
    assert!(app.panels.global.engine.incomplete());
    app.ask_replace_all();
    assert!(app.overlays.alert.is_none());
}

#[test]
fn nothing_is_replaced_when_the_old_text_cannot_be_kept() {
    let (mut app, dir) = needles("replace-no-version");
    let blocked = dir.join("not-a-folder");
    std::fs::write(&blocked, "").unwrap();
    app.history.local_history_root = Some(blocked);
    app.ask_replace_all();
    accept_replacement(&mut app);
    assert_eq!(
        std::fs::read_to_string(dir.join("a.md")).unwrap(),
        "needle\n"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
