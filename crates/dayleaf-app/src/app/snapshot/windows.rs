//! 单进程多窗口（`crate::dayleaf`）的测试：关闭单个窗口、退出全部、切换到开着目录的窗口、
//! 窗口之间同步设置与被剪切的文件。
//!
//! 测试没有事件循环，每步之后手动执行一次应用层收尾
//! （`settle_for_test`）。

use super::*;
use crate::dayleaf::{Dayleaf, Request};

/// 两个窗口：第一个开着 `name` 目录里的 `src/main.rs`，第二个在开始页。
fn two_windows(
    name: &str,
) -> (
    Dayleaf,
    crate::dayleaf::WindowKey,
    crate::dayleaf::WindowKey,
    PathBuf,
) {
    let dir = search_folder(name);
    let mut dayleaf = Dayleaf::new(None, None);
    let a = dayleaf.add_detached(app_with(&dir.join("src/main.rs"), false));
    let b = dayleaf.add_detached(blank_app(false));
    (dayleaf, a, b, dir)
}

#[test]
fn closing_one_of_two_windows_drops_it_and_closing_the_last_one_quits() {
    let (mut dayleaf, a, b, dir) = two_windows("windows-close");
    dayleaf.app(b).request_close_window();
    assert!(dayleaf.app(b).window.closed);
    dayleaf.settle_for_test();
    assert_eq!(dayleaf.keys(), [a], "还有别的窗口时关掉的窗口去掉");

    // 关闭最后一个窗口就是退出。
    dayleaf.app(a).request_close_window();
    dayleaf.settle_for_test();
    assert_eq!(dayleaf.keys(), [a]);
    assert!(dayleaf.app(a).closing.quit_requested);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_a_window_without_a_folder_asks_about_unsaved_files() {
    let (mut dayleaf, a, b, dir) = two_windows("windows-close-untitled");
    let root = super::workspace::session::backup_root("windows-close-untitled");
    for key in [a, b] {
        dayleaf.app(key).backup.root = Some(root.clone());
    }
    // 没开目录的窗口中有未保存的笔记：备份没有之后恢复的时机，关闭前必须询问。
    dayleaf.app(b).new_file();
    dayleaf.app(b).run(Command::Insert("笔记".into()));
    dayleaf.app(b).request_close_window();
    assert!(dayleaf.app(b).closing.prompt.is_some() && !dayleaf.app(b).window.closed);
    dayleaf.app(b).answer_save_prompt(SaveChoice::Cancel);
    dayleaf.settle_for_test();
    assert_eq!(dayleaf.keys(), [a, b], "取消了就留着");

    // 开着目录的窗口仍然不询问：内容写入备份，以后打开该目录时恢复。
    dayleaf.app(a).run(Command::Insert("// 还没存\n".into()));
    dayleaf.app(a).request_close_window();
    assert!(dayleaf.app(a).closing.prompt.is_none() && dayleaf.app(a).window.closed);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cancelling_in_one_window_calls_the_whole_quit_off() {
    let (mut dayleaf, a, b, dir) = two_windows("windows-quit-cancel");
    // 第二个窗口有不能热退出的修改：退出时要问。
    dayleaf.app(b).config.hot_exit = Some(false);
    dayleaf.app(b).new_file();
    dayleaf.app(b).run(Command::Insert("x".into()));
    dayleaf.set_active(b);

    dayleaf.app(a).request_quit();
    let (_, exit) = dayleaf.settle_for_test();
    assert!(
        !exit && dayleaf.app(b).closing.prompt.is_some(),
        "第二个窗口在问"
    );
    assert!(dayleaf.app(a).closing.quit_requested);

    dayleaf.app(b).answer_save_prompt(SaveChoice::Cancel);
    let (_, exit) = dayleaf.settle_for_test();
    assert!(!exit);
    assert!(
        !dayleaf.app(a).closing.quit_requested,
        "取消了：已经同意退出的窗口照常开着"
    );
    assert!(!dayleaf.app(b).closing.quit_requested);

    // 再退一次，这次不保存：都退了。
    dayleaf.app(a).request_quit();
    dayleaf.settle_for_test();
    dayleaf.app(b).answer_save_prompt(SaveChoice::Discard);
    let (_, exit) = dayleaf.settle_for_test();
    assert!(exit);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opening_a_folder_that_another_window_has_open_switches_to_that_window() {
    let (mut dayleaf, a, b, dir) = two_windows("windows-focus");
    // 第一个窗口开着的是 `src`（打开文件时以它所在的目录为项目）。
    dayleaf.app(b).switch_folder(&dir.join("src"));
    let (requests, _) = dayleaf.settle_for_test();
    assert_eq!(requests, [Request::Focus(a)]);
    assert!(dayleaf.app(b).editor.root().is_none(), "不在这里再开一份");

    // 提示框里选了切过去（移除开在另一个窗口里的工作树时）：同样只切过去；那个窗口已经关了时
    // 什么也不做。
    let src = dayleaf_config::files::canonicalize(dir.join("src")).unwrap();
    assert!(dayleaf.app(b).focus_window_with(&src));
    let (requests, _) = dayleaf.settle_for_test();
    assert_eq!(requests, [Request::Focus(a)]);
    let unrelated = search_folder("windows-focus-unrelated");
    let unrelated = dayleaf_config::files::canonicalize(&unrelated).unwrap();
    assert!(!dayleaf.app(b).focus_window_with(&unrelated));
    let (requests, _) = dayleaf.settle_for_test();
    assert!(requests.is_empty());
    let _ = std::fs::remove_dir_all(&unrelated);

    // 新建窗口的请求交给应用层。
    dayleaf.app(b).run_action(crate::keymap::Action::NewWindow);
    let (requests, _) = dayleaf.settle_for_test();
    assert_eq!(requests, [Request::NewWindow(None)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_written_back_keep_what_was_edited_in_the_file_meanwhile() {
    let (mut dayleaf, a, b, dir) = two_windows("windows-config-edits");
    let path = dir.join("config.json");
    for key in [a, b] {
        dayleaf.app(key).store.config_path = Some(path.clone());
    }
    // 程序运行期间，用户在 dayleaf 之外手动修改了配置文件，之后在设置页中修改了另一项。
    std::fs::write(&path, r#"{"editor": {"size": 16}}"#).unwrap();
    dayleaf.app(a).settings_toggle(Setting::WordWrap);
    dayleaf.settle_for_test();

    let (config, _) = Config::load_from(&path);
    assert_eq!(
        (config.editor_size, config.word_wrap),
        (Some(16.0), Some(true))
    );
    // 手动修改的字号没有被覆盖，两个窗口都已应用。
    for key in [a, b] {
        assert_eq!(dayleaf.app(key).config, config);
        assert_eq!(dayleaf.app(key).fonts.code, 16.0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn standalone_and_workspace_frames_survive_separate_launches() {
    use dayleaf_config::{State, WindowFrame};

    let dir = sample_folder("window-placement");
    let path = dir.join("state.json");
    let workspace = WindowFrame {
        position: Some((-1650.0, 72.0)),
        width: 1024.0,
        height: 708.0,
        scale: 1.25,
        maximized: true,
    };
    let document = WindowFrame {
        position: Some((160.0, 42.0)),
        width: 682.0,
        height: 590.0,
        scale: 1.5,
        maximized: false,
    };

    // 离屏窗口用已测得的正常尺寸，走与退出时相同的现场保存流程。
    let mut first = app_with(&dir.join("short.rs"), false);
    first.window.frame = Some(workspace);
    first.prepare_exit();
    first.state.save_to(&path).unwrap();

    let mut single = blank_app(false);
    single.init_standalone_doc();
    single.state = State::load_from(&path);
    assert_eq!(single.saved_window_frame(), None);
    single.window.frame = Some(document);
    single.prepare_exit();
    single.state.save_to(&path).unwrap();

    let mut next = blank_app(false);
    next.state = State::load_from(&path);
    assert_eq!(next.saved_window_frame(), Some(workspace));
    next.init_standalone_doc();
    assert_eq!(next.saved_window_frame(), Some(document));
    next.config.restore_window = Some(false);
    assert_eq!(next.saved_window_frame(), None);
    next.window.frame = Some(workspace);
    next.prepare_exit();
    assert_eq!(next.state.standalone_window, Some(document));

    first.state = State::load_from(&path);
    first.state.window = Some(document);
    assert_eq!(first.saved_window_frame(), Some(workspace));
    // Opened from another window, the folder still goes back to its own place.
    assert_eq!(first.folder_window_frame(), Some(workspace));
    assert_eq!(next.folder_window_frame(), None);
    first.config.restore_window = Some(false);
    assert_eq!(first.saved_window_frame(), None);
}

#[test]
fn other_windows_are_remembered_at_quit_and_reopened_at_launch() {
    let first = search_folder("windows-restore-a");
    let second = search_folder("windows-restore-b");
    let state_path = first.with_file_name("windows-restore-state.json");
    let _ = std::fs::remove_file(&state_path);
    let template = crate::dayleaf::Template {
        config_path: None,
        state_path: Some(state_path.clone()),
        backup_root: None,
    };
    let mut dayleaf = Dayleaf::new(None, Some(template.clone()));
    let a = dayleaf.add_detached(app_with(&first, false));
    let b = dayleaf.add_detached(app_with(&second, false));
    dayleaf.set_active(a);
    dayleaf.remember_windows_for_test();
    let root = |dayleaf: &mut Dayleaf, key| dayleaf.app(key).editor.root().map(Path::to_path_buf);
    let others = State::load_from(&state_path).others;
    assert_eq!(
        others,
        [root(&mut dayleaf, b).unwrap()],
        "当前窗口的由它自己记在 `last`"
    );

    // 下次启动：第一个窗口在开始页上时，第一个目录开在它里面，不多留一个空窗口。
    let mut dayleaf = Dayleaf::new(None, Some(template));
    let a = dayleaf.add_detached(blank_app(false));
    dayleaf.restore_windows(&others);
    assert_eq!(root(&mut dayleaf, a), others.first().cloned());
    assert!(dayleaf.settle_for_test().0.is_empty());

    // 第一个窗口开着别的目录：其余的各开一个窗口，最后切回第一个窗口。
    let mut dayleaf = Dayleaf::new(None, None);
    let a = dayleaf.add_detached(app_with(&first, false));
    dayleaf.restore_windows(&others);
    let (requests, _) = dayleaf.settle_for_test();
    assert_eq!(
        requests,
        [Request::RestoreWindow(others[0].clone()), Request::Focus(a)]
    );
    let _ = std::fs::remove_dir_all(&first);
    let _ = std::fs::remove_dir_all(&second);
    let _ = std::fs::remove_file(&state_path);
    let _ = std::fs::remove_file(state_path.with_extension("lock"));
}

/// 在一个窗口剪切、到另一个窗口的目录里粘贴。
///
/// 回归：此前的实现在一个窗口剪切、到另一个窗口粘贴时失败，只能移动本窗口目录里的文件；
/// 文件移过去以后，剪切那边打开着的文档要跟到新位置。
#[test]
fn files_cut_in_one_window_move_into_another_windows_folder() {
    let a_dir = search_folder("windows-move-a");
    let b_dir = search_folder("windows-move-b");
    let notes = a_dir.join("notes.txt");
    std::fs::write(&notes, "笔记\n").unwrap();
    let mut dayleaf = Dayleaf::new(None, None);
    let a = dayleaf.add_detached(app_with(&notes, false));
    let b = dayleaf.add_detached(app_with(&b_dir.join("src/main.rs"), false));

    dayleaf.app(a).cut_entries(std::slice::from_ref(&notes));
    dayleaf.app(b).clipboard.copied_files = vec![notes.clone()];
    let target = dayleaf
        .app(b)
        .editor
        .workspace
        .as_ref()
        .unwrap()
        .target_dir();
    dayleaf.app(b).paste_into_tree();
    dayleaf.settle_for_test();

    let moved = target.join("notes.txt");
    assert!(moved.exists() && !notes.exists());
    let doc = dayleaf.app(a).editor.active().unwrap();
    assert_eq!(doc.path.as_deref(), Some(moved.as_path()));
    assert!(
        dayleaf.app(b).link.shared.cut_files.borrow().is_empty(),
        "只移一次"
    );
    let _ = std::fs::remove_dir_all(&a_dir);
    let _ = std::fs::remove_dir_all(&b_dir);
}

/// 开着热退出时，未保存的文档写进备份，退出时不询问；关了热退出时仍然要问。
#[test]
fn unsaved_files_are_backed_up_again_at_quit() {
    let dir = search_folder("windows-quit-backed-up");
    let root = super::workspace::session::backup_root("windows-quit-backed-up");
    let mut app = app_with(&dir.join("src/main.rs"), false);
    app.backup.root = Some(root.clone());
    app.run(Command::Insert("// 还没存\n".into()));
    super::workspace::session::back_up_now(&mut app);
    // 退出时按当前内容再写一次：备份之后又输入的内容也在里面。
    app.run(Command::Insert("// 又改了\n".into()));
    app.request_quit();
    assert!(app.closing.prompt.is_none() && app.closing.quit_requested);
    app.prepare_exit();
    let folder = app.editor.workspace.as_ref().unwrap().root.clone();
    let backups = dayleaf_editor::backup::Backups::new(&root, Some(&folder)).read_all();
    let text = backups[0].text().unwrap();
    assert!(text.starts_with("// 还没存\n// 又改了\n"), "{text:?}");

    app.closing.quit_requested = false;
    app.config.hot_exit = Some(false);
    app.request_quit();
    assert!(app.closing.prompt.is_some());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn files_opened_from_outside_get_their_own_tab_and_never_replace_the_workspace() {
    let ws = dayleaf_config::files::canonicalize(sample_folder("external-open-ws")).unwrap();
    let vault = dayleaf_config::files::canonicalize(sample_folder("external-open-vault")).unwrap();
    let loose = dayleaf_config::files::canonicalize(sample_folder("external-open-loose")).unwrap();
    let current = ws.join("current.md");
    let outside = loose.join("outside.md");
    let note = vault.join("note.md");
    for (path, text) in [
        (&current, "# Current\n"),
        (&outside, "# Outside\n"),
        (&note, "# Vault\n"),
    ] {
        std::fs::write(path, text).unwrap();
    }
    let target = |path: &Path| crate::cli::Target {
        path: path.to_path_buf(),
        line: None,
        col: None,
    };

    let mut dayleaf = Dayleaf::new(None, None);
    let mut app = blank_app(false);
    app.panels.sidebar.legacy_chrome = false;
    app.config.auto_save = Some(dayleaf_config::AutoSave::Off);
    app.open_folder_now(&ws);
    app.open_path(&current);
    app.state.register_notebook(&vault);
    let key = dayleaf.add_detached(app);
    dayleaf.set_active(key);
    dayleaf.settle_for_test();

    // 不属于任何工作区的文件：在当前窗口新开一个标签，原来的文件仍然开着。
    assert_eq!(dayleaf.window_for_test(&[target(&outside)]), Ok(key));
    dayleaf.app(key).open_files(&[target(&outside)]);
    let paths: Vec<_> = (dayleaf.app(key).editor.documents.iter())
        .filter_map(|d| d.path.clone())
        .collect();
    assert!(
        paths.contains(&current) && paths.contains(&outside),
        "{paths:?}"
    );
    assert_eq!(dayleaf.app(key).editor.root(), Some(ws.as_path()));

    // 属于另一个已记录工作区的文件：不替换当前窗口的工作区，交给新窗口。
    assert_eq!(
        dayleaf.window_for_test(&[target(&note)]),
        Err(Some(vault.clone()))
    );
    assert_eq!(dayleaf.app(key).editor.root(), Some(ws.as_path()));

    for path in [ws, vault, loose] {
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn a_dropped_file_waits_for_the_workspace_switch_before_opening() {
    let ws = dayleaf_config::files::canonicalize(sample_folder("deferred-open-ws")).unwrap();
    let vault = dayleaf_config::files::canonicalize(sample_folder("deferred-open-vault")).unwrap();
    let draft = ws.join("draft.md");
    let note = vault.join("note.md");
    std::fs::write(&draft, "# Draft\n").unwrap();
    std::fs::write(&note, "# Vault\n").unwrap();

    let mut dayleaf = Dayleaf::new(None, None);
    let mut app = blank_app(false);
    app.panels.sidebar.legacy_chrome = false;
    app.config.auto_save = Some(dayleaf_config::AutoSave::Off);
    app.open_folder_now(&ws);
    app.open_path(&draft);
    app.editor.load_active();
    app.poll_loads();
    app.run(Command::Insert("未保存 ".into()));
    app.state.register_notebook(&vault);
    let key = dayleaf.add_detached(app);
    dayleaf.set_active(key);
    dayleaf.settle_for_test();

    // 旧工作区有未保存的修改：先问，问完之前不在旧工作区里打开目标文件。
    dayleaf.app(key).drop_plain(&note, None);
    assert!(dayleaf.app(key).closing.prompt.is_some());
    assert_eq!(dayleaf.app(key).editor.root(), Some(ws.as_path()));
    assert!(
        (dayleaf.app(key).editor.documents.iter()).all(|d| d.path.as_deref() != Some(&note)),
        "目标文件没有提前开在旧工作区里"
    );

    // 选了不保存：切换完成后目标文件才打开，不会被切换关掉。
    dayleaf.app(key).answer_save_prompt(SaveChoice::Discard);
    assert_eq!(dayleaf.app(key).editor.root(), Some(vault.as_path()));
    assert_eq!(
        dayleaf
            .app(key)
            .editor
            .active()
            .and_then(|d| d.path.clone()),
        Some(note.clone())
    );

    // 取消时不留下待打开的文件。
    dayleaf.app(key).run(Command::Insert("x".into()));
    dayleaf.app(key).drop_plain(&draft, None);
    if dayleaf.app(key).closing.prompt.is_some() {
        dayleaf.app(key).answer_save_prompt(SaveChoice::Cancel);
        assert!(dayleaf.app(key).closing.pending_open.is_none());
    }

    for path in [ws, vault] {
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn nested_folders_are_not_opened_in_two_windows_at_once() {
    let (mut dayleaf, a, b, dir) = two_windows("windows-nested");
    dayleaf.settle_for_test();
    let src = dayleaf_config::files::canonicalize(dir.join("src")).unwrap();
    let parent = dayleaf_config::files::canonicalize(&dir).unwrap();
    let child = src.join("nested");
    std::fs::create_dir_all(&child).unwrap();

    // 上级目录、下级目录都不在第二个窗口里另开：切到开着 `src` 的窗口并在那里说明。
    for folder in [&parent, &child] {
        dayleaf.app(b).switch_folder(folder);
        let (requests, _) = dayleaf.settle_for_test();
        assert_eq!(requests, [Request::Overlapping(a, folder.to_path_buf())]);
        assert!(dayleaf.app(b).editor.root().is_none(), "不在这里再开一份");
    }

    // 应用层处理该请求：切到那个窗口，并在其中提示。
    dayleaf.app(a).warn_overlapping_folder(&parent);
    assert!(
        dayleaf
            .app(a)
            .notice
            .text
            .as_deref()
            .is_some_and(|text| !text.is_empty())
    );

    // 同级的其他目录不受影响。
    let sibling = search_folder("windows-nested-sibling");
    let sibling = dayleaf_config::files::canonicalize(&sibling).unwrap();
    assert!(!dayleaf.app(b).focus_window_with(&sibling));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&sibling);
}
