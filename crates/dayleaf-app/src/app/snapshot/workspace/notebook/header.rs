use super::*;

#[test]
fn in_document_outline_toggles_and_collapses_overlay_on_outside_click() {
    use crate::app::OutlineTarget;

    let (mut app, root) = note_app("in-doc-toc");
    let doc_path = root.join("toc-demo.md");
    std::fs::write(
        &doc_path,
        "# Top Heading\n\nBody paragraph.\n\n## Sub Section\n",
    )
    .unwrap();
    app.open_path(&doc_path);
    app.panels.outline.open = false;
    paint(&mut app);

    assert!(app.in_document_outline());
    let toggle = app.layout.doc_outline_toggle;
    assert!(toggle.w > 0.0 && app.layout.outline.w == 0.0);

    // 1. Wide window: clicking the toggle opens side-by-side TOC, jumps to heading, and closes.
    press(&mut app, toggle);
    for _ in 0..40 {
        paint(&mut app);
        if app.panels.outline.items.len() >= 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.panels.outline.open && !app.layout.outline_overlay);
    assert!(app.layout.outline.w > 0.0 && app.layout.outline.x >= app.layout.editor.right());

    let hit_rect = |app: &App, target: OutlineTarget| -> Rect {
        app.hits
            .outline
            .iter()
            .find(|(_, t)| *t == target)
            .unwrap_or_else(|| panic!("missing outline hit target {target:?}"))
            .0
    };
    let row1 = hit_rect(&app, OutlineTarget::Row(1));
    press(&mut app, row1);
    for _ in 0..3 {
        app.wait_for_markdown();
        paint(&mut app);
    }
    let doc = app.editor.active().unwrap();
    assert!(doc.text().pos_to_line_col(doc.selection.head).0 > 0);

    let close_rect = hit_rect(&app, OutlineTarget::Close);
    press(&mut app, close_rect);
    app.panels.outline.motion = None;
    paint(&mut app);
    assert!(!app.panels.outline.open && app.layout.outline.w == 0.0);

    // 2. Narrow window: outline floats as an overlay and dismisses when clicking outside on the canvas.
    app.frame.renderer =
        Some(Renderer::offscreen(800.0, 700.0, SCALE, app.palette.frame_bg, None, None).unwrap());
    app.relayout();
    paint(&mut app);
    let narrow_toggle = app.layout.doc_outline_toggle;
    let editor_before = (app.layout.editor.x, app.layout.editor.w);
    press(&mut app, narrow_toggle);
    paint(&mut app);
    assert!(app.panels.outline.open && app.layout.outline_overlay);
    assert_eq!((app.layout.editor.x, app.layout.editor.w), editor_before);

    let outside = Rect::new(
        app.layout.outline.x - 44.0,
        app.layout.editor.y + 80.0,
        20.0,
        20.0,
    );
    press(&mut app, outside);
    paint(&mut app);
    assert!(!app.panels.outline.open && app.layout.outline.w == 0.0);

    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn writing_card_and_header_behavior() {
    let (mut app, root) = note_app("writing-card-behavior");
    let mint = root.join("薄荷.md");
    let tea = root.join("Recipes/茶.md");
    paint(&mut app);

    // The search field is over the four places; the library and the settings stand at the bottom.
    let nav = &app.panels.sidebar.navigation;
    assert_eq!(nav.files_tab, Rect::default());
    assert!(nav.folder_menu.w > 0.0);
    assert!(nav.search.bottom() < nav.areas[0].0.y);
    assert!(nav.folder_menu.y > nav.areas.last().unwrap().0.bottom());
    assert!(nav.settings.y > nav.areas.last().unwrap().0.bottom());
    let search = nav.search;
    press(&mut app, search);
    assert!(app.overlays.picker.open);
    let _ = app.run_action(crate::keymap::Action::QuickOpen);
    assert!(!app.overlays.picker.open);

    // Closing sidebar in single-file mode expands the card and reveals top-left tools only on top-left hover.
    app.open_path(&mint);
    paint(&mut app);
    app.set_sidebar(false);
    app.panels.sidebar.motion = None;
    app.pointer.cursor_inside = false;
    app.relayout();
    paint(&mut app);
    assert_eq!(app.layout.card.y, 0.0);
    assert_eq!(app.layout.sidebar_button.w, 0.0);

    app.pointer.cursor_inside = true;
    app.on_mouse_move(420.0, 18.0);
    app.relayout();
    paint(&mut app);
    assert_eq!(app.layout.sidebar_button.w, 0.0);

    let sb_x = app.layout.sidebar_button.x;
    app.on_mouse_move(sb_x + 12.0, 18.0);
    app.relayout();
    paint(&mut app);
    assert_eq!(app.layout.sidebar_button.w, crate::theme::SIDEBAR_TRIGGER_W);
    assert!(app.hits.workspace_history[0].w > 0.0);

    // Back beside the sidebar the page is a card again; another open note changes nothing above it.
    app.set_sidebar(true);
    app.panels.sidebar.motion = None;
    app.on_mouse_move(420.0, 200.0);
    app.track_modules();
    app.relayout();
    paint(&mut app);
    assert_eq!(app.layout.card.y, crate::theme::CARD_MARGIN);
    assert_eq!(app.layout.card_radius, crate::theme::RADIUS_ISLAND);
    let before = (app.layout.top_bar, app.layout.head, app.layout.editor);
    app.open_path(&tea);
    paint(&mut app);
    assert_eq!(app.editor.documents.len(), 2);
    assert_eq!(
        (app.layout.top_bar, app.layout.head, app.layout.editor),
        before
    );
    // The outline button shares the row of the note's name and never covers it.
    let toggle = app.layout.doc_outline_toggle;
    assert_eq!(toggle.y, app.layout.doc_actions.y);
    assert!(toggle.right() <= app.layout.doc_actions.x);
    assert!(app.layout.head.right() <= toggle.x);

    app.set_sidebar(false);
    app.panels.sidebar.motion = None;
    let sb_x = app.layout.sidebar_button.x;
    app.on_mouse_move(sb_x + 6.0, 18.0);
    app.track_modules();
    app.relayout();
    paint(&mut app);
    assert_eq!(app.layout.sidebar_button.w, crate::theme::SIDEBAR_TRIGGER_W);

    // Moving cursor away from sidebar_button retracts immediately even if hover was previously Hover::SidebarButton.
    app.set_hover(Hover::SidebarButton);
    app.on_mouse_move(420.0, 200.0);
    assert_eq!(app.layout.sidebar_button.w, 0.0);
    paint(&mut app);
    assert_eq!(app.layout.sidebar_button.w, 0.0);

    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn writing_sidebar_pins_and_workspace_switcher_management() {
    use crate::app::input::context_menu::{MenuCommand, MenuIcon, MenuTarget, PopupRow};
    use crate::app::workspace::notebook::SidebarSection;

    let (mut app, root) = note_app("writing-sidebar-pins");
    let parent = root.parent().unwrap();
    let mint = root.join("薄荷.md");
    let recipes = root.join("Recipes");
    let tea = recipes.join("茶.md");
    let alpha_dir = parent.join("AlphaVault");
    let beta_dir = parent.join("BetaVault");
    let keep_file = beta_dir.join("keep.md");
    std::fs::create_dir_all(&alpha_dir).unwrap();
    std::fs::create_dir_all(&beta_dir).unwrap();
    std::fs::write(&keep_file, "# Keep\n").unwrap();

    app.set_note_pinned(&recipes, true);
    app.set_note_pinned(&mint, true);
    app.open_path(&tea);
    app.state.notebook_workspaces.push(alpha_dir.clone());
    app.state.notebook_workspaces.push(beta_dir.clone());
    paint(&mut app);

    // Pinned folder & note click selection / opening and collapsible section headers.
    let sections = &app.panels.sidebar.navigation.sections;
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].1, SidebarSection::Pinned);
    assert_eq!(app.panels.sidebar.navigation.pinned_items.len(), 2);
    let folder_row = app.panels.sidebar.navigation.pinned_items[0].0;
    press(&mut app, folder_row);
    paint(&mut app);
    assert_eq!(
        app.editor
            .workspace
            .as_ref()
            .and_then(|ws| ws.selected_entry())
            .map(|e| e.path.as_path()),
        Some(recipes.as_path())
    );
    let note_row = app.panels.sidebar.navigation.pinned_items[1].0;
    press(&mut app, note_row);
    paint(&mut app);
    assert_eq!(
        app.editor.active().and_then(|d| d.path.as_ref()),
        Some(&mint)
    );

    let pinned_head = app.panels.sidebar.navigation.sections[0].0;
    press(&mut app, pinned_head);
    paint(&mut app);
    assert!(app.panels.sidebar.navigation.pinned_items.is_empty());
    press(&mut app, pinned_head);
    paint(&mut app);
    assert_eq!(app.panels.sidebar.navigation.pinned_items.len(), 2);

    // Switcher right-click: active row disables Hide from List; pinning inactive sorts first; hiding leaves files intact.
    let trigger = app.panels.sidebar.navigation.folder_menu;
    press(&mut app, trigger);
    paint(&mut app);
    let row0 = app
        .overlays
        .context_menu
        .as_ref()
        .unwrap()
        .popup
        .as_ref()
        .unwrap()
        .levels[0]
        .row_rects[0];
    right_click(&mut app, (row0.x + row0.w * 0.5, row0.y + row0.h * 0.5));
    assert!(
        menu_commands(&app)
            .into_iter()
            .any(|(c, enabled)| c == MenuCommand::WorkspaceHideFromList && !enabled)
    );
    app.dismiss_popup();

    press(&mut app, trigger);
    paint(&mut app);
    let row2 = app
        .overlays
        .context_menu
        .as_ref()
        .unwrap()
        .popup
        .as_ref()
        .unwrap()
        .levels[0]
        .row_rects[2];
    right_click(&mut app, (row2.x + row2.w * 0.5, row2.y + row2.h * 0.5));
    app.run_menu_command(MenuCommand::WorkspacePinToggle);
    assert!(app.state.is_folder_pinned(&beta_dir));

    press(&mut app, trigger);
    paint(&mut app);
    let menu = app.overlays.context_menu.as_ref().unwrap();
    assert_eq!(
        menu.target,
        MenuTarget::NotebookWorkspaces {
            roots: vec![beta_dir.clone(), root.clone(), alpha_dir],
        }
    );
    assert!(matches!(
        &menu.popup.as_ref().unwrap().levels[0].rows[0],
        PopupRow::Item {
            icon: Some(MenuIcon::Workspace { pinned: true, .. }),
            ..
        }
    ));
    let pinned_rect = menu.popup.as_ref().unwrap().levels[0].row_rects[0];
    right_click(
        &mut app,
        (
            pinned_rect.x + pinned_rect.w * 0.5,
            pinned_rect.y + pinned_rect.h * 0.5,
        ),
    );
    app.run_menu_command(MenuCommand::WorkspaceHideFromList);
    assert!(!app.state.is_folder_pinned(&beta_dir));
    assert!(!app.state.notebook_workspaces.contains(&beta_dir));
    assert!(keep_file.is_file());

    let _ = std::fs::remove_dir_all(parent);
}
