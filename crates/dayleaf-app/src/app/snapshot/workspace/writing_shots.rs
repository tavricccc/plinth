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
        .unwrap_or(Hue::Blue)
}

pub(super) fn new_demo_app(root: &Path, dark: bool) -> App {
    let mut app = blank_app(dark);
    app.panels.sidebar.legacy_chrome = false;
    app.config.ui_animations = Some(false);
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

#[test]
#[ignore = "manual visual screenshot export"]
fn capture_redesign_screenshots() {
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
    let root = build_demo_notebook("redesign-shots");

    // 1. Home (Light)
    let mut app = new_demo_app(&root, false);
    shoot(&mut app, "01-home-light");

    // 2. Calendar (Light)
    app.go_writing_area(WritingArea::Calendar);
    paint(&mut app);
    shoot(&mut app, "02-calendar-light");

    // 3. Tasks (Light)
    app.go_writing_area(WritingArea::Tasks);
    paint(&mut app);
    let plus = app.writing.area_bar_hits.plus;
    assert!(plus.w > 0.0);
    shoot(&mut app, "03-tasks-light");

    // 4. Day View + Floating Quick Capture overlay
    let today = local_today();
    app.open_day(today, DayPart::Diary, false);
    app.parse_markdown_inline();
    paint(&mut app);
    shoot(&mut app, "04-day-diary");
    app.open_day(today, DayPart::Thoughts, false);
    paint(&mut app);
    shoot(&mut app, "04-day-thoughts");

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

    // 6. Dark mode Home
    let mut dark_app = new_demo_app(&root, true);
    shoot(&mut dark_app, "08-home-dark");
    let idx = dark_app.editor.open(&note_path);
    dark_app.editor.active = Some(idx);
    dark_app.writing.area_active = false;
    dark_app.set_preview_mode(dayleaf_editor::PreviewMode::Preview);
    dark_app.parse_markdown_inline();
    shoot(&mut dark_app, "09-note-dark");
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
    assert_eq!(app.writing.area_bar_hits.plus.w, 0.0);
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

#[test]
fn writing_capture_button_tracks_the_active_area() {
    let root = build_demo_notebook("capture-button");
    let mut app = new_demo_app(&root, false);
    for area in [WritingArea::Home, WritingArea::Calendar, WritingArea::Tasks] {
        app.go_writing_area(area);
        paint(&mut app);
        let rect = app.writing.area_bar_hits.plus;
        assert!(rect.w > 0.0 && rect.right() < app.layout.editor.right());
        assert!(app.writing_mouse_down(
            winit::event::MouseButton::Left,
            rect.x + 24.0,
            rect.y + 24.0
        ));
        assert!(app.writing.capture.open);
        assert_eq!(
            app.writing.capture.mode == CaptureMode::Task,
            area == WritingArea::Tasks
        );
        paint(&mut app);
        assert_eq!(app.writing.area_bar_hits.plus.w, 0.0);
        app.close_capture();
    }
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
    assert!(app.writing.area_bar_hits.plus.w > 0.0);
    app.open_capture(None);
    paint(&mut app);
    assert!(app.writing.capture.hits.note_starts.is_empty());
    app.close_capture();

    // A page of the calendar belongs to no folder, and neither does a day.
    app.go_writing_area(WritingArea::Calendar);
    assert_eq!(app.capture_target_folder(), "");
    app.open_day(local_today(), DayPart::Diary, false);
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
    use winit::{event::MouseButton, window::CursorIcon};
    let root = build_demo_notebook("day-controls");
    let lines = (0..100)
        .map(|i| format!("Paragraph {i}\n\n"))
        .collect::<String>();
    std::fs::write(root.join(day_path(local_today(), DayPart::Diary)), lines).unwrap();
    let mut app = new_demo_app(&root, false);
    app.open_day(local_today(), DayPart::Diary, false);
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
    for r in [
        hits.prev_week,
        hits.next_week,
        hits.week_days[2].0,
        hits.day_picker_btn,
        hits.part_diary,
        hits.part_thoughts,
    ] {
        assert_eq!(
            app.writing_cursor(r.x + 4.0, r.y + 4.0),
            Some(CursorIcon::Pointer)
        );
    }
    let click = |app: &mut App, r: dayleaf_render::Rect| {
        assert!(app.writing_mouse_down(MouseButton::Left, r.x + 4.0, r.y + 4.0));
        paint(app);
        assert_eq!(app.layout.day_header, header);
    };
    let next = hits.next_week;
    click(&mut app, next);
    assert_eq!(app.writing.day.week_offset, 1);
    let switch = app.writing.day.hits.part_thoughts;
    click(&mut app, switch);
    assert_eq!(app.writing.day.hits.part_thoughts, switch);
    assert_eq!(
        app.writing_cursor(header.x + 5.0, header.bottom() + 12.0),
        Some(CursorIcon::Default)
    );
    let diary = app.writing.day.hits.part_diary;
    click(&mut app, diary);
    assert_eq!(
        app.writing_cursor(header.x + 5.0, header.bottom() + 12.0),
        None
    );
}

#[test]
fn day_shares_tasks_and_wraps_long_thoughts_without_truncation() {
    use winit::event::MouseButton;
    let root = build_demo_notebook("day-shared-tasks");
    let today = local_today();
    let diary = day_path(today, DayPart::Diary);
    std::fs::write(root.join(&diary), "- [ ] 只在內文出現\n").unwrap();
    let thought = format!(
        "12:00 {}\n{}看 [連結](https://example.com) 和 https://b.dev。\n",
        "長文".repeat(90),
        "另一行\n".repeat(8)
    );
    std::fs::write(root.join(day_path(today, DayPart::Thoughts)), thought).unwrap();
    let mut app = new_demo_app(&root, false);
    app.open_day(today, DayPart::Diary, false);
    paint(&mut app);
    let header = app.layout.day_header;
    let hits = &app.writing.day.hits;
    assert!(!hits.todo_rows.is_empty());
    assert!(hits.todo_rows.iter().all(|(_, todo)| todo.note != diary));
    let (rect, todo) = hits.todo_boxes[0].clone();
    assert!(app.writing_mouse_down(MouseButton::Left, rect.x + 14.0, rect.y + 14.0));
    paint(&mut app);
    let switch = app.writing.day.hits.part_thoughts;
    assert!(app.writing_mouse_down(MouseButton::Left, switch.x + 4.0, switch.y + 4.0));
    paint(&mut app);
    assert_eq!(app.layout.day_header, header);
    let hits = &app.writing.day.hits;
    assert!(
        hits.todo_rows
            .iter()
            .any(|(_, t)| t.note == todo.note && t.text == todo.text && t.done != todo.done)
    );
    assert!(hits.thoughts[0].0.h > 10.0 * 22.0);
    assert_eq!(hits.links[0].1, "https://example.com");
    assert_eq!(hits.links[1].1, "https://b.dev");
    assert!(hits.links[0].0.right() < hits.links[1].0.x);
    app.open_day(today.add_days(10), DayPart::Diary, false);
    paint(&mut app);
    assert_eq!(
        app.layout.day_header.h,
        crate::app::workspace::writing::DAY_HEADER_H
    );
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
