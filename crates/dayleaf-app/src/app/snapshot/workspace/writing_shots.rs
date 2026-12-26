//! Manual visual screenshot generator for the redesigned Dayleaf Sheet Windows desktop UI.
//!
//! Run with:
//! `DAYLEAF_SNAPSHOT_DIR=<dir> cargo test -p dayleaf-app --lib -- --ignored capture_redesign_screenshots`

use dayleaf_markdown::daily::{DayPart, day_path};
use dayleaf_render::Renderer;
use dayleaf_theme::Hue;

use super::*;
use crate::app::preview::markdown::block_ops::BlockSelection;
use crate::app::workspace::writing::capture::CaptureMode;
use crate::app::workspace::writing::{FolderIcon, WritingArea, local_today};
use crate::field::TextField;

pub(super) fn build_demo_notebook(name: &str) -> PathBuf {
    let base = sample_folder(name);
    let root = base.join("我的筆記");
    std::fs::create_dir_all(&root).unwrap();
    assert!(
        dayleaf_config::sync::starter::install(&root, &base.join("sync-state"), local_today())
            .unwrap()
    );
    root
}

/// Another accent for the screenshots, to see that nothing keeps a color of its own.
fn shot_hue() -> Hue {
    std::env::var("DAYLEAF_SNAPSHOT_HUE")
        .ok()
        .and_then(|id| id.parse().ok())
        .and_then(Hue::from_id)
        .unwrap_or(Hue::Leaf)
}

pub(super) fn new_demo_app(root: &Path, dark: bool) -> App {
    let mut app = blank_app(dark);
    app.panels.sidebar.legacy_chrome = false;
    app.config.ui_animations = Some(false);
    app.window.controls = true;
    app.config.ui_accent_hue = Some(shot_hue().id());
    app.select_theme(dark);

    let renderer = Renderer::offscreen_with_glyphs(
        1280.0,
        820.0,
        1.5,
        app.palette.frame_bg,
        shared_default_glyphs(),
    );
    app.frame.renderer = Some(renderer);
    app.apply_fonts().expect("bundled note fonts should load");
    app.measure_fonts();

    app.open_path(root);
    app.state
        .set_folder_icon(root, "日記", Some(FolderIcon::Diary.id()));
    if root.join(dayleaf_config::sync::starter::PIN).exists() {
        app.editor
            .workspace
            .as_mut()
            .unwrap()
            .set_pinned_notes([root.join(dayleaf_config::sync::starter::PIN)]);
    }
    app.refresh_writing_index();
    app.browse_library();
    app.relayout();

    // Wait briefly for the background library scan so note previews & folder covers populate.
    wait_for_library(&mut app);
    paint(&mut app);
    app
}

fn wait_for_library(app: &mut App) {
    let start = std::time::Instant::now();
    while app.library.loading() && start.elapsed() < std::time::Duration::from_secs(3) {
        app.poll_library();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    app.poll_library();
}

/// The notebook of the pictures: a week that was lived in, and tasks of every kind.
fn build_shot_notebook(name: &str) -> PathBuf {
    let root = build_demo_notebook(name);
    let today = local_today();
    let diary = |away: i64, text: &str| {
        let path = root.join(day_path(today.add_days(away), DayPart::Diary));
        std::fs::write(path, text).unwrap();
    };
    diary(
        0,
        "測試一段**粗體**文字。今天比較早起，走路去學校。路上的風很冷，但天空很乾淨，難得可以看到遠方的山。\n\n下午把專題的架構重新想了一次，刪掉兩個章節之後反而清楚很多。\n",
    );
    diary(-1, "下雨。整天在圖書館，把第二章改完了。\n");
    diary(-2, "跟阿哲去看了展，最後一間展廳只放一張椅子。\n");
    diary(-9, "第一次自己煮味噌湯，太鹹。\n");
    let on = |away: i64| today.add_days(away).stamp();
    let tasks = format!(
        "- [ ] 交英文作業 #學校 @{}\n- [ ] 專題開會 #專題 @{}\n- [ ] 交作業 #學校 @{}\n- [ ] 買禮物 #生活 @{}\n- [ ] 報告初稿 #專題 @{}\n- [ ] 整理桌面\n- [ ] 挑封面照片 #專題\n- [x] 還圖書館的書 #生活 @{}\n- [ ] 繳學費 #學校 @{}\n- [x] 買貓砂\n",
        on(0),
        on(1),
        on(1),
        on(3),
        on(40),
        on(-1),
        on(-2)
    );
    std::fs::write(root.join("待辦.md"), tasks).unwrap();
    std::fs::write(
        root.join(day_path(today, DayPart::Thoughts)),
        "09:12 片頭可以用走廊的聲音\n\n12:40 [Markdown 語法說明](https://example.com)\n\n14:20 問老師圖書館的展示櫃能不能借，最好是靠窗那一個\n",
    )
    .unwrap();
    root
}

/// The pages someone uses every day, wide, narrow and dark.
#[test]
#[ignore = "manual visual screenshot export"]
fn capture_redesign_screenshots() {
    crate::set_locale(dayleaf_i18n::Locale::ZhTw);
    let root = build_shot_notebook("redesign-shots");
    let today = local_today();
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        let mut app = new_demo_app(&root, dark);
        let show_day = |app: &mut App, away: i64| {
            app.open_day(today.add_days(away), false);
            app.parse_markdown_inline();
            paint(app);
        };
        show_day(&mut app, 0);
        shoot(&mut app, &format!("today-{theme}"));
        show_day(&mut app, -1);
        shoot(&mut app, &format!("past-day-{theme}"));
        app.go_writing_area(WritingArea::Calendar);
        shoot(&mut app, &format!("calendar-{theme}"));
        app.go_writing_area(WritingArea::Tasks);
        app.writing.entry.input.set_text("繳水電費 1/5 #生活");
        app.focus = crate::app::Focus::Entry;
        shoot(&mut app, &format!("tasks-{theme}"));
        app.writing.entry.input.set_text("");
        app.go_writing_area(WritingArea::Notes);
        wait_for_library(&mut app);
        shoot(&mut app, &format!("notes-{theme}"));
        app.open_path(&root.join("格式總覽.md"));
        app.set_preview_mode(dayleaf_editor::PreviewMode::Preview);
        app.parse_markdown_inline();
        shoot(&mut app, &format!("note-{theme}"));

        app.set_side_list(crate::app::workspace::SidebarFileMode::Tree);
        app.browse_library_folder(root.join("小說"), crate::app::Focus::Editor);
        wait_for_library(&mut app);
        shoot(&mut app, &format!("folder-{theme}"));
        app.set_side_list(crate::app::workspace::SidebarFileMode::Recent);
        show_day(&mut app, 3);
        shoot(&mut app, &format!("empty-day-{theme}"));
        app.open_picker();
        shoot(&mut app, &format!("search-{theme}"));
        app.close_picker();

        crate::app::snapshot::tiny::resize(&mut app, (430.0, 860.0));
        app.apply_fonts().unwrap();
        show_day(&mut app, 0);
        shoot(&mut app, &format!("narrow-today-{theme}"));
        app.go_writing_area(WritingArea::Calendar);
        shoot(&mut app, &format!("narrow-calendar-{theme}"));
        app.go_writing_area(WritingArea::Tasks);
        shoot(&mut app, &format!("narrow-tasks-{theme}"));
        app.go_writing_area(WritingArea::Notes);
        wait_for_library(&mut app);
        shoot(&mut app, &format!("narrow-notes-{theme}"));
    }
}

#[test]
#[ignore = "manual visual screenshot export"]
fn capture_settings_screenshots() {
    crate::set_locale(dayleaf_i18n::Locale::ZhTw);
    let empty = sample_folder("cloud-empty").join("Cloud");
    std::fs::create_dir_all(&empty).unwrap();
    let mut cloud = new_demo_app(&empty, false);
    shoot(&mut cloud, "00-empty");
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        let mut app = new_demo_app(&empty, dark);
        app.open_settings();
        for page in SettingsPage::ALL {
            app.settings_show_page(page);
            shoot(&mut app, &format!("settings-{page:?}-{theme}"));
        }
    }
    cloud.show_cloud_setup();
    paint(&mut cloud);
    shoot(&mut cloud, "00-server");
}

/// The panel to write in, the kinds of blocks of a note, and how a card opens into its page.
#[test]
#[ignore = "manual visual screenshot export"]
fn capture_note_screenshots() {
    crate::set_locale(dayleaf_i18n::Locale::ZhTw);
    let root = build_demo_notebook("note-shots");
    let mut app = new_demo_app(&root, false);
    let today = local_today();

    app.open_capture(Some(CaptureMode::Task));
    app.writing.capture.input = TextField::with_text("確認 Windows 高 DPI 顯示效果", false);
    app.writing.capture.tags = vec!["工作".to_owned()];
    app.writing.capture.day = Some(today);
    paint(&mut app);
    shoot(&mut app, "05-quick-capture");
    app.close_capture();
    app.open_capture(Some(CaptureMode::Note));
    app.writing.capture.input = TextField::with_text("旅行清單", false);
    paint(&mut app);
    shoot(&mut app, "05-quick-capture-note");
    app.close_capture();

    // 5. Note on floating paper sheet + Link Cards + Block Selection Floating Bar
    let note_path = root.join("格式總覽.md");
    let idx = app.editor.open(&note_path);
    app.editor.active = Some(idx);
    app.writing.area_active = false;
    app.set_preview_mode(dayleaf_editor::PreviewMode::Preview);
    app.parse_markdown_inline();
    paint(&mut app);
    shoot(&mut app, "06-note-paper-links");

    // Every kind of callout, one without a text of its own, and a quote beside them.
    let mut callouts = "# 提示\n\n> 引用和提示用同一條線。\n".to_owned();
    for kind in dayleaf_preview::markdown::Alert::ALL {
        callouts += &format!(
            "\n> [!{}]\n> 按住一段就能拖曳。\n> 第二行對齊第一行。\n",
            kind.tag()
        );
    }
    callouts += "\n> [!TIP]\n> - 清單裡的一項\n\n> [!TIP]\n> ";
    std::fs::write(root.join("提示.md"), callouts).unwrap();
    let mut other = new_demo_app(&root, false);
    let idx = other.editor.open(&root.join("提示.md"));
    other.editor.active = Some(idx);
    other.writing.area_active = false;
    other.set_preview_mode(dayleaf_editor::PreviewMode::Preview);
    other.parse_markdown_inline();
    paint(&mut other);
    shoot(&mut other, "06-callouts");
    std::fs::remove_file(root.join("提示.md")).unwrap();

    let mut grid = new_demo_app(&root, false);
    use crate::app::workspace::library::LibraryTarget;
    let (rect,target)=grid.hits.library.iter().find(|(_,target)| matches!(target, LibraryTarget::Card(i) if grid.library.cards[*i].path == note_path)).copied().unwrap();
    grid.pointer.mouse = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
    grid.press_library(target);
    paint(&mut grid);
    assert!(grid.release_library_card());
    let anchor = grid.writing.card_origin.unwrap();
    let mut previous = grid.writing.card_snapshot.take().unwrap();
    for index in 0..=21 {
        use crate::app::workspace::library::{FolderTransition, NavDirection, OutgoingLayer};
        let duration = NavDirection::Enter.duration();
        let clock = crate::app::Clock::stopped(duration, duration * index / 21);
        app.writing.page_motion = Some(FolderTransition::for_page(
            clock,
            NavDirection::Enter,
            Some(anchor),
            OutgoingLayer::Captured(previous),
        ));
        shoot(&mut app, &format!("page-{index:02}"));
        let OutgoingLayer::Captured(shot) = app.writing.page_motion.take().unwrap().outgoing else {
            unreachable!()
        };
        previous = shot;
    }
    app.writing.page_motion = None;
    let doc = app.editor.active().unwrap();
    let source = doc.text().rope().unwrap().to_string();
    let parsed = app.preview.markdown.session.parsed.as_ref().unwrap();
    let units = dayleaf_preview::markdown::blocks::scan_units(&source, parsed);
    if units.len() >= 3 {
        let ranges = vec![units[1].range.clone(), units[2].range.clone()];
        app.preview.markdown.blocks.selection = Some(BlockSelection {
            doc: doc.id,
            revision: doc.revision,
            anchor: ranges[0].clone(),
            ranges,
        });
    }
    paint(&mut app);
    shoot(&mut app, "07-block-selection-bar");
}

#[test]
fn cloud_setup_is_separate_from_local_notes() {
    use crate::app::workspace::library::LibraryTarget;
    use crate::layout::Setting;
    let base = sample_folder("cloud-flow");
    let local = base.join("Local");
    let cloud = base.join("Cloud");
    std::fs::create_dir_all(&local).unwrap();
    let mut app = new_demo_app(&local, false);
    assert_eq!(app.hits.library.len(), 1);
    assert_eq!(app.hits.library[0].1, LibraryTarget::CreateNote);
    let server = app.panels.sidebar.navigation.cloud_server;
    let target = app
        .notebook_sidebar_at(server.x + 10.0, server.y + 12.0)
        .unwrap();
    app.press_notebook_sidebar(target);
    assert_eq!(app.detail_subpage_setting(), Some(Setting::CloudServer));
    let sub = app.settings.sync_subpage_mut().unwrap();
    assert_ne!(sub.workspace_root.as_deref(), Some(local.as_path()));
    sub.workspace_root = Some(cloud.clone());
    sub.draft.remote_url = "notes.example.org".into();
    app.sync_form_save();
    assert!(!cloud.exists());
    app.settings_start_editing(Setting::SyncFormUsername);
    let field = &mut app.settings.editing.as_mut().unwrap().1;
    assert!(!field.is_masked());
    field.set_text("tavric");
    app.settings_commit_field();
    app.settings_start_editing(Setting::SyncFormPassword);
    let field = &mut app.settings.editing.as_mut().unwrap().1;
    assert!(field.is_masked());
    field.set_text("test-password");
    app.settings_commit_field();
    app.sync_form_save();
    let profile = app.sync_profiles.for_folder(&cloud).unwrap();
    assert!(profile.enabled && profile.prefix_or_branch.is_empty());
    assert_eq!(
        profile.remote_url,
        "https://notes.example.org/v1/vaults/default"
    );
    assert!(app.sync_profiles.for_folder(&local).is_none());
    let mut legacy = profile.clone();
    let mut active = profile.clone();
    active.folder = crate::cloud_root().unwrap();
    active.last_synced_unix = Some(1_800_000_000);
    app.sync_profiles.upsert(active.clone());
    assert!(app.cloud_sync_label().is_none());
    let ws = app.editor.workspace.as_mut().unwrap();
    let original = std::mem::replace(&mut ws.root, active.folder);
    assert!(app.cloud_sync_label().unwrap().contains("2027"));
    app.tasks.syncing = true;
    assert_eq!(
        app.cloud_sync_label().unwrap(),
        dayleaf_i18n::t!("cloud-syncing")
    );
    assert!(!app.cloud_retry_available());
    app.tasks.syncing = false;
    app.editor.workspace.as_mut().unwrap().root = original;
    assert!(crate::is_cloud_profile(&legacy));
    legacy.folder = local.clone();
    for channel in dayleaf_config::sync::SyncChannelKind::ALL {
        legacy.channel = channel;
        if channel != dayleaf_config::sync::SyncChannelKind::WebDav {
            assert!(!crate::is_cloud_profile(&legacy));
        }
        app.sync_profiles.upsert(legacy.clone());
        assert!(app.auto_sync_profile().is_none());
    }
}

/// Press the left button in the middle of `r` and draw what comes of it.
fn click(app: &mut App, r: dayleaf_render::Rect) {
    let (x, y) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    assert!(app.writing_mouse_down(winit::event::MouseButton::Left, x, y));
    paint(app);
}

#[test]
fn the_entry_line_keeps_tasks_and_thoughts_where_they_are_written() {
    use crate::app::Focus;
    let root = build_demo_notebook("entry-line");
    let today = local_today();
    let mut app = new_demo_app(&root, false);
    let write = |app: &mut App, text: &str| {
        app.writing.entry.input.set_text(text);
        app.send_entry();
        paint(app);
    };
    let inbox = || std::fs::read_to_string(root.join("待辦.md")).unwrap();

    // On a day, a task is for that day unless its words say another one.
    app.open_day(today, false);
    paint(&mut app);
    let bar = app.writing.entry.hits.bar;
    click(&mut app, bar);
    assert_eq!(app.focus, Focus::Entry);
    write(&mut app, "寫信 #家人");
    assert!(inbox().contains(&format!("寫信 #家人 @{}", today.stamp())));
    assert!(app.writing.notice.is_none(), "it is on screen");
    assert_eq!(app.writing.entry.input.text(), "");
    write(&mut app, "交作業 明天");
    assert!(inbox().contains(&format!("交作業 @{}", today.add_days(1).stamp())));
    assert!(app.writing.notice.is_some(), "it went to another day");

    // The other kind of line is a thought, and goes to the day that is open.
    let past = today.add_days(-3);
    app.open_day(past, false);
    paint(&mut app);
    let kind = app.writing.entry.hits.kind;
    click(&mut app, kind);
    assert!(app.writing.entry.thought);
    write(&mut app, "窗邊的位子");
    assert_eq!(app.writing.index.thoughts_on(past)[0].text, "窗邊的位子");
    click(&mut app, kind);

    // Among all tasks there is no day to go by, but the tag that is shown.
    app.go_writing_area(WritingArea::Tasks);
    app.writing.tasks.tag_filter = Some("家人".to_owned());
    paint(&mut app);
    write(&mut app, "訂蛋糕");
    assert!(inbox().contains("訂蛋糕 #家人\n"));

    // Elsewhere there is no line, and the same key opens the panel.
    app.quick_capture();
    assert!(app.focus == Focus::Entry && !app.writing.capture.open);
    app.go_writing_area(WritingArea::Calendar);
    paint(&mut app);
    app.quick_capture();
    assert!(app.writing.capture.open);
}

#[test]
fn looking_at_a_day_leaves_no_file_behind() {
    let root = build_demo_notebook("empty-days");
    let mut app = new_demo_app(&root, false);
    let day = local_today().add_days(20);
    let path = root.join(day_path(day, DayPart::Diary));
    app.open_day(day, false);
    paint(&mut app);
    assert!(app.editor.active().unwrap().is_unwritten() && !path.exists());
    let id = app.editor.active().unwrap().id;
    app.open_day(day.add_days(1), false);
    paint(&mut app);
    assert!(app.editor.document(id).is_none() && !path.exists());

    // What is written stays, in a file of its own.
    app.open_day(day, false);
    paint(&mut app);
    app.on_ime(winit::event::Ime::Commit("聖誕".into()));
    let id = app.editor.active().unwrap().id;
    app.auto_save(&[id]);
    while app.saving(id) {
        app.poll_saves();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "聖誕");
}

#[test]
fn a_todo_is_ticked_and_rewritten_in_its_row() {
    let root = build_shot_notebook("todo-row");
    let mut app = new_demo_app(&root, false);
    app.go_writing_area(WritingArea::Tasks);
    paint(&mut app);
    let place = |app: &App, text: &str| {
        let rows = &app.writing.tasks.hits.todos;
        let at = rows.rows.iter().position(|(_, t)| t.text == text).unwrap();
        (rows.boxes[at].0, rows.rows[at].0)
    };
    // Ticked, it stays in its place until the page is left.
    let (tick, row) = place(&app, "交作業");
    click(&mut app, tick);
    assert_eq!(place(&app, "交作業").1, row);
    let inbox = || std::fs::read_to_string(root.join("待辦.md")).unwrap();
    assert!(inbox().contains("- [x] 交作業"));

    // Its words are edited as they would be typed.
    let row = place(&app, "整理桌面").1;
    click(&mut app, row);
    let field = &mut app.writing.editing.as_mut().unwrap().1;
    assert_eq!(field.text(), "整理桌面");
    field.set_text("整理書桌 明天 #生活");
    app.commit_inline_task_edit();
    let tomorrow = local_today().add_days(1).stamp();
    assert!(inbox().contains(&format!("- [ ] 整理書桌 #生活 @{tomorrow}")));
}

#[test]
fn capture_panel_starts_notes_of_their_own() {
    use crate::app::workspace::writing::capture::NoteStart;
    let root = build_demo_notebook("capture-notes");
    let mut app = new_demo_app(&root, false);
    let novel = root.join("小說");
    let count = |dir: &std::path::Path| std::fs::read_dir(dir).unwrap().count();
    let press = |app: &mut App, start: NoteStart| {
        let hits = &app.writing.capture.hits;
        let (rect, _) = *hits.note_starts.iter().find(|(_, s)| *s == start).unwrap();
        assert!(app.writing_mouse_down(
            winit::event::MouseButton::Left,
            rect.x + 10.0,
            rect.y + 10.0
        ));
    };

    // Notes go to the folder on screen, or to that of the open note, and the draft stays.
    app.browse_library_folder(novel.clone(), crate::app::Focus::Editor);
    wait_for_library(&mut app);
    paint(&mut app);
    app.open_capture(Some(CaptureMode::Note));
    app.writing.capture.input = TextField::with_text("還沒寫完", false);
    paint(&mut app);
    assert_eq!(app.capture_target_folder(), "小說");
    let before = count(&novel);
    let used = app.writing.capture.templates[1].clone();
    press(&mut app, NoteStart::Template(1));
    assert!(!app.writing.capture.open);
    assert_eq!(count(&novel), before + 1);
    assert_eq!(app.state.capture_draft, "還沒寫完");
    let path = app.editor.active().and_then(|d| d.path.clone()).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), used.content);
    assert_eq!(app.templates()[0].id, used.id);
    assert_eq!(app.capture_target_folder(), "小說");

    // A Typst document is a note like the others.
    app.open_capture(Some(CaptureMode::Note));
    paint(&mut app);
    shoot(&mut app, "05-quick-capture-note");
    press(&mut app, NoteStart::Typst);
    let document = app.editor.active().and_then(|d| d.path.clone()).unwrap();
    assert_eq!(document.file_name().unwrap(), "未命名.typ");
    assert_eq!(app.capture_target_folder(), "小說");
    app.open_path(&path);

    // Only new notes have something to start from.
    paint(&mut app);
    app.open_capture(None);
    paint(&mut app);
    assert!(app.writing.capture.hits.note_starts.is_empty());
    app.close_capture();

    // A page of the calendar belongs to no folder, and neither does a day.
    app.go_writing_area(WritingArea::Calendar);
    assert_eq!(app.capture_target_folder(), "");
    app.open_day(local_today(), false);
    assert_eq!(app.capture_target_folder(), "");

    // They are offered in a narrow window as well.
    app.open_capture(Some(CaptureMode::Note));
    crate::app::snapshot::tiny::resize(&mut app, (460.0, 720.0));
    paint(&mut app);
    let hits = &app.writing.capture.hits;
    assert!(hits.note_starts.len() >= 2);
    assert!(
        hits.note_starts
            .iter()
            .all(|(r, _)| r.right() <= hits.panel.right())
    );
    assert!(hits.note_starts.iter().any(|(_, s)| *s == NoteStart::More));
    shoot(&mut app, "05-quick-capture-narrow");
}

#[test]
fn day_controls_stay_outside_the_editor_and_take_pointer_input() {
    use winit::window::CursorIcon;
    let root = build_demo_notebook("day-controls");
    let lines = (0..100)
        .map(|i| format!("Paragraph {i}\n\n"))
        .collect::<String>();
    std::fs::write(root.join(day_path(local_today(), DayPart::Diary)), lines).unwrap();
    let mut app = new_demo_app(&root, false);
    app.open_day(local_today(), false);
    paint(&mut app);
    app.parse_markdown_inline();
    paint(&mut app);
    let header = app.layout.day_header;
    let header_pixels = |app: &App| {
        let image = app.frame.renderer.as_ref().unwrap().image().unwrap();
        let width = image.width as usize;
        let left = (header.x * 1.5).ceil() as usize;
        let right = (header.right() * 1.5).floor() as usize;
        ((header.y * 1.5).ceil() as usize..(header.bottom() * 1.5).floor() as usize)
            .flat_map(|row| {
                image.pixels[row * width + left..row * width + right]
                    .iter()
                    .copied()
            })
            .collect::<Vec<_>>()
    };
    let before = header_pixels(&app);
    app.preview.markdown.scroll_to(314.0);
    paint(&mut app);
    assert!(app.preview.markdown.scroll() > 300.0);
    assert!(
        before == header_pixels(&app),
        "scrolling changed the fixed header"
    );

    assert!(
        header.h > 0.0
            && header.bottom() <= app.layout.editor.y
            && header.bottom() <= app.layout.text.y
    );
    let hits = &app.writing.day.hits;
    assert_eq!(hits.week_days.len(), 7);
    let mut buttons = vec![hits.prev_week, hits.next_week, hits.week_days[2].0];
    buttons.push(hits.todos.boxes[0].0);
    for r in buttons {
        assert_eq!(
            app.writing_cursor(r.x + 4.0, r.y + 4.0),
            Some(CursorIcon::Pointer)
        );
    }
    let field = app.writing.entry.hits.bar;
    assert_eq!(
        app.writing_cursor(field.right() - 20.0, field.y + 20.0),
        Some(CursorIcon::Text)
    );
    // The diary keeps its own pointer beside them.
    let text = app.layout.editor;
    assert_eq!(app.writing_cursor(text.x + 60.0, text.y + 60.0), None);

    let next = app.writing.day.hits.next_week;
    click(&mut app, next);
    assert_eq!(app.writing.day.week_offset, 1);
    assert_eq!(app.layout.day_header, header);
    let (day_button, day) = app.writing.day.hits.week_days[2];
    click(&mut app, day_button);
    assert_eq!(
        crate::app::workspace::writing::active_diary_day(&app),
        Some(day)
    );
    let back = app.writing.day.hits.back_to_today;
    click(&mut app, back);
    assert_eq!(
        crate::app::workspace::writing::active_diary_day(&app),
        Some(local_today())
    );
    assert_eq!(app.writing.day.hits.back_to_today.w, 0.0);
}

#[test]
fn day_shares_tasks_and_wraps_long_thoughts_without_truncation() {
    let root = build_demo_notebook("day-shared-tasks");
    let today = local_today();
    let diary = day_path(today, DayPart::Diary);
    std::fs::write(root.join(&diary), "- [ ] 只在內文出現\n").unwrap();
    let thought = format!(
        "12:00 {}\n{}看 [連結](https://example.com) 和 https://b.dev。\n",
        "長文".repeat(300),
        "另一行\n".repeat(8)
    );
    std::fs::write(root.join(day_path(today, DayPart::Thoughts)), thought).unwrap();
    let mut app = new_demo_app(&root, false);
    app.open_day(today, false);
    paint(&mut app);
    let hits = &app.writing.day.hits;
    assert!(!hits.todos.rows.is_empty());
    assert!(hits.todos.rows.iter().all(|(_, todo)| todo.note != diary));
    let (rect, todo) = hits.todos.boxes[0].clone();
    click(&mut app, rect);
    let hits = &app.writing.day.hits;
    assert!(
        (hits.todos.rows.iter())
            .any(|(_, t)| t.note == todo.note && t.text == todo.text && t.done != todo.done)
    );
    // Long thoughts wrap and can be scrolled to their end inside the panel.
    let panel = app.layout.day_panel;
    assert!(app.writing.day.panel_max_scroll > 100.0);
    assert!(app.writing_scroll(panel.x + 20.0, panel.y + 40.0, -10_000.0));
    paint(&mut app);
    let hits = &app.writing.day.hits;
    assert!(hits.thoughts[0].0.bottom() < app.writing.entry.hits.bar.y);
    assert_eq!(hits.links[0].1, "https://example.com");
    assert_eq!(hits.links[1].1, "https://b.dev");
    assert!(hits.links[0].0.right() < hits.links[1].0.x);
}

#[test]
fn recently_deleted_menu_restores_a_note_in_place() {
    use crate::app::input::context_menu::MenuCommand;
    let root = build_demo_notebook("trash-menu");
    let mut app = new_demo_app(&root, false);
    let note = root.join("會議記錄.md");
    let text = std::fs::read_to_string(&note).unwrap();
    // The setting for other folders must not make library notes unrecoverable.
    app.config.trash_destination = Some(dayleaf_config::TrashDestination::Permanent);
    app.ask_delete(&note);
    assert!(!note.exists());
    app.open_notebook_workspaces((40.0, 40.0));
    app.run_menu_command(MenuCommand::RecentlyDeleted);
    assert!(
        app.menu_label(MenuCommand::DeletedItem(0))
            .title
            .contains("會議記錄")
    );
    app.run_menu_command(MenuCommand::DeletedItem(0));
    app.run_menu_command(MenuCommand::RestoreDeleted);
    assert_eq!(std::fs::read_to_string(&note).unwrap(), text);
    assert!(
        dayleaf_config::sync::trash::items(&root)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_note_in_two_versions_asks_which_one_to_keep() {
    use crate::app::VersionAction;
    use dayleaf_config::sync::trash;

    let press = |app: &mut App, action: VersionAction| {
        paint(app);
        let (_, buttons) = app.hits.versions_card.clone().expect("the card is shown");
        let rect = buttons.iter().find(|(_, a)| *a == action).unwrap().0;
        app.on_mouse_move(rect.x + 4.0, rect.y + 4.0);
        app.on_mouse_down(MouseButton::Left);
        app.on_mouse_up(MouseButton::Left);
        while app
            .editor
            .documents
            .iter()
            .any(dayleaf_editor::Document::is_pending)
        {
            app.poll_loads();
        }
        paint(app);
    };
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    // Action, whether the second version is on screen, the note afterwards, and what is deleted.
    let cases = [
        (VersionAction::KeepThis, false, "mine", Some("theirs")),
        (VersionAction::UseOther, false, "theirs", Some("mine")),
        (VersionAction::KeepThis, true, "theirs", Some("mine")),
        (VersionAction::UseOther, true, "mine", Some("theirs")),
        (VersionAction::KeepBoth, false, "mine", None),
        (VersionAction::KeepBoth, true, "mine", None),
    ];
    for (i, (action, on_copy, kept, deleted)) in cases.into_iter().enumerate() {
        let root = build_demo_notebook(&format!("versions-{i}"));
        let note = root.join("會議.md");
        let copy = root.join("會議.sync-conflict-1700000000.md");
        std::fs::write(&note, "mine").unwrap();
        std::fs::write(&copy, "theirs").unwrap();
        let mut app = new_demo_app(&root, false);
        app.open_path(&root.join("會議記錄.md"));
        paint(&mut app);
        assert!(app.hits.versions_card.is_none(), "another note");

        app.open_path(if on_copy { &copy } else { &note });
        if i == 0 {
            shoot(&mut app, "versions-card");
            press(&mut app, VersionAction::Compare);
            let diff = app.editor.active().unwrap().diff.as_deref().unwrap();
            assert_eq!(diff.old.text.to_string(), "mine");
            assert_eq!(diff.new.text.to_string(), "theirs");
            app.open_path(&note);
        }
        press(&mut app, action);
        assert!(app.hits.versions_card.is_none(), "case {i}");
        assert_eq!(read(&note), kept, "case {i}");
        assert!(!copy.exists());
        let shown = app.editor.active().unwrap();
        let text = shown.text_range(0, usize::MAX).unwrap();
        match deleted {
            Some(old) => {
                assert_eq!((shown.path.as_deref(), text.as_str()), (Some(&*note), kept));
                let items = trash::items(&root).unwrap();
                assert_eq!(items.len(), 1);
                items[0].finish(&root, false).unwrap();
                assert_eq!(read(&root.join(&items[0].relative)), old);
            }
            None => {
                assert_eq!(read(&root.join("會議 2.md")), "theirs");
                assert_eq!(text, if on_copy { "theirs" } else { "mine" });
            }
        }
    }
}

#[test]
fn typst_documents_are_cards_without_markup() {
    use crate::app::workspace::library::{CardContent, PreviewLine};
    let root = build_demo_notebook("typst-cards");
    let text = "#set page(paper: \"a5\")\n= 山上的一天 <day>\n\n清晨出發，沿著*溪谷*往上走，#link(\"https://a.b\")[詳情]在這裡。\n\n- 登山口到瀑布\n- 瀑布到山頂\n\n$ v = s / t $\n";
    std::fs::write(root.join("山上的一天.typ"), text).unwrap();
    let mut app = new_demo_app(&root, false);
    app.browse_library_folder(root.clone(), crate::app::Focus::Editor);
    wait_for_library(&mut app);
    paint(&mut app);
    let card = app.library.cards.iter().find(|c| c.name == "山上的一天");
    let CardContent::Note(lines) = &card.unwrap().content else {
        panic!("not a note");
    };
    let line = |s: &str| s.to_owned();
    assert_eq!(
        lines[..],
        [
            PreviewLine::Heading(line("山上的一天")),
            PreviewLine::Text(line("清晨出發，沿著溪谷往上走，詳情在這裡。")),
            PreviewLine::List(line("登山口到瀑布")),
            PreviewLine::List(line("瀑布到山頂")),
            PreviewLine::Code(line("v = s / t")),
        ]
    );
    shoot(&mut app, "typst-card");

    let index = crate::app::workspace::note_search::index_notes(&root);
    assert!(index.notes.iter().any(|note| note.title == "山上的一天"));
}
