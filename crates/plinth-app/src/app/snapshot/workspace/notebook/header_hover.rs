//! While the header tools show and hide, a click at the original spot and a click that follows the
//! button both do what the pointer first aimed at.

use super::*;
use plinth_config::TabStyle;

fn hover(app: &mut App, x: f32, y: f32) {
    app.on_mouse_move(x, y);
    // An off-screen window has no animation clock. One more frame lets the new hit rectangles
    // decide what shows.
    for _ in 0..2 {
        app.track_modules();
        paint_once(app);
    }
}

fn follow_and_click(app: &mut App, target: Hover, locate: impl Fn(&App) -> Rect) {
    let mut tried = Vec::new();
    for _ in 0..3 {
        let r = locate(app);
        assert!(
            r.w > 0.0 && r.h > 0.0,
            "{target:?} disappeared after {tried:?}"
        );
        let point = (r.x + r.w * 0.5, r.y + r.h * 0.5);
        assert_eq!(app.hover_at(point.0, point.1), target);
        assert!(
            !tried.contains(&point),
            "{target:?} cycled: {tried:?} -> {point:?}"
        );
        tried.push(point);
        hover(app, point.0, point.1);
        if app.pointer.hover == target {
            click(app, point);
            return;
        }
    }
    panic!("{target:?} never settled at {tried:?}");
}

fn expanded_history(name: &str) -> App {
    let (mut app, root) = note_app(name);
    app.open_path(&root.join("薄荷.md"));
    app.set_sidebar(false);
    hover(&mut app, 420.0, 200.0);
    let left = app.layout.sidebar_button.x;
    hover(&mut app, left + 8.0, 20.0);
    let forward = app.hits.workspace_history[1];
    hover(&mut app, forward.x + forward.w * 0.5, 20.0);
    assert_eq!(app.pointer.hover, Hover::WorkspaceHistory(true));

    app
}

#[test]
fn new_tab_remains_reachable_when_history_buttons_retract() {
    let mut app = expanded_history("header-hover-follow");
    follow_and_click(&mut app, Hover::NewTab, |app| app.tabs.new_tab);
    assert_eq!(app.editor.tab_count(), 2);
}

fn overflowing_tabs(style: TabStyle) -> App {
    let mut app = blank_app(false);
    app.panels.sidebar.legacy_chrome = false;
    app.config.ui_tab_style = Some(style);
    app.set_sidebar(false);
    for i in 0..12 {
        app.editor
            .new_empty_tab(&format!("Document-upload-and-review-{i}"));
    }
    hover(&mut app, 420.0, 200.0);
    assert!(app.tabs.list.is_some());
    app
}

fn clipped_tab(style: TabStyle) -> App {
    let mut app = overflowing_tabs(style);
    app.activate_tab(0);
    paint_once(&mut app);
    // Scroll until only the close button of the second tab and a little to its left remain.
    let second = app.hits.tabs.iter().find(|h| h.index == 1).unwrap();
    app.tabs.scroll += second.close.x - app.tabs.view.x - 12.0;
    paint_once(&mut app);
    assert_eq!(app.layout.sidebar_button.w, 0.0);
    app
}

fn clipped_tab_body(app: &App) -> Rect {
    let hit = app.hits.tabs.iter().find(|h| h.index == 1).unwrap();
    let mut visible = hit.tab.intersect(app.tabs.view);
    visible.w = hit.close.x - 2.0 - visible.x;
    visible
}

#[test]
fn clipped_tab_remains_reachable_after_sidebar_reveal() {
    for style in [TabStyle::Joined, TabStyle::Pill] {
        let mut app = clipped_tab(style);
        follow_and_click(&mut app, Hover::Tab(1, false), clipped_tab_body);
        assert_eq!(app.editor.active, Some(1));
        assert!(app.layout.sidebar_button.w > 0.0);
        hover(&mut app, 420.0, 200.0);
        assert_eq!(app.layout.sidebar_button.w, 0.0);
    }
}

fn mid_transition(app: &mut App, rect: Rect, target: Hover, ms: u64) -> (f32, f32) {
    let point = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
    assert_eq!(app.hover_at(point.0, point.1), target);
    app.motion.module_fx.test_elapsed = Some(std::time::Duration::from_millis(ms));
    hover(app, point.0, point.1);
    point
}

#[test]
fn stationary_click_creates_tab_during_history_retraction() {
    let mut app = expanded_history("header-hover-still");
    let plus = app.tabs.new_tab;
    let point = mid_transition(&mut app, plus, Hover::NewTab, 132);
    assert!(app.motion.module_fx.closed_header_tools.moving());
    assert!(!app.tabs.new_tab.contains(point.0, point.1));
    assert!(app.shell_hovered(app.tabs.new_tab, app.layout.top_bar));
    click(&mut app, point);
    assert_eq!(app.editor.tab_count(), 2);
}

#[test]
fn stationary_click_selects_clipped_tab_during_sidebar_reveal() {
    for style in [TabStyle::Joined, TabStyle::Pill] {
        let mut app = clipped_tab(style);
        let tab = clipped_tab_body(&app);
        let point = mid_transition(&mut app, tab, Hover::Tab(1, false), 110);
        assert!(app.motion.module_fx.closed_header_tools.moving());
        assert!(app.layout.sidebar_button.contains(point.0, point.1));
        assert!(!app.shell_hovered(app.layout.sidebar_button, app.layout.window));
        assert!(app.shell_hovered(clipped_tab_body(&app), app.tabs.view));
        click(&mut app, point);
        assert_eq!(app.editor.active, Some(1));
        assert!(!app.sidebar_open());
    }
}

#[test]
fn following_a_tab_during_reveal_then_clicking_the_sidebar_uses_current_hits() {
    let mut app = clipped_tab(TabStyle::Pill);
    let tab = clipped_tab_body(&app);
    let point = mid_transition(&mut app, tab, Hover::Tab(1, false), 110);
    let shifted = clipped_tab_body(&app);
    click(&mut app, (shifted.x + shifted.w * 0.5, point.1));
    assert_eq!(app.editor.active, Some(1));
    assert!(!app.sidebar_open());
    click(&mut app, point);
    assert!(app.sidebar_open());
}

#[test]
fn crossing_the_gap_before_new_tab_still_preserves_the_click() {
    let mut app = expanded_history("header-hover-gap");
    let plus = app.tabs.new_tab;
    let point = (plus.x + plus.w * 0.5, plus.y + plus.h * 0.5);
    app.motion.module_fx.test_elapsed = Some(std::time::Duration::from_millis(132));
    // The pointer leaves the hot zone before it reaches the plus, which has not moved yet.
    app.on_mouse_move(plus.x - 6.0, point.1);
    assert!(app.motion.module_fx.closed_header_tools.moving());
    assert_eq!(app.hover_at(point.0, point.1), Hover::NewTab);
    hover(&mut app, point.0, point.1);
    assert!(!app.tabs.new_tab.contains(point.0, point.1));
    click(&mut app, (point.0 + 1.0, point.1));
    assert_eq!(app.editor.tab_count(), 2);
}
