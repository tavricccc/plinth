//! Keys and presses on the pages of the writing area and in the capture panel.

use winit::event::Ime;
use winit::keyboard::{Key, KeyLocation, NamedKey, NativeKeyCode, PhysicalKey};

use super::writing_shots::{build_demo_notebook, new_demo_app};
use super::*;
use crate::app::Focus;
use crate::app::input::keyboard::KeyPress;
use crate::app::workspace::writing::capture::{CaptureChoice, CaptureMode};
use crate::app::workspace::writing::{WritingArea, local_today};

fn key(app: &mut App, logical_key: Key) {
    let text = match &logical_key {
        Key::Character(text) => Some(text.to_string()),
        _ => None,
    };
    let base = text.clone().unwrap_or_default();
    app.on_key_press(
        &KeyPress {
            state: winit::event::ElementState::Pressed,
            logical_key,
            physical_key: PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
            location: KeyLocation::Standard,
            text,
            repeat: false,
        },
        &base,
    );
    paint(app);
}

fn named(app: &mut App, name: NamedKey) {
    key(app, Key::Named(name));
}

fn note_behind(name: &str, area: WritingArea) -> (App, PathBuf) {
    let root = build_demo_notebook(name);
    let mut app = new_demo_app(&root, false);
    app.open_path(&root.join("會議記錄.md"));
    paint(&mut app);
    app.go_writing_area(area);
    app.focus = Focus::Editor;
    paint(&mut app);
    (app, root)
}

#[test]
fn typing_on_calendar_and_tasks_leaves_the_note_behind_them_alone() {
    for area in [WritingArea::Calendar, WritingArea::Tasks] {
        let (mut app, _root) = note_behind("area-typing", area);
        assert!(app.area_page_shown());
        key(&mut app, Key::Character("x".into()));
        named(&mut app, NamedKey::Enter);
        named(&mut app, NamedKey::Backspace);
        app.on_ime(Ime::Commit("字".into()));
        app.run_action(crate::keymap::Action::DeleteLine);
        app.run_action(crate::keymap::Action::Find);
        assert!(!app.editor.active().unwrap().is_dirty());
        assert!(!app.bars.find.open);
        assert!(app.area_page_shown());
    }
}

#[test]
fn opening_a_note_leaves_calendar_and_tasks() {
    for area in [WritingArea::Calendar, WritingArea::Tasks] {
        let (mut app, root) = note_behind("area-open", area);
        app.open_path(&root.join("會議記錄.md"));
        assert!(!app.area_page_shown());

        app.go_writing_area(area);
        app.open_path(&root.join("格式總覽.md"));
        assert!(!app.area_page_shown());

        app.go_writing_area(area);
        app.browse_library_folder(root.join("小說"), Focus::Editor);
        assert!(!app.area_page_shown());
    }
}

#[test]
fn capture_takes_lines_and_input_method_text_and_closes_from_the_inside_out() {
    let root = build_demo_notebook("capture-keys");
    let mut app = new_demo_app(&root, false);
    app.open_capture(Some(CaptureMode::Thoughts));
    app.on_ime(Ime::Commit("第一行".into()));
    assert_eq!(app.state.capture_draft, "第一行");
    app.send_capture(true);

    // A line break still goes in after something was sent.
    app.on_ime(Ime::Commit("甲".into()));
    app.pointer.modifiers = winit::keyboard::ModifiersState::SHIFT;
    named(&mut app, NamedKey::Enter);
    app.pointer.modifiers = Default::default();
    app.on_ime(Ime::Commit("乙".into()));
    assert_eq!(app.writing.capture.input.text(), "甲\n乙");

    app.set_capture_mode(CaptureMode::Task);
    app.writing.capture.choosing = Some(CaptureChoice::Day);
    app.open_capture_day_picker();
    paint(&mut app);
    named(&mut app, NamedKey::Escape);
    assert!(app.writing.capture.open && app.writing.capture.day_picker.is_none());
    while app.writing.capture.choosing.is_some() {
        named(&mut app, NamedKey::Escape);
    }
    assert!(app.writing.capture.open);
    named(&mut app, NamedKey::Escape);
    assert!(!app.writing.capture.open);
    assert_eq!(app.state.capture_draft, "甲\n乙");
}

#[test]
fn editing_a_todo_in_place_survives_leaving_the_page() {
    let root = build_demo_notebook("todo-inline");
    let mut app = new_demo_app(&root, false);
    app.go_writing_area(WritingArea::Tasks);
    paint(&mut app);
    let (row, todo) = app.writing.tasks.hits.todos.rows[0].clone();
    assert!(app.writing_mouse_down(MouseButton::Left, row.x + 120.0, row.y + 15.0));
    app.edit_field(|field| {
        field.select_all();
        field.insert("改過的待辦")
    });
    app.go_writing_area(WritingArea::Calendar);
    let text = std::fs::read_to_string(root.join(&todo.note)).unwrap();
    assert!(text.contains("改過的待辦") && !text.contains(&todo.source));
}

#[test]
fn several_cursors_and_bookmarks_belong_to_the_source() {
    use crate::app::snapshot::editor::navigation::press;
    use crate::keymap::KeyCode;
    use dayleaf_editor::PreviewMode;
    let root = build_demo_notebook("cursor-modes");
    let mut app = new_demo_app(&root, false);
    let day = local_today();

    // On a day page shown as a note, the key goes to the line to write in and back.
    app.open_day(day, false);
    paint(&mut app);
    app.set_preview_mode(PreviewMode::Preview);
    app.focus = Focus::Editor;
    assert!(press(&mut app, &["ctrl", "alt"], KeyCode::Down));
    assert_eq!(app.focus, Focus::Entry);
    assert!(press(&mut app, &["ctrl", "alt"], KeyCode::Up));
    assert_eq!(app.focus, Focus::Editor);
    assert!(!app.editor.active().unwrap().has_cursors());

    app.open_path(&root.join("格式總覽.md"));
    app.focus = Focus::Editor;
    app.set_preview_mode(PreviewMode::Source);
    paint(&mut app);
    assert!(press(&mut app, &["ctrl", "alt"], KeyCode::Down));
    assert!(app.editor.active().unwrap().has_cursors());
    assert!(press(&mut app, &["ctrl"], KeyCode::F(2)));
    assert_eq!(app.editor.active().unwrap().bookmarks().lines().len(), 1);

    // The rendered note draws one cursor, so the others do not stay behind unseen.
    app.set_preview_mode(PreviewMode::Preview);
    assert!(!app.editor.active().unwrap().has_cursors());
    assert!(!app.action_available(crate::keymap::Action::AddNextOccurrence));
}
