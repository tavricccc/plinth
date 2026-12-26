//! Compact file navigation for local writing windows.

use super::*;
use crate::app::workspace::notebook::SidebarTarget;
use dayleaf_i18n::t;

pub(super) fn outline_tab_icon(app: &App) -> icons::UiIcon {
    if app.window.app_menu {
        icons::UiIcon::ListTree
    } else {
        icons::UiIcon::List
    }
}

pub(super) fn draw_top_tools(app: &App, frame: &mut Frame<'_>) {
    use crate::layout::SidebarView;

    let p = &app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    if clip.y < 0.5 {
        let top_bar = Rect::new(clip.x, 0.0, clip.w, TOP_BAR_END);
        frame.rect_clipped(top_bar, crate::view::workspace_sidebar_bg(app), 0.0, clip);
    }

    let tabs = [
        (nav.files_tab, SidebarView::Files, icons::UiIcon::Files),
        (nav.outline, SidebarView::Outline, outline_tab_icon(app)),
    ];
    for (tab, view, icon) in tabs {
        if tab.w <= 0.0 {
            continue;
        }
        let active = app.panels.sidebar.view == view;
        let hovered = app.shell_hovered(tab, clip);
        draw_button(frame, p, tab, clip, hovered, active);
        let color = if active || hovered {
            p.text
        } else {
            p.chrome_icon()
        };
        icons::ui(frame, icon, center(tab), 14.5, color, tab);
    }
}

/// A row of the side column is written a little larger than the tree below it.
fn row_font(app: &App) -> f32 {
    app.fonts.ui + 1.0
}

const BOLD: dayleaf_render::Faux = dayleaf_render::Faux {
    bold: true,
    italic: false,
    weight: None,
};

/// Draw the search field at the top of the side column; it opens the search panel.
pub(super) fn draw_search_field(app: &App, frame: &mut Frame<'_>) {
    let p = &app.palette;
    let clip = app.layout.sidebar;
    let field = app.panels.sidebar.navigation.search;
    if field.w <= 0.0 || field.h <= 0.0 {
        return;
    }
    let hovered = app.shell_hovered(field, clip);
    let side_bg = crate::view::workspace_sidebar_bg(app);
    let fill = over(side_bg, p.sidebar_search_bg(hovered));
    frame.rect_clipped(field, fill, RADIUS_ROW, clip);
    let color = p.text_muted;
    let at = (field.x + 17.0, center(field).1);
    icons::ui(frame, icons::UiIcon::Search, at, 15.0, color, field);
    let hint = t!("workspace-sidebar-search-placeholder");
    let base = super::super::text::ui_baseline(app, field, row_font(app));
    frame.text(
        FontKind::Ui,
        row_font(app),
        field.x + 34.0,
        base,
        hint,
        color,
        field,
    );
}

/// Draw the small words over a group of rows; the arrow shows when the group is folded, or could
/// be.
fn draw_section_heading(
    app: &App,
    frame: &mut Frame<'_>,
    row: Rect,
    title: &str,
    collapsed: bool,
    hovered: bool,
) {
    let p = &app.palette;
    let clip = row.intersect(app.layout.sidebar);
    let size = app.fonts.ui_small;
    let color = if hovered { p.text } else { p.text_muted };
    let base = super::super::text::ui_baseline(app, row, size);
    let end = frame.text(FontKind::Ui, size, row.x + 11.0, base, title, color, clip);
    if collapsed || hovered {
        let dir = if collapsed {
            crate::icons::Direction::Right
        } else {
            crate::icons::Direction::Down
        };
        icons::chevron(
            frame,
            (end + 9.0, center(row).1 + 0.5),
            4.8,
            dir,
            color,
            clip,
        );
    }
}

/// The ground of a row: paper under the one that is open, a wash under the pointer.
fn draw_row_ground(app: &App, frame: &mut Frame<'_>, row: Rect, active: bool) {
    let p = &app.palette;
    let clip = app.layout.sidebar;
    if active {
        let covered = Some(frame.covered(row, RADIUS_ROW));
        let shade = Color::hex(0x000000).alpha(if p.dark { 0.25 } else { 0.07 });
        frame.shadow(row, RADIUS_ROW, 2.0, 1.0, shade, covered);
        frame.rect_clipped(row, p.editor_bg, RADIUS_ROW, clip);
    } else if app.shell_hovered(row, clip) {
        frame.rect_clipped(row, p.ink_wash(), RADIUS_ROW, clip);
    }
}

/// Draw the words of a row, bold when it is the open one.
fn draw_row_text(app: &App, frame: &mut Frame<'_>, row: Rect, x: f32, text: &str, active: bool) {
    let size = row_font(app);
    let base = super::super::text::ui_baseline(app, row, size);
    let faux = if active {
        BOLD
    } else {
        dayleaf_render::Faux::default()
    };
    let label = crate::layout::fit_text(text, (row.right() - 10.0 - x).max(0.0), false, |s| {
        frame.measure_faux(FontKind::Ui, faux, size, s)
    });
    frame.text_faux(
        FontKind::Ui,
        faux,
        size,
        x,
        base,
        &label,
        app.palette.text,
        row,
    );
}

/// Draw the four places and the pinned notes.
pub(super) fn draw_places(app: &App, frame: &mut Frame<'_>) {
    use crate::app::workspace::notebook::SidebarSection;
    use crate::app::workspace::writing::WritingArea;
    let p = &app.palette;
    let accent = app.active_accent();
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let place = app.writing_place();
    for &(row, area) in &nav.areas {
        if row.w <= 0.0 || row.h <= 0.0 {
            continue;
        }
        let active = place == area;
        draw_row_ground(app, frame, row, active);
        let color = if active { accent.text } else { p.text_muted };
        let at = (row.x + 19.0, center(row).1);
        icons::ui(frame, area.icon(), at, 17.0, color, row);
        draw_row_text(app, frame, row, row.x + 38.0, area.title(), active);
        let due = app.writing.index.due_today_count;
        if area == WritingArea::Tasks && due > 0 {
            let (count, size) = (due.to_string(), app.fonts.ui_small);
            let x = row.right() - 12.0 - frame.measure(FontKind::Ui, size, &count);
            let base = super::super::text::ui_baseline(app, row, size);
            frame.text(FontKind::Ui, size, x, base, &count, p.text_muted, row);
        }
    }

    let open = open_note(app);
    let chosen_folder = (app.focus == crate::app::Focus::Tree)
        .then(|| app.editor.workspace.as_ref()?.selected_entry())
        .flatten()
        .filter(|entry| entry.kind == dayleaf_editor::EntryKind::Dir)
        .map(|entry| entry.path.as_path());
    for &(head, section) in &nav.sections {
        let folded = app.panels.sidebar.collapsed_sections[section.index()];
        let hovered = app.shell_hovered(head, clip);
        let SidebarSection::Pinned = section;
        let title = t!("workspace-sidebar-pinned");
        draw_section_heading(app, frame, head, title, folded, hovered);
    }
    for (row, path, is_dir) in &nav.pinned_items {
        if row.w <= 0.0 || row.h <= 0.0 {
            continue;
        }
        let active = if *is_dir { chosen_folder } else { open } == Some(path.as_path());
        draw_row_ground(app, frame, *row, active);
        let mut x = row.x + 11.0;
        if *is_dir {
            let at = (row.x + 19.0, center(*row).1);
            icons::ui(frame, icons::UiIcon::Folder, at, 16.0, p.text_muted, *row);
            x = row.x + 38.0;
        }
        draw_row_text(
            app,
            frame,
            *row,
            x,
            &app.note_row_name(path, *is_dir),
            active,
        );
    }
}

/// The note on screen, when it is one and not a day or the library.
fn open_note(app: &App) -> Option<&std::path::Path> {
    if app.library_shown() || app.area_page_shown() || app.tree_open_pending() {
        return None;
    }
    app.editor.active()?.path.as_deref()
}

/// Draw the two words that choose what is listed below them, the tools of the folders, and the
/// notes changed last.
pub(super) fn draw_list_heading(app: &App, frame: &mut Frame<'_>) {
    use crate::app::workspace::SidebarFileMode;
    let p = &app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let bar = nav.explorer_bar;
    if bar.w <= 0.0 || bar.h <= 0.0 {
        return;
    }
    let mode = app.panels.sidebar.file_mode;
    let recent = mode == SidebarFileMode::Recent;
    let size = app.fonts.ui_small;
    for (rect, title, on) in [
        (nav.show_recent, t!("writing-recent-notes"), recent),
        (nav.show_folders, t!("writing-folders"), !recent),
    ] {
        let color = if app.shell_hovered(rect, clip) {
            p.text
        } else if on {
            p.text_muted
        } else {
            p.text_dim
        };
        let base = super::super::text::ui_baseline(app, rect, size);
        frame.text(FontKind::Ui, size, rect.x + 11.0, base, title, color, rect);
    }
    let open = open_note(app);
    for (row, path) in &nav.recent_notes {
        let active = open == Some(path.as_path());
        draw_row_ground(app, frame, *row, active);
        draw_row_text(
            app,
            frame,
            *row,
            row.x + 11.0,
            &app.note_row_name(path, false),
            active,
        );
    }

    let tools_open = app.notebook_menu_open(SidebarTarget::TreeMenu);
    let near = (app.shell_pointer_in(clip)).is_some_and(|(x, y)| bar.contains(x, y));
    if !tools_open && !near {
        return;
    }
    let flat = mode == SidebarFileMode::FlatList;
    let view = if flat {
        icons::UiIcon::FolderTree
    } else {
        icons::UiIcon::LayoutList
    };
    let fold = if app.tree_has_expanded_folders() {
        icons::UiIcon::ChevronsDownUp
    } else {
        icons::UiIcon::ChevronsUpDown
    };
    for (rect, pressed, icon) in [
        (nav.new_folder, false, icons::UiIcon::FolderPlus),
        (nav.tree_menu, tools_open, icons::UiIcon::ArrowUpNarrowWide),
        (nav.view_mode, false, view),
        (nav.collapse_all, false, fold),
    ] {
        if rect.w > 0.0 {
            draw_icon_button(app, frame, rect, icon, 13.5, pressed);
        }
    }
}

fn draw_icon_button(
    app: &App,
    frame: &mut Frame<'_>,
    rect: Rect,
    icon: icons::UiIcon,
    size: f32,
    pressed: bool,
) {
    let p = &app.palette;
    let clip = app.layout.sidebar;
    let hovered = app.shell_hovered(rect, clip);
    draw_button(frame, p, rect, clip, hovered, pressed);
    let color = if hovered || pressed {
        p.text
    } else {
        p.text_muted
    };
    icons::ui(frame, icon, center(rect), size, color, rect);
}

/// Draw the bottom of the side column: the library that is open with the state of its sync, the
/// sync server, and the settings.
pub(super) fn draw_footer(app: &App, frame: &mut Frame<'_>) {
    let Some(root) = app.library_root().filter(|_| app.sidebar_footer_present()) else {
        return;
    };
    let p = &app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let footer = nav.footer;
    if footer.w <= 0.0 || footer.h <= 0.0 {
        return;
    }
    let corners = if clip.y > 0.5 {
        dayleaf_render::Corners {
            top_left: 0.0,
            top_right: 0.0,
            ..RADIUS_ISLAND
        }
    } else {
        0.0.into()
    };
    let ground = crate::view::workspace_sidebar_bg(app);
    frame.rect_clipped(footer, ground, corners, clip);

    let menu = nav.folder_menu;
    let open = app.notebook_menu_open(SidebarTarget::FolderMenu);
    let hovered = app.shell_hovered(menu, clip);
    draw_button(frame, p, menu, clip, hovered, open);
    let name = if crate::cloud_root().as_deref() == Some(root) {
        t!("cloud-library").to_owned()
    } else {
        (app.workspaces.find_by_path(root)).map_or_else(
            || dayleaf_editor::display_name(root).into_owned(),
            |workspace| workspace.name.clone(),
        )
    };
    let status = app.cloud_sync_label();
    let row = Rect {
        h: if status.is_some() { 19.0 } else { menu.h },
        ..menu
    };
    let x = menu.x + 11.0;
    let color = if hovered || open {
        p.text
    } else {
        p.text_muted
    };
    let name = ellipsize(
        frame,
        &name,
        app.fonts.ui,
        (menu.right() - 22.0 - x).max(0.0),
    );
    let base = super::super::text::ui_baseline(app, row, app.fonts.ui);
    let end = frame.text(FontKind::Ui, app.fonts.ui, x, base, &name, color, menu);
    let at = (end + 9.0, center(row).1 + 0.5);
    icons::chevron(frame, at, 5.0, crate::icons::Direction::Down, color, menu);
    if let Some(status) = status {
        let line = nav.cloud_status;
        let color = if app.cloud_retry_available() {
            p.accent
        } else {
            p.text_dim
        };
        let room = (line.right() - 6.0 - x).max(0.0);
        let fit = ellipsize(frame, &status, app.fonts.ui_small, room);
        ui_text_small(frame, app, x, line, &fit, color, line);
    }
    draw_icon_button(
        app,
        frame,
        nav.cloud_server,
        icons::UiIcon::Cloud,
        17.0,
        false,
    );
    draw_icon_button(
        app,
        frame,
        nav.settings,
        icons::UiIcon::Settings,
        17.0,
        false,
    );
}

pub(super) fn draw_empty_sidebar(app: &App, frame: &mut Frame<'_>) {
    let p = &app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let open = nav.open_folder;
    if open.h <= 0.0 {
        return;
    }
    let (cx, _) = center(open);
    let tile = Rect::new(cx - 18.0, open.y - 46.0, 36.0, 36.0);
    frame.rect_clipped(tile, p.editor_bg, crate::theme::RADIUS_SMALL, clip);
    let tile_outline = icons::rounded_outline(tile.x, tile.y, tile.w, tile.h, 8.0);
    frame.stroke(&tile_outline, 1.0, p.chrome_border(), clip);
    icons::with_emphasized(true, || {
        icons::folder_small(frame, center(tile), p.accent, clip);
    });

    let text = t!("workspace-notebook-open-folder");
    let button = open;
    let open_hovered = app.shell_hovered(button, clip);
    frame.rect_clipped(
        button,
        if open_hovered { p.hover } else { p.editor_bg },
        RADIUS_ROW,
        clip,
    );
    let btn_outline = icons::rounded_outline(button.x, button.y, button.w, button.h, RADIUS_ROW);
    frame.stroke(
        &btn_outline,
        1.0,
        if open_hovered {
            p.accent.alpha(0.55)
        } else {
            p.chrome_border()
        },
        clip,
    );
    let label = ellipsize(frame, text, app.fonts.ui, (button.w - 12.0).max(0.0));
    let left = cx - frame.measure(FontKind::Ui, app.fonts.ui, &label) / 2.0;
    ui_text(frame, app, left, button, &label, p.text, button);

    if !nav.recent.is_empty() {
        let sep_y = open.bottom() + 7.0;
        frame.rect_clipped(
            Rect::new(clip.x + 18.0, sep_y, (clip.w - 36.0).max(0.0), 1.0),
            p.separator,
            0.0,
            clip,
        );
    }

    for &(row, i) in &nav.recent {
        let Some(path) = app.state.recent.get(i) else {
            continue;
        };
        let hovered = app.shell_hovered(row, clip);
        draw_button(frame, p, row, clip, hovered, false);
        let name = app.recent_title(path);
        let dot_color = p
            .project_badge(&name, app.state.badge_color(path))
            .background;
        let dot = Rect::new(row.x + 10.0, (center(row).1 - 3.5).round(), 7.0, 7.0);
        frame.rect_clipped(dot, dot_color, 3.5, row);
        let name = ellipsize(frame, &name, app.fonts.ui, (row.w - 30.0).max(0.0));
        let color = if hovered { p.text } else { p.text_muted };
        ui_text(frame, app, row.x + 25.0, row, &name, color, row);
    }
    let more = nav.more;
    let more_hovered = app.shell_hovered(more, clip);
    draw_button(frame, p, more, clip, more_hovered, false);
    icons::more(frame, (more.x + 13.0, center(more).1), p.text_muted, more);
    ui_text(
        frame,
        app,
        more.x + 25.0,
        more,
        t!("workspace-notebook-more-folders"),
        if more_hovered { p.text } else { p.text_muted },
        more,
    );
}
