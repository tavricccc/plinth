//! 顶栏绘制：前进后退、笔记名称和工具按钮，由应用绘制标题栏时右端还有窗口按钮。

use plinth_cpui::{FrameInput, TextBasis, custom, hstack, render_with_input};

use super::*;

#[allow(clippy::too_many_arguments)]
fn draw_cpui_icon_button<F>(
    frame: &mut Frame<'_>,
    basis: TextBasis,
    rect: Rect,
    clip: Rect,
    input: FrameInput<'static, ()>,
    pressed_bg: Option<Color>,
    hover_bg: Option<Color>,
    radius: f32,
    idle_color: Color,
    hover_color: Color,
    paint_icon: F,
) where
    F: Fn(&mut Frame<'_>, Rect, Color, Rect) + Copy + 'static,
{
    let clipped = rect.intersect(clip);
    if clipped.w <= 0.0 || clipped.h <= 0.0 {
        return;
    }
    if let Some(bg) = pressed_bg {
        frame.rect_clipped(rect, bg, radius, clip);
    }
    let layer = |color| {
        custom((rect.w, rect.h), move |frame, r, c| {
            paint_icon(frame, r, color, c);
        })
    };
    let same_color = idle_color == hover_color;
    let interactive = hover_bg.is_some() || !same_color;
    let btn = hstack()
        .w(rect.w)
        .h(rect.h)
        .rounded(radius)
        .when(interactive, |n| n.group("tb-btn").hit(()))
        .when_some(hover_bg, |n, bg| n.hover(move |s| s.bg(bg)))
        .when(same_color, |n| n.child(layer(idle_color)))
        .when(!same_color, |n| {
            n.child(
                layer(idle_color)
                    .w(rect.w)
                    .h(rect.h)
                    .group_hover("tb-btn", |s| s.visible(false)),
            )
            .child(
                layer(hover_color)
                    .ml(-rect.w)
                    .w(rect.w)
                    .h(rect.h)
                    .visible(false)
                    .group_hover("tb-btn", |s| s.visible(true)),
            )
        });
    frame.within(clip, |frame| {
        let _ = render_with_input(frame, basis, rect, btn, input);
    });
}

fn disabled_input() -> FrameInput<'static, ()> {
    FrameInput::default()
}

/// 绘制后退/前进导航历史按钮，并在前台窗格记录命中区域。
pub(super) fn draw_history_buttons(
    app: &mut App,
    frame: &mut Frame<'_>,
    clip: Rect,
    start_x: f32,
    front: bool,
) {
    let p = &app.palette;
    let basis = crate::ui::text_basis(app.fonts.ui, app.metrics.ui);
    let nav_y = clip.y + (clip.h - BUTTON_SMALL) * 0.5;
    let back_rect = Rect::new(start_x, nav_y, BUTTON_SMALL, BUTTON_SMALL).intersect(clip);
    let fwd_rect = Rect::new(start_x + 26.0, nav_y, BUTTON_SMALL, BUTTON_SMALL).intersect(clip);
    if front {
        app.hits.workspace_history = [back_rect, fwd_rect];
    }
    for (forward, rect) in [(false, back_rect), (true, fwd_rect)] {
        if rect.w <= 0.0 {
            continue;
        }
        let enabled = front && app.can_step_workspace_path(forward);
        let idle = if enabled {
            p.chrome_icon()
        } else {
            p.chrome_icon().alpha(0.32)
        };
        let input = if enabled {
            app.shell_ui_input_in(rect)
        } else {
            disabled_input()
        };
        draw_cpui_icon_button(
            frame,
            basis,
            rect,
            rect,
            input,
            None,
            enabled.then_some(p.hover),
            RADIUS_ROW,
            idle,
            p.text,
            move |frame, r, color, c| {
                icons::nav_arrow(frame, center(r), forward, color, c);
            },
        );
    }
}

/// One breadcrumb segment shown in the writing-mode header or breadcrumb bar.
pub(in crate::view) struct NavCrumb {
    pub(in crate::view) label: String,
    pub(in crate::view) crumb_index: Option<usize>,
}

/// 在 `row` 区域绘制路径面包屑与未保存指示圆点，返回绘制结束后的水平坐标。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_nav_breadcrumbs(
    app: &App,
    frame: &mut Frame<'_>,
    row: Rect,
    segments: &[NavCrumb],
    sep_w: f32,
    last_color: Color,
    other_color: Color,
    show_dirty: bool,
    crumb_hits: &mut Vec<(Rect, usize)>,
) -> f32 {
    if row.w <= 0.0 {
        return row.x;
    }
    let p = &app.palette;
    let mut x = row.x;
    let cy = row.y + row.h * 0.5;
    let last_idx = segments.len().saturating_sub(1);
    for (idx, seg) in segments.iter().enumerate() {
        if x >= row.right() {
            break;
        }
        let is_last = idx == last_idx;
        let remaining = (row.right() - x).max(0.0);
        let reserve = if is_last {
            0.0
        } else {
            // 至少为后续分隔符和最终标题保留 48 px。
            (sep_w + 48.0).min(remaining * 0.6)
        };
        let room = (remaining - reserve).max(24.0).min(remaining);
        let text = ellipsize(frame, &seg.label, app.fonts.ui, room);
        if let Some(crumb_idx) = seg.crumb_index {
            let text_w = frame.measure(FontKind::Ui, app.fonts.ui, &text).min(room);
            let pill_x = (x - 4.0).max(row.x);
            let pill_h = 20.0_f32.min(row.h);
            let pill = Rect::new(
                pill_x,
                row.y + (row.h - pill_h) * 0.5,
                (text_w + 8.0).min(row.right() - pill_x).max(0.0),
                pill_h,
            );
            let active = app.overlays.menu_button == Some(MenuButton::Crumb(crumb_idx));
            if active {
                frame.rect_clipped(pill, p.sidebar_selected(), RADIUS_ROW, row);
            }
            let hover_bg = p.hover;
            let pill_node = hstack()
                .w(pill.w)
                .h(pill.h)
                .rounded(RADIUS_ROW)
                .hover(move |s| s.bg(hover_bg))
                .hit(());
            let basis = crate::ui::text_basis(app.fonts.ui, app.metrics.ui);
            let input: FrameInput<'static, ()> = app.shell_ui_input_in(row);
            frame.within(row, |frame| {
                let _ = render_with_input(frame, basis, pill, pill_node, input);
            });
            crumb_hits.push((pill, crumb_idx));
        }
        let color = if is_last { last_color } else { other_color };
        x = ui_text(frame, app, x, row, &text, color, row);
        if !is_last && x + sep_w < row.right() {
            icons::chevron(
                frame,
                (x + sep_w * 0.5, cy + 0.5),
                4.5,
                icons::Direction::Right,
                p.text_dim,
                row,
            );
            x += sep_w;
        }
    }
    if show_dirty && app.editor.active().is_some_and(|d| d.is_dirty()) && x + 12.0 < row.right() {
        let dot_color = if app.effective_auto_save() == plinth_config::AutoSave::Off {
            p.modified_dot
        } else {
            p.text_dim.alpha(0.6)
        };
        frame.rect_clipped(Rect::new(x + 6.0, cy - 3.0, 6.0, 6.0), dot_color, 3.0, row);
        x += 12.0;
    }
    x
}

/// 顶栏绘制：每个窗格自己的名称及工具按钮，窗口最右端还有窗口按钮。
pub(in crate::view) fn draw_top_bar(app: &mut App, frame: &mut Frame<'_>, front: bool) {
    let draw = |app: &mut App, frame: &mut Frame<'_>| {
        draw_head(app, frame);
        draw_preview_button(app, frame);
        draw_browser_button(app, frame);
        super::doc_chrome::draw_doc_buttons(app, frame, front);
    };
    if app.focus_chrome_dimmed() {
        frame.with_opacity(0.18, |frame| draw(app, frame));
    } else {
        draw(app, frame);
    }
}

/// 绘制顶栏右端的窗口按钮（最小化、最大化或还原、关闭），由应用绘制标题栏时才有。
///
/// 和顶栏上其他按钮一样，悬停时铺浅色；关闭按钮悬停时铺错误色、图标换成白色，提示点击会
/// 关掉窗口。
pub(in crate::view) fn draw_window_controls(app: &App, frame: &mut Frame<'_>) {
    use crate::app::WindowControl;
    #[cfg(target_arch = "wasm32")]
    {
        let lights = [0xFF5F57, 0xFEBC2E, 0x28C840];
        let y = ISLAND_MARGIN + (TOP_BAR - 12.0) / 2.0;
        for (i, color) in lights.into_iter().enumerate() {
            let x = TRAFFIC_LIGHT_LEFT + i as f32 * TRAFFIC_LIGHT_SPACING + 1.0;
            let circle = Rect::new(x, y, 12.0, 12.0);
            frame.rect_clipped(circle, Color::hex(color), 6.0, circle);
        }
    }
    if app.layout.controls.w <= 0.0 {
        return;
    }
    let p = &app.palette;
    let basis = crate::ui::text_basis(app.fonts.ui, app.metrics.ui);
    let window = app.layout.window;
    let maximized = app.window_maximized();
    let input: FrameInput<'static, ()> = app.ui_input();
    for (button, control) in app.window_control_rects() {
        let close = control == WindowControl::Close;
        let hover_bg = if close { p.error } else { p.hover };
        let hover_fg = if close { p.text_on_accent } else { p.text };
        draw_cpui_icon_button(
            frame,
            basis,
            button,
            window,
            input,
            None,
            Some(hover_bg),
            RADIUS_ROW,
            p.text_muted,
            hover_fg,
            move |frame, r, color, _| {
                let at = center(r);
                match control {
                    WindowControl::Minimize => icons::minimize(frame, at, 10.0, color, r),
                    WindowControl::Maximize => {
                        icons::maximize(frame, at, 10.0, maximized, color, r)
                    }
                    WindowControl::Close => icons::close(frame, at, 9.0, color, r),
                }
            },
        );
    }
}

/// 绘制顶栏右端的「在浏览器中打开」按钮（`Layout::browser`）：出现、消失时随按钮宽度淡入
/// 淡出并缩放，同预览切换。
fn draw_browser_button(app: &App, frame: &mut Frame<'_>) {
    let button = app.layout.browser;
    if button.w <= 0.0 {
        return;
    }
    let p = &app.palette;
    let present = app.browser_page().is_some();
    let share = app.motion.module_fx.browser.share(present);
    let opacity = app.motion.module_fx.browser.opacity(present);
    let basis = crate::ui::text_basis(app.fonts.ui, app.metrics.ui);
    let input = if present {
        app.shell_ui_input_in(app.layout.top_bar)
    } else {
        disabled_input()
    };
    // 底色与图标一同淡入淡出，宽度变化途中不显示随按钮移动的底色。
    frame.with_opacity(opacity, |frame| {
        draw_cpui_icon_button(
            frame,
            basis,
            button,
            app.layout.top_bar,
            input,
            None,
            present.then_some(p.hover),
            RADIUS_ROW,
            p.text_muted,
            p.text,
            move |frame, r, color, c| {
                icons::globe(frame, center(r), 0.6 + 0.4 * share, color, c);
            },
        );
    });
}

/// 绘制顶栏右端的「源代码 / 分栏 / 预览」三段切换，当前模式的按钮显示按下底色和正文色图标。
///
/// 在可预览与不可预览的文件之间切换时（`App::track_modules`），按钮按比例收窄或展开
/// （`Layout::preview`），图标随之淡入淡出并缩放，只绘制在按钮内；收窄途中按下状态沿用
/// 最后一帧的模式，且不响应点击。
fn draw_preview_button(app: &mut App, frame: &mut Frame<'_>) {
    use plinth_editor::PreviewMode::*;
    let group = app.layout.preview;
    let present = app.preview_switch_available();
    if present {
        app.motion.module_fx.preview_mode = app.editor.active().map(|d| d.preview_mode());
    }
    let Some(current) = app.motion.module_fx.preview_mode.filter(|_| group.w > 0.0) else {
        return;
    };
    let p = &app.palette;
    let basis = crate::ui::text_basis(app.fonts.ui, app.metrics.ui);
    let share = app.motion.module_fx.preview.share(present);
    let opacity = app.motion.module_fx.preview.opacity(present);
    let segments = crate::layout::preview_segments(group);
    let under = p.editor_bg;
    let modes = [Source, Split, Preview];
    let active_slot = modes
        .into_iter()
        .zip(segments)
        .find_map(|(m, rect)| (m == current).then_some(rect));
    let input = if present {
        app.shell_ui_input_in(app.layout.top_bar)
    } else {
        disabled_input()
    };
    // 分段底槽、选中凸起段与图标一同淡入淡出，风格与侧栏视图切换控件一致。
    frame.with_opacity(opacity, |frame| {
        let bar_clip = app.layout.top_bar;
        crate::view::controls::segment_track(frame, p, group, under, active_slot, bar_clip);
        for (mode, button) in modes.into_iter().zip(segments) {
            let on = current == mode;
            let k = 0.93 * (0.6 + 0.4 * share);
            draw_cpui_icon_button(
                frame,
                basis,
                button,
                bar_clip,
                input,
                None,
                (present && !on).then_some(p.hover),
                RADIUS_ROW,
                p.text_muted,
                if present { p.text } else { p.text_muted },
                move |frame, r, color, c| {
                    icons::with_emphasized(on, || match mode {
                        Source => icons::code_scaled(frame, center(r), k, color, c),
                        Split => icons::split_scaled(frame, center(r), k, color, c),
                        Preview => icons::eye(frame, center(r), k, color, c),
                    });
                },
            );
        }
    });
}

/// 绘制顶栏左侧：前进后退和笔记名称，未保存时名称后有圆点。
fn draw_head(app: &mut App, frame: &mut Frame<'_>) {
    let p = &{ app.palette };
    let front = !app.panes.drawing_background;
    frame.rect(app.layout.top_bar, p.editor_bg);
    if front {
        app.hits.workspace_history = [Rect::default(); 2];
        app.hits.crumbs.clear();
    }

    let area = app.layout.head;
    if app.window.standalone_doc || app.editor.active.is_none() || area.w <= BUTTON {
        return;
    }

    let show_history = app.writing_workspace()
        && !app.window.standalone_doc
        && app
            .editor
            .active()
            .is_some_and(|d| d.reading.is_none() && d.diff.is_none())
        && (area.w >= BUTTON * 3.0 + 40.0 || app.closed_header_tools_auto_hide());
    let text_x = if show_history {
        let hist_share = app.closed_header_tools_share();
        let hist_opacity = app.closed_header_tools_opacity();
        if hist_opacity > 0.005 {
            if hist_opacity < 0.999 {
                frame.with_opacity(hist_opacity, |frame| {
                    draw_history_buttons(app, frame, area, area.x + 4.0, front);
                });
            } else {
                draw_history_buttons(app, frame, area, area.x + 4.0, front);
            }
        }
        if front && hist_share < 0.05 {
            app.hits.workspace_history = [Rect::default(); 2];
        }
        area.x + 6.0 + 56.0 * hist_share
    } else {
        area.x + 6.0
    };

    let segments = writing_breadcrumb_items(app);
    let row = Rect::new(
        text_x,
        area.y,
        (area.right() - 8.0 - text_x).max(0.0),
        area.h,
    );
    let mut crumb_hits = Vec::new();
    // 不在前台的窗格名称较淡，区分焦点所在的窗格。
    let name_color = if front { p.text } else { p.text_muted };
    draw_nav_breadcrumbs(
        app,
        frame,
        row,
        &segments,
        14.0,
        name_color,
        p.text_muted,
        true,
        &mut crumb_hits,
    );
    if front {
        app.hits.crumbs = crumb_hits;
    }
}

pub(in crate::view) fn writing_breadcrumb_items(app: &App) -> Vec<NavCrumb> {
    let (Some(doc), Some(index)) = (app.editor.active(), app.editor.active) else {
        return Vec::new();
    };
    let label = match doc.reading {
        // These pages begin with the same words.
        _ if app.library_shown()
            || app.tasks_shown()
            || crate::app::workspace::writing::active_diary_day(app).is_some() =>
        {
            return Vec::new();
        }
        _ => app.document_title(index).into_owned(),
    };
    vec![NavCrumb {
        label,
        crumb_index: None,
    }]
}
