//! 笔记库主页：侧栏入口、目录导航和只绘制可见行的卡片网格。

use dayleaf_render::Corners;
use std::path::Path;

use dayleaf_i18n::t;
use dayleaf_markdown::daily::DateKey;
use dayleaf_render::{Faux, Stroke};

use super::*;
use crate::app::workspace::library::{
    AttachmentKind, AttachmentPreview, Card, CardContent, FolderPose, FolderPreview, Grid,
    IncomingLayer, JsonExcerpt, LibraryTarget, NavDirection, OutgoingLayer, OutgoingLibrary,
    PreviewLine,
};
use crate::app::workspace::writing::{diary_day_of, local_today};
use crate::view::writing::tiles::truncate_to_width;

pub(super) fn draw_home_button(app: &App, frame: &mut Frame<'_>) {
    let r = app.library_home_button();
    if r.w <= 0.0 || r.h <= 0.0 {
        return;
    }
    let p = &app.palette;
    let on = app.library_shown() && app.library.folder.as_deref() == app.library_root();
    let hover = app.pointer.hover == Hover::Library(LibraryTarget::Root);
    draw_button(frame, p, r, app.layout.sidebar, hover, on);
    let at = (r.x + 15.0, center(r).1);
    icons::with_emphasized(on, || {
        home_icon(frame, at, if on { p.accent } else { p.text_muted }, r);
    });
    ui_text(
        frame,
        app,
        r.x + 30.0,
        r,
        t!("workspace-library-home"),
        p.text,
        r,
    );
}

pub(in crate::view) fn draw(app: &mut App, frame: &mut Frame<'_>) {
    let area = app.layout.editor;
    let root = app.library_root().map(Path::to_path_buf);

    if app.library.transition.is_some() {
        draw_transition(app, frame, area, root.as_deref());
        return;
    }

    draw_live_grid(app, frame, area, root.as_deref(), true, true);
    // 按下文件夹卡片期间顺手截取画面快照：松开进入子目录时直接复用，免去首帧重绘整个网格。
    if app.library.pressed.is_some()
        || app
            .library
            .card_drag
            .as_ref()
            .is_some_and(|drag| !drag.started && !drag.returning)
    {
        let snap = match app.library.press_shot.take() {
            Some((_, mut existing)) => {
                frame.snapshot_into(area, &mut existing);
                existing
            }
            None => frame.snapshot(area),
        };
        app.library.press_shot = Some((area, snap));
    } else if app.library.press_shot.is_some() {
        app.library.press_shot = None;
    }
}

/// 文件夹进入/返回/切换期间的纯快照焦点缩放管线：每帧仅做多线程 SIMD 像素合成，
/// 不重复折行与重绘文件夹/笔记卡片，保障 2× Retina 下稳定高帧率与零双影残影。
fn draw_transition(app: &mut App, frame: &mut Frame<'_>, area: Rect, root: Option<&Path>) {
    let p = &{ app.palette };

    // 1. 若旧画面尚未截取（例如从侧栏或后退按钮触发），首帧绘制一次并立即释放旧卡片内存。
    if app
        .library
        .transition
        .as_ref()
        .is_some_and(|t| matches!(t.outgoing, OutgoingLayer::Pending(_)))
    {
        let pending = app.library.transition.as_mut().and_then(|t| {
            match std::mem::replace(&mut t.outgoing, OutgoingLayer::None) {
                OutgoingLayer::Pending(old) => Some(old),
                other => {
                    t.outgoing = other;
                    None
                }
            }
        });
        if let Some(old) = pending {
            frame.within(area, |frame| {
                draw_outgoing_snapshot(app, frame, area, root, &old);
            });
            let snap = frame.snapshot(area);
            frame.rect(area, p.editor_bg);
            if let Some(transition) = app.library.transition.as_mut() {
                transition.outgoing = OutgoingLayer::Captured(snap);
            }
        }
    }

    // 2. 等待目录项。已缓存的目录可立即进入过渡，详情随后在卡片内更新。
    let waiting = app
        .library
        .transition
        .as_ref()
        .is_some_and(|t| t.is_waiting() && !t.wait_expired());
    if waiting && !app.library.incoming_ready() {
        if let Some(transition) = app.library.transition.as_ref()
            && let OutgoingLayer::Captured(snap) = &transition.outgoing
            && snap.covers(area, frame.scale())
        {
            frame.restore_tinted(snap, Color::hex(0).alpha(0.0));
        } else {
            draw_live_grid(app, frame, area, root, false, false);
        }
        return;
    }

    // 目录项已就绪：正式起表（保证第一动画帧严格从 t = 0 开始平滑加速）。
    if let Some(transition) = app.library.transition.as_mut() {
        transition.start_now();
    }

    let grid = Grid::new(area, &app.library.cards);
    let scroll = app
        .library
        .scroll
        .min(grid.max_scroll(app.library.cards.len()));

    // 3. 返回上级目录时，在父网格中定位刚离开的子文件夹卡片作为收缩锚点。
    if let Some(transition) = app.library.transition.as_mut()
        && transition.direction == NavDirection::Exit
        && transition.origin.is_none()
        && !app.library.cards.is_empty()
        && let Some(from) = transition.from_folder.as_deref()
        && let Some(idx) = app.library.cards.iter().position(|c| {
            matches!(c.content, CardContent::Folder(_))
                && (c.path == from || from.starts_with(&c.path))
        })
    {
        let r = grid.card(idx, scroll);
        let pad = 24.0;
        let cx = (r.x + r.w * 0.5).clamp(
            grid.body.x + pad,
            (grid.body.right() - pad).max(grid.body.x + pad),
        );
        let cy = (r.y + r.h * 0.5).clamp(
            grid.body.y + pad,
            (grid.body.bottom() - pad).max(grid.body.y + pad),
        );
        transition.origin = Some((cx, cy));
    }

    // 4. 始终更新新目录的点击命中表，保证过渡途中即可立刻二次点击，不阻塞操作。
    for index in grid.visible(app.library.cards.len(), scroll) {
        let clip = Grid::tile(grid.card(index, scroll)).intersect(grid.body);
        if clip.w > 0.0 && clip.h > 0.0 {
            app.hits.library.push((clip, LibraryTarget::Card(index)));
        }
    }

    // 5. 若新目录快照尚未截取（或批次摘要刚更新 / 窗口缩放 / 滚动变化），无悬停高亮重捕一次。
    let scale = frame.scale();
    let need_incoming = app
        .library
        .transition
        .as_ref()
        .is_some_and(|t| match &t.incoming {
            IncomingLayer::Dirty => true,
            IncomingLayer::Captured {
                snap,
                scroll: cached,
            } => !snap.covers(area, scale) || (cached - scroll).abs() > 0.5,
        });
    if need_incoming {
        draw_live_grid(app, frame, area, root, false, false);
        let snap = frame.snapshot(area);
        frame.rect(area, p.editor_bg);
        if let Some(transition) = app.library.transition.as_mut() {
            transition.incoming = IncomingLayer::Captured { snap, scroll };
        }
    }

    // 6. 同向焦点缩放合成：先铺新目录（从焦点同向放大/回落），再在前半段利落淡出旧目录。
    let fallback_anchor = (
        grid.body.x + grid.body.w * 0.5,
        grid.body.y + grid.body.h * 0.38,
    );
    let anchor = app
        .library
        .transition
        .as_ref()
        .and_then(|t| t.origin)
        .unwrap_or(fallback_anchor);
    if let Some(transition) = app.library.transition.as_ref() {
        if let IncomingLayer::Captured { snap, .. } = &transition.incoming
            && snap.covers(area, scale)
            && let Some(style) = transition.incoming_style(anchor)
        {
            frame.blend_snapshot_transformed(
                snap,
                style.pivot,
                style.offset,
                style.scale,
                style.radius,
                style.opacity,
                area,
            );
        }
        if let OutgoingLayer::Captured(snap) = &transition.outgoing
            && snap.covers(area, scale)
            && let Some(style) = transition.outgoing_style(anchor)
        {
            frame.blend_snapshot_transformed(
                snap,
                style.pivot,
                style.offset,
                style.scale,
                style.radius,
                style.opacity,
                area,
            );
        }
    }
    draw_grid_scrollbar(app, frame);
}

fn draw_live_grid(
    app: &mut App,
    frame: &mut Frame<'_>,
    area: Rect,
    root: Option<&Path>,
    show_hover: bool,
    record_hits: bool,
) {
    let grid = Grid::new(area, &app.library.cards);
    let p = &{ app.palette };
    let x = grid.body.x;
    let title_rect = Rect::new(x, area.y + 12.0, grid.body.w, 36.0).intersect(area);
    let animate = app.animations_on();
    let phase = if animate {
        app.library.loading_phase()
    } else {
        0.0
    };
    let today = local_today();

    frame.within(area, |frame| {
        draw_header(
            app,
            frame,
            area,
            &grid,
            app.library.folder.as_deref(),
            root,
            0.0,
        );
        if app.library.loading_visual() {
            draw_loading_status(app, frame, title_rect, animate);
        }

        if app.library.cards.is_empty() {
            if app.library.loading_visual() {
                draw_skeleton_grid(frame, p, area, phase, animate);
                return;
            }
            if app.library.error.is_none() && grid.body.h >= 144.0 {
                let body = grid.body;
                let (cx, cy) = center(body);
                icons::ui(
                    frame,
                    icons::UiIcon::Pencil,
                    (cx, cy - 52.0),
                    24.0,
                    p.text_muted,
                    body,
                );
                let size = app.fonts.ui;
                let msg = t!("cloud-empty");
                let width = frame.measure(FontKind::Ui, size, msg);
                ui_text(
                    frame,
                    app,
                    cx - width / 2.0,
                    Rect::new(body.x, cy - 36.0, body.w, 30.0),
                    msg,
                    p.text_muted,
                    body,
                );
                let target = LibraryTarget::CreateNote;
                let label = t!("cloud-new-note");
                let width = frame.measure(FontKind::Ui, size, label);
                let rect = Rect::new(cx - width * 0.5 - 22.0, cy + 10.0, width + 44.0, 40.0);
                let hover = show_hover && app.pointer.hover == Hover::Library(target);
                frame.rect_clipped(
                    rect,
                    if hover { p.text.alpha(0.86) } else { p.text },
                    20.0,
                    body,
                );
                ui_text(frame, app, cx - width * 0.5, rect, label, p.on_ink(), body);
                if record_hits {
                    app.hits.library.push((rect.intersect(body), target));
                }
                return;
            }
            let msg = if let Some(error) = &app.library.error {
                t!("workspace-library-failed", error = error.as_str())
            } else {
                t!("workspace-library-empty").to_owned()
            };
            let row = Rect::new(x, grid.body.y + 8.0, grid.body.w, 30.0).intersect(area);
            let msg = ellipsize(frame, &msg, app.fonts.ui, row.w);
            ui_text(frame, app, x, row, &msg, p.text_muted, row);
            return;
        }

        let scroll = app
            .library
            .scroll
            .min(grid.max_scroll(app.library.cards.len()));
        let folder_clip = Rect::new(area.x, grid.body.y - 6.0, area.w, grid.body.h + 6.0);
        for index in grid.visible(app.library.cards.len(), scroll) {
            let c = &app.library.cards[index];
            let is_folder = matches!(c.content, CardContent::Folder(_));
            let base_rect = grid.card(index, scroll);
            if app.library.card_dragging(&c.path) {
                let slot = if is_folder {
                    Rect::new(
                        base_rect.x,
                        base_rect.y + base_rect.h * 0.06,
                        base_rect.w,
                        base_rect.h * 0.94,
                    )
                } else {
                    base_rect
                };
                let slot_clip = slot.intersect(grid.body);
                if slot_clip.w > 0.0 && slot_clip.h > 0.0 {
                    frame.rect_clipped(slot, p.hover, crate::theme::R_CHIP, slot_clip);
                }
                continue;
            }
            let [ox, oy] = app.library.card_offset(index);
            let rect = Rect::new(base_rect.x + ox, base_rect.y + oy, base_rect.w, base_rect.h);
            let clip = rect.intersect(grid.body);
            let tile_clip = Grid::tile(rect).intersect(grid.body);
            if tile_clip.w <= 0.0 || tile_clip.h <= 0.0 {
                continue;
            }
            draw_card_label(frame, p, c, Grid::label(rect), tile_clip, today);
            let target = LibraryTarget::Card(index);
            let hover = show_hover
                && matches!(app.pointer.hover, Hover::Library(
                    LibraryTarget::Card(i)
                    | LibraryTarget::NewInFolder(i)
                    | LibraryTarget::FolderMenu(i)
                ) if i == index);
            let paint_clip = if is_folder {
                rect.inset(-6.0, -6.0).intersect(folder_clip)
            } else {
                clip
            };
            let brush = CardBrush {
                p,
                clip: paint_clip,
                shadow_clip: folder_clip,
                hot: hover,
            };
            let pose = if show_hover {
                app.library.folder_pose(index)
            } else {
                FolderPose::default()
            };
            let folder_style = folder_style_for(app, root, &c.path);
            draw_card_content(
                frame,
                &brush,
                rect,
                c,
                index,
                phase,
                animate,
                pose,
                folder_style,
                |path| app.library.attachment_preview(path),
            );
            if is_folder && show_hover {
                // Same footer controls as Quiet MD, drawn before the card hit so they win.
                let reveal = (pose.flap - pose.mouth).clamp(0.0, 1.0);
                if reveal > 0.01 {
                    let size = 28.0;
                    let y = rect.bottom() - 14.0 + pose.lift() - size;
                    let right = rect.right() - 14.0;
                    for (bx, btn_target) in [
                        (right - size * 2.0 - 8.0, LibraryTarget::NewInFolder(index)),
                        (right - size, LibraryTarget::FolderMenu(index)),
                    ] {
                        let button = Rect::new(bx, y, size, size);
                        if button.x >= rect.x && button.intersect(clip).h > 0.0 {
                            brush.folder_button(
                                frame,
                                button,
                                btn_target,
                                app.pointer.hover,
                                reveal,
                            );
                            if record_hits && hover && reveal >= 0.20 {
                                app.hits.library.push((button.intersect(clip), btn_target));
                            }
                        }
                    }
                }
            }
            if record_hits {
                app.hits.library.push((tile_clip, target));
            }
        }
        if record_hits {
            draw_grid_scrollbar(app, frame);
        }
    });
}

fn draw_header(
    app: &App,
    frame: &mut Frame<'_>,
    area: Rect,
    grid: &Grid,
    folder: Option<&Path>,
    root: Option<&Path>,
    dy: f32,
) {
    let p = &app.palette;
    let x = grid.body.x;
    let name = folder
        .map(|path| dayleaf_editor::display_name(path).into_owned())
        .unwrap_or_default();
    let is_root = folder.is_some() && folder == root;
    let title = if is_root {
        t!("workspace-library-home").into()
    } else {
        name.clone()
    };
    let title_size = app.fonts.ui * 1.65;
    let title_rect = Rect::new(x, area.y + 12.0 + dy, grid.body.w, 36.0).intersect(area);
    let title = ellipsize(frame, &title, title_size, title_rect.w);
    frame.text_faux(
        FontKind::Ui,
        BOLD,
        title_size,
        x,
        title_rect.y + 26.0,
        &title,
        p.text,
        title_rect,
    );
}

/// Two-line name strip under a card: bold name, muted detail (§4.4.1 `CardLabel`).
fn draw_card_label(
    frame: &mut Frame<'_>,
    p: &Palette,
    card: &Card,
    rect: Rect,
    clip: Rect,
    today: DateKey,
) {
    let (name, detail) = card_label(card, today);
    let x = rect.x + 4.0;
    let w = (rect.w - 8.0).max(0.0);
    let name = truncate_to_width(frame, FontKind::Ui, 13.0, &name, w);
    crate::view::writing::bold_text(frame, 13.0, x, rect.y + 13.0, &name, p.text, clip);
    if !detail.is_empty() {
        let detail = truncate_to_width(frame, FontKind::Ui, 12.0, &detail, w);
        frame.text(
            FontKind::Ui,
            12.0,
            x,
            rect.y + 31.0,
            &detail,
            p.text_muted,
            clip,
        );
    }
}

fn card_label(card: &Card, today: DateKey) -> (String, String) {
    match &card.content {
        CardContent::Folder(info) => (
            card.name.clone(),
            info.as_ref().map_or_else(
                || t!("workspace-library-folder").into(),
                |i| {
                    if i.notes {
                        t!("workspace-library-count", count = i.count)
                    } else {
                        t!("workspace-library-items", count = i.count)
                    }
                },
            ),
        ),
        CardContent::TodayDiary(day) => (day.name_zh_tw(today), card.name.clone()),
        _ => {
            if let Some(day) = diary_day_of(&card.path) {
                return (day.name_zh_tw(today), day.relative_label_zh_tw(today));
            }
            let detail = card
                .modified
                .map(|secs| modified_label(secs, today))
                .unwrap_or_default();
            (card.name.clone(), detail)
        }
    }
}

/// Today → `14:20`; within a week → weekday; this year → `12/3`; earlier → `2025/12/3`.
fn modified_label(secs: i64, today: DateKey) -> String {
    let (y, mo, d, h, mi, _) = crate::system::local_time_from_secs(secs);
    let Some(day) = u32::try_from(mo)
        .ok()
        .zip(u32::try_from(d).ok())
        .and_then(|(mo, d)| DateKey::new(y, mo, d))
    else {
        return String::new();
    };
    match day.days_until(today) {
        0 => format!("{h:02}:{mi:02}"),
        1..=6 => day.weekday_zh_tw().to_owned(),
        _ if day.year == today.year => format!("{mo}/{d}"),
        _ => format!("{y}/{mo}/{d}"),
    }
}

fn folder_style_for(
    app: &App,
    root: Option<&Path>,
    path: &Path,
) -> crate::app::workspace::writing::FolderIcon {
    use crate::app::workspace::writing::FolderIcon;
    let Some(rel) = root.and_then(|root| path.strip_prefix(root).ok()) else {
        return FolderIcon::Folder;
    };
    let rel_str = rel.to_string_lossy().replace('\\', "/");
    root.and_then(|root| app.state.folder_icon(root, &rel_str))
        .and_then(FolderIcon::from_id)
        .unwrap_or_else(|| FolderIcon::default_for_path(&rel_str))
}

#[allow(clippy::too_many_arguments)]
fn draw_card_content<'a>(
    frame: &mut Frame<'_>,
    brush: &CardBrush<'_>,
    rect: Rect,
    card: &Card,
    index: usize,
    phase: f32,
    animate: bool,
    pose: FolderPose,
    folder_style: crate::app::workspace::writing::FolderIcon,
    attachment: impl Fn(&Path) -> Option<&'a AttachmentPreview>,
) {
    match &card.content {
        CardContent::Note(lines) => {
            brush.sheet(frame, rect, brush.edge(), R_CARD);
            // The name stands below the card already.
            let lines = match lines.split_first() {
                Some((PreviewLine::Heading(title), rest)) if *title == card.name => rest,
                _ => lines,
            };
            brush.page(frame, rect, lines, true);
        }
        CardContent::PendingNote => {
            brush.sheet(frame, rect, brush.edge(), R_CARD);
            brush.pending_page(frame, rect, skeleton_wave(phase, index, animate));
        }
        CardContent::TodayDiary(date) => {
            let accent = brush.p.accent;
            brush.sheet(frame, rect, accent.alpha(0.35), R_CARD);
            let lines = vec![
                PreviewLine::Heading(date.title_zh_tw(*date)),
                PreviewLine::Text("寫今天的日記…".to_owned()),
            ];
            brush.page(frame, rect, &lines, true);
        }
        CardContent::File => {
            brush.sheet(frame, rect, brush.edge(), R_CARD);
            brush.file(frame, rect, &card.name, false);
        }
        CardContent::Attachment(kind) => {
            brush.sheet(frame, rect, brush.edge(), R_CARD);
            brush.attachment(
                frame,
                rect,
                &card.name,
                *kind,
                attachment(&card.path),
                false,
            );
        }
        CardContent::Folder(info) => {
            brush.folder(frame, rect, info.as_ref(), pose, folder_style, attachment);
        }
    }
}

fn draw_outgoing_snapshot(
    app: &App,
    frame: &mut Frame<'_>,
    area: Rect,
    root: Option<&Path>,
    old: &OutgoingLibrary,
) {
    let p = &app.palette;
    let grid = Grid::new(area, &old.cards);
    draw_header(app, frame, area, &grid, old.folder.as_deref(), root, 0.0);
    if old.cards.is_empty() {
        let msg = if let Some(error) = &old.error {
            t!("workspace-library-failed", error = error.as_str())
        } else {
            t!("workspace-library-empty").to_owned()
        };
        let row = Rect::new(grid.body.x, grid.body.y + 8.0, grid.body.w, 30.0).intersect(area);
        let msg = ellipsize(frame, &msg, app.fonts.ui, row.w);
        ui_text(frame, app, grid.body.x, row, &msg, p.text_muted, row);
        return;
    }
    let scroll = old.scroll.min(grid.max_scroll(old.cards.len()));
    let today = local_today();
    let folder_clip = Rect::new(area.x, grid.body.y - 6.0, area.w, grid.body.h + 6.0);
    for index in grid.visible(old.cards.len(), scroll) {
        let c = &old.cards[index];
        let is_folder = matches!(c.content, CardContent::Folder(_));
        let rect = grid.card(index, scroll);
        let clip = rect.intersect(grid.body);
        let tile_clip = Grid::tile(rect).intersect(grid.body);
        if tile_clip.w <= 0.0 || tile_clip.h <= 0.0 {
            continue;
        }
        draw_card_label(frame, p, c, Grid::label(rect), tile_clip, today);
        let paint_clip = if is_folder {
            rect.inset(-6.0, -6.0).intersect(folder_clip)
        } else {
            clip
        };
        let brush = CardBrush {
            p,
            clip: paint_clip,
            shadow_clip: folder_clip,
            hot: false,
        };
        let pose = old.poses.get(index).copied().unwrap_or_default();
        let folder_style = folder_style_for(app, root, &c.path);
        draw_card_content(
            frame,
            &brush,
            rect,
            c,
            index,
            0.0,
            false,
            pose,
            folder_style,
            |path| old.attachments.get(path).map(std::sync::Arc::as_ref),
        );
    }
}

pub(super) fn draw_grid_scrollbar(app: &mut App, frame: &mut Frame<'_>) {
    let Some((_, track, scroll, content)) = app.card_grid_scrollbar() else {
        return;
    };
    super::draw_scrollbar(
        app,
        frame,
        crate::app::ScrollArea::CardGrid,
        0,
        track,
        scroll,
        content,
    );
}

/// 计算每张骨架卡片的呼吸亮度（`0.0..=1.0`），按卡片序号微错峰形成平缓波纹。
fn skeleton_wave(phase: f32, index: usize, animate: bool) -> f32 {
    if !animate {
        return 0.5;
    }
    0.5 + 0.5 * (phase * 3.6 - index as f32 * 0.42).sin()
}

/// 在标题行右端绘制轻量的旋转圆弧与「正在读取文件夹…」提示，避免大目录等待时空白无反馈。
fn draw_loading_status(app: &App, frame: &mut Frame<'_>, title_rect: Rect, animate: bool) {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    let p = &app.palette;
    let label = t!("workspace-library-loading");
    let size = app.fonts.ui_small;
    let text_w = frame.measure(FontKind::Ui, size, label);
    let spinner_gap = 18.0;
    let total_w = spinner_gap + text_w;
    if total_w + 80.0 > title_rect.w {
        return;
    }
    let left = title_rect.right() - total_w;
    let cy = title_rect.y + 20.0;
    let cx = left + 5.5;
    let radius = 4.5;
    frame.stroke(
        &[Stroke::Circle(cx, cy, radius)],
        1.3,
        p.separator,
        title_rect,
    );
    let start = if animate {
        icons::spin_turn().rem_euclid(1.0) * TAU - PI
    } else {
        -FRAC_PI_2
    };
    frame.stroke(
        &[Stroke::Arc(cx, cy, radius, start, start + 2.2)],
        1.3,
        p.text_muted,
        title_rect,
    );
    let label_rect = Rect::new(left + spinner_gap, title_rect.y + 8.0, text_w + 4.0, 24.0);
    ui_text_small(
        frame,
        app,
        label_rect.x,
        label_rect,
        label,
        p.text_muted,
        title_rect,
    );
}

/// 尚未收到目录条目时，按与真实纸张卡片一致的 5:6 网格绘制带柔和呼吸动效的骨架卡片。
fn draw_skeleton_grid(frame: &mut Frame<'_>, p: &Palette, area: Rect, phase: f32, animate: bool) {
    let grid = Grid::for_area(area);
    let count = (grid.cols * 2).clamp(4, 12);
    let ink = if p.dark {
        Color::hex(0xffffff)
    } else {
        Color::hex(0)
    };
    for index in 0..count {
        let rect = grid.card(index, 0.0);
        let clip = rect.intersect(grid.body);
        if clip.w <= 0.0 || clip.h <= 0.0 {
            continue;
        }
        let wave = skeleton_wave(phase, index, animate);
        let brush = CardBrush {
            p,
            clip,
            shadow_clip: grid.body,
            hot: false,
        };
        brush.sheet(frame, rect, p.border.alpha(0.55), R_CARD);

        let margin = (rect.w * 0.075).clamp(10.0, 22.0);
        let body = rect.inset(margin, margin);
        let inner = clip.intersect(body);
        if inner.w <= 0.0 || inner.h <= 0.0 {
            continue;
        }
        let title_h = (rect.w * 0.068).clamp(11.0, 16.0);
        let title_frac = [0.64, 0.52, 0.72, 0.58][index % 4];
        let title_bar = Rect::new(body.x, body.y + 2.0, body.w * title_frac, title_h);
        frame.rect_clipped(title_bar, ink.alpha(0.075 + 0.045 * wave), 4.5, inner);
        let body_brush = CardBrush {
            p,
            clip: inner,
            shadow_clip: grid.body,
            hot: false,
        };
        body_brush.skeleton_lines(
            frame,
            body,
            title_bar.bottom() + (rect.w * 0.06).clamp(10.0, 16.0),
            rect.w,
            wave,
            index,
        );
    }
}

const BOLD: Faux = Faux {
    bold: true,
    italic: false,
    weight: None,
};

struct CardBrush<'a> {
    p: &'a Palette,
    clip: Rect,
    shadow_clip: Rect,
    hot: bool,
}

impl CardBrush<'_> {
    fn edge(&self) -> Color {
        if self.hot {
            self.p.accent.alpha(0.65)
        } else {
            self.p.border
        }
    }

    fn sheet(&self, frame: &mut Frame<'_>, rect: Rect, edge: Color, radius: Corners) {
        let px = crate::view::writing::hairline(frame.scale());
        frame.within(self.shadow_clip, |frame| {
            crate::view::writing::paper::draw_paper_shadow(frame, self.p, rect, radius, 10.0);
        });
        frame.rect_clipped(rect, edge, radius, self.clip);
        frame.rect_clipped(rect.inset(px, px), self.p.editor_bg, radius - px, self.clip);
    }

    fn pending_page(&self, frame: &mut Frame<'_>, rect: Rect, wave: f32) {
        let margin = 8.5 * rect.w / 100.0;
        let body = rect.inset(margin, margin);
        let clip = self.clip.intersect(body);
        if clip.w <= 0.0 || clip.h <= 0.0 {
            return;
        }
        let y = body.y;
        let body_brush = CardBrush {
            p: self.p,
            clip,
            shadow_clip: self.shadow_clip,
            hot: false,
        };
        body_brush.skeleton_lines(frame, body, y + 4.0, rect.w, wave, 0);
    }

    fn skeleton_lines(
        &self,
        frame: &mut Frame<'_>,
        body: Rect,
        start_y: f32,
        card_w: f32,
        wave: f32,
        seed: usize,
    ) {
        let ink = if self.p.dark {
            Color::hex(0xffffff)
        } else {
            Color::hex(0)
        };
        let line_h = (card_w * 0.036).clamp(6.0, 9.0);
        let stride = line_h * 2.1;
        let color = ink.alpha(0.045 + 0.035 * wave);
        let patterns: [[f32; 5]; 3] = [
            [0.92, 0.84, 0.96, 0.72, 0.48],
            [0.86, 0.95, 0.78, 0.88, 0.42],
            [0.94, 0.76, 0.90, 0.68, 0.56],
        ];
        let widths = patterns[seed % patterns.len()];
        for (i, frac) in widths.into_iter().enumerate() {
            let y = start_y + i as f32 * stride;
            if y + line_h > body.bottom() {
                break;
            }
            let bar = Rect::new(body.x, y, body.w * frac, line_h);
            frame.rect_clipped(bar, color, line_h / 2.0, self.clip);
        }
    }

    fn file(&self, frame: &mut Frame<'_>, rect: Rect, name: &str, inset: bool) {
        let margin = (rect.w * 0.075).clamp(10.0, 22.0);
        let body = rect.inset(margin, margin);
        let clip = self.clip.intersect(body);
        let title_size = (rect.w * 0.065).clamp(12.0, 17.0);
        // On the home grid the name sits under the card; only papers inside folders carry it.
        let height = if inset { body.h * 0.62 } else { body.h };
        let panel = Rect::new(body.x, body.y, body.w, height.max(0.0));
        if panel.w > 0.0 && panel.h > 0.0 {
            let panel_clip = clip.intersect(panel);
            frame.rect_clipped(panel, self.p.hover, crate::theme::RADIUS_SMALL, panel_clip);
            let ext = Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .filter(|e| !e.is_empty())
                .map_or_else(|| "FILE".to_owned(), str::to_ascii_uppercase);
            let ext_size = (panel.w * 0.115).clamp(10.5, 16.0);
            let ext_text = ellipsize(frame, &ext, ext_size, (panel.w - 16.0).max(0.0));
            let ext_w = frame.measure_faux(FontKind::Ui, BOLD, ext_size, &ext_text);
            let (cx, cy) = center(panel);
            draw_file_icon(
                frame,
                self.p,
                (cx - icons::FILE_WIDTH / 2.0, cy - ext_size * 0.65),
                name,
                panel_clip,
            );
            frame.text_faux(
                FontKind::Ui,
                BOLD,
                ext_size,
                cx - ext_w * 0.5,
                cy + ext_size * 0.95,
                &ext_text,
                self.p.text_muted,
                panel_clip,
            );
        }
        if !inset {
            return;
        }
        let title = ellipsize(frame, name, title_size, (body.w - 3.0).max(0.0));
        let title_y = panel.bottom() + 9.0 + title_size;
        frame.text_faux(
            FontKind::Ui,
            BOLD,
            title_size,
            body.x,
            title_y,
            &title,
            self.p.text,
            clip,
        );
    }

    fn attachment(
        &self,
        frame: &mut Frame<'_>,
        rect: Rect,
        name: &str,
        kind: AttachmentKind,
        preview: Option<&AttachmentPreview>,
        inset: bool,
    ) {
        let margin = (rect.w * 0.075).clamp(10.0, 22.0);
        let body = rect.inset(margin, margin);
        let clip = self.clip.intersect(body);
        let title_size = (rect.w * 0.065).clamp(12.0, 17.0);
        let title = ellipsize(frame, name, title_size, (body.w - 3.0).max(0.0));

        // 卡片的文件类型在枚举目录时就已知，预览的到达只会填充这个区域。
        // On the home grid the name sits under the card; only papers inside folders carry it.
        let title_y = if kind == AttachmentKind::Json {
            let header = if inset { title_size + 10.0 } else { 0.0 };
            let panel = Rect::new(body.x, body.y + header, body.w, (body.h - header).max(0.0));
            if let Some(AttachmentPreview::Json(excerpt)) = preview {
                self.json_excerpt(frame, panel, excerpt);
            }
            body.y + title_size
        } else {
            let height = if inset { body.h * 0.62 } else { body.h };
            let panel = Rect::new(body.x, body.y, body.w, height.max(0.0));
            if let Some(AttachmentPreview::Image(pixels)) = preview {
                frame.rect_clipped(panel, self.p.hover, crate::theme::RADIUS_SMALL, clip);
                let room = panel.inset(6.0, 6.0);
                if room.w > 0.0 && room.h > 0.0 {
                    let (w, h) = (pixels.width as f32, pixels.height as f32);
                    let fit = (room.w / w).min(room.h / h);
                    let (w, h) = (w * fit, h * fit);
                    let (x, y) = center(room);
                    frame.pixels_scaled(
                        Rect::new(x - w / 2.0, y - h / 2.0, w, h),
                        pixels.width,
                        pixels.height,
                        &pixels.rgba,
                        clip,
                    );
                }
            }
            panel.bottom() + 9.0 + title_size
        };
        if !inset {
            return;
        }
        frame.text_faux(
            FontKind::Ui,
            BOLD,
            title_size,
            body.x,
            title_y,
            &title,
            self.p.text,
            clip,
        );
    }

    fn json_excerpt(&self, frame: &mut Frame<'_>, panel: Rect, excerpt: &JsonExcerpt) {
        let clip = self.clip.intersect(panel);
        if clip.w <= 0.0 || clip.h <= 0.0 {
            return;
        }
        frame.rect_clipped(panel, self.p.hover, crate::theme::RADIUS_SMALL, clip);
        let text = panel.inset(9.0, 7.0);
        let clip = clip.intersect(text);
        let size = (panel.w * 0.065).clamp(8.0, 11.0);
        let stride = size * 1.5;
        let capacity = ((text.h + stride - size) / stride).floor() as usize;
        let y_at = |i: usize| text.y + size + i as f32 * stride;
        match excerpt {
            JsonExcerpt::Fields { rows, more } => {
                use crate::view::preview::json::value_text;
                let details = Rect::new(text.x + text.w * 0.54, text.y, text.w * 0.46, text.h);
                let labels = Rect::new(text.x, text.y, (details.x - text.x - 6.0).max(0.0), text.h);
                let overflow = *more || rows.len() > capacity;
                let n = capacity
                    .saturating_sub(usize::from(overflow))
                    .min(rows.len());
                for (i, row) in rows[..n].iter().enumerate() {
                    let y = y_at(i);
                    let (value, kind) = value_text(&row.value);
                    let value_area = if row.key.is_empty() { text } else { details };
                    if !row.key.is_empty() {
                        frame.text(
                            FontKind::Mono,
                            size,
                            text.x,
                            y,
                            &row.key,
                            self.p.syntax_property,
                            clip.intersect(labels),
                        );
                    }
                    let ink = kind.map_or(self.p.text_muted, |kind| self.p.token(kind));
                    frame.text(
                        FontKind::Mono,
                        size,
                        value_area.x,
                        y,
                        &value,
                        ink,
                        clip.intersect(value_area),
                    );
                }
                if overflow && capacity > 0 {
                    frame.text(
                        FontKind::Mono,
                        size,
                        text.x,
                        y_at(n),
                        "…",
                        self.p.text_muted,
                        clip,
                    );
                }
            }
            JsonExcerpt::Source(lines) => {
                for (i, line) in lines.iter().take(capacity).enumerate() {
                    frame.text(
                        FontKind::Mono,
                        size,
                        text.x,
                        y_at(i),
                        line,
                        self.p.text_muted,
                        clip,
                    );
                }
            }
        }
    }

    fn page(&self, frame: &mut Frame<'_>, rect: Rect, lines: &[PreviewLine], show_blank: bool) {
        // iOS `Miniature`: everything scales with u = card width / 100.
        let u = rect.w / 100.0;
        let body = rect.inset(8.5 * u, 8.5 * u);
        let clip = self.clip.intersect(body);
        if clip.w <= 0.0 || clip.h <= 0.0 {
            return;
        }
        let normal = 5.9 * u;
        let mut y = body.y + normal;
        if lines.is_empty() && show_blank {
            frame.text(
                FontKind::Ui,
                normal,
                body.x,
                y,
                t!("workspace-library-blank"),
                self.p.text_muted,
                clip,
            );
        }
        for (i, line) in lines.iter().enumerate() {
            if y > clip.bottom() {
                break;
            }
            let (text, size, kind, faux, indent) = match line {
                PreviewLine::Text(s) => (s, normal, FontKind::Ui, Faux::default(), 0.0),
                PreviewLine::Heading(s) => {
                    let scale = if i == 0 { 1.3 } else { 1.12 };
                    (s, normal * scale, FontKind::Ui, BOLD, 0.0)
                }
                PreviewLine::List(s) => {
                    frame.text(FontKind::Ui, normal, body.x, y, "•", self.p.text, clip);
                    (s, normal, FontKind::Ui, Faux::default(), normal * 1.4)
                }
                PreviewLine::Task(s, done) => {
                    let side = normal * 1.05;
                    let mark = Rect::new(body.x, y - normal * 0.36 - side * 0.5, side, side);
                    crate::view::preview::markdown::draw_check(frame, self.p, mark, *done, clip);
                    (s, normal, FontKind::Ui, Faux::default(), normal * 1.6)
                }
                PreviewLine::Quote(s) => (s, normal, FontKind::Ui, Faux::default(), normal * 1.2),
                PreviewLine::Code(s) => (
                    s,
                    normal * 0.94,
                    FontKind::Mono,
                    Faux::default(),
                    normal * 0.6,
                ),
                PreviewLine::Table(table) => {
                    let top = y - normal;
                    let area = Rect::new(body.x, top, body.w, body.bottom() - top);
                    let bottom =
                        super::preview_table::draw(frame, table, area, clip, self.p, normal);
                    y = bottom + normal * 1.4;
                    continue;
                }
                PreviewLine::Rule => {
                    frame.rect_clipped(
                        Rect::new(body.x, y - normal * 0.4, body.w, 1.5),
                        self.p.border,
                        0.75,
                        clip,
                    );
                    y += normal * 1.2;
                    continue;
                }
            };
            let wrapped = crate::layout::wrap_text(text, (body.w - indent).max(1.0), |s| {
                frame.measure_faux(kind, faux, size, s)
            });
            let line_h = size * 1.4;
            // The lines of a code block share one background.
            let code = |line: Option<&PreviewLine>| matches!(line, Some(PreviewLine::Code(_)));
            let is_code = code(Some(line));
            let joins_above = is_code && i > 0 && code(lines.get(i - 1));
            let joins_below = is_code && code(lines.get(i + 1));
            let last = wrapped.len().saturating_sub(1);
            for (n, s) in wrapped.into_iter().enumerate() {
                if y > clip.bottom() {
                    break;
                }
                if is_code {
                    let top = if n == 0 && !joins_above { 3.0 } else { 0.0 };
                    let bottom = if n == last && !joins_below { 3.0 } else { 0.0 };
                    frame.rect_clipped(
                        Rect::new(body.x, y - size, body.w, line_h),
                        self.p.hover,
                        [top, top, bottom, bottom],
                        clip,
                    );
                }
                if matches!(line, PreviewLine::Quote(_)) {
                    frame.rect_clipped(
                        Rect::new(body.x, y - size, 2.0, line_h),
                        self.p.text,
                        1.0,
                        clip,
                    );
                }
                frame.text_faux(
                    kind,
                    faux,
                    size,
                    body.x + indent,
                    y,
                    s,
                    if faux.bold {
                        self.p.text
                    } else {
                        self.p.text.alpha(0.72)
                    },
                    clip,
                );
                y += line_h;
            }
            if !joins_below {
                y += normal * 0.48;
            }
        }
    }

    /// 文件夹后板、逐张展开的叠纸和折下的前袋；名称画在卡片下方。
    fn folder<'a>(
        &self,
        frame: &mut Frame<'_>,
        rect: Rect,
        info: Option<&FolderPreview>,
        pose: FolderPose,
        icon: crate::app::workspace::writing::FolderIcon,
        attachment: impl Fn(&Path) -> Option<&'a AttachmentPreview>,
    ) {
        let (back_top, back_bottom, front_top, front_bottom) = if self.p.dark {
            (0x34363A, 0x2E3034, 0x46494E, 0x3E4146)
        } else {
            (0xDDE0E5, 0xE4E7EB, 0xFAFBFC, 0xF1F3F5)
        };
        // 背板和前袋轮廓来自 Quiet MD home_folder.rs；MIT 署名见 NOTICE。
        let base = Rect::new(rect.x, rect.y + pose.lift(), rect.w, rect.h);
        let back = folder_outline(
            base,
            0.0,
            0.06 * rect.h,
            0.0,
            0.4 * rect.w,
            [-22.0, -6.0, -2.0, 14.0],
        );
        frame.polygon_gradient(
            &back,
            (base.y, Color::hex(back_top)),
            (base.bottom(), Color::hex(back_bottom)),
            self.clip,
        );

        if let Some(info) = info
            && let Some(card) = &info.front
        {
            for i in (0..info.papers).rev() {
                let (dx, top, angle) = pose.paper(i, rect.w, rect.h);
                let sheet = Rect::new(
                    rect.x + rect.w * 0.10 + dx,
                    rect.y + top,
                    rect.w * 0.8,
                    rect.h * 0.64,
                );
                let note = matches!(card.content, CardContent::Note(_));
                self.tilted_sheet(frame, sheet, angle, info.seeds[i], i != 0 && note);
                if i == 0 {
                    if let CardContent::Note(lines) = &card.content {
                        self.page(frame, sheet, lines, false);
                    } else if let CardContent::Attachment(kind) = card.content
                        && let Some(preview) = attachment(&card.path)
                    {
                        self.attachment(frame, sheet, &card.name, kind, Some(preview), true);
                    } else {
                        self.file(frame, sheet, &card.name, true);
                    }
                }
            }
        }

        if let Some([ax, ay, aw, ah]) = pose.arrival {
            let arriving = Rect::new(rect.x + ax, rect.y + ay, aw, ah);
            self.tilted_sheet(frame, arriving, 0.0, 42, true);
        }

        let lean = rect.h * (0.03 * pose.flap + 0.045 * pose.mouth + 0.05 * pose.dip);
        let left = 0.42 * rect.h + lean;
        let right = 0.47 * rect.h + lean;
        let front = folder_outline(
            base,
            left,
            right,
            -3.0 * pose.flap - 7.0 * pose.mouth,
            0.44 * rect.w,
            [-16.0, 6.0, 6.0, 26.0],
        );
        let lift = -pose.lift() / 4.0;
        let shadow_y = base.y + right + 10.0;
        let shadow = Rect::new(
            base.x + 6.0,
            shadow_y,
            (base.w - 12.0).max(0.0),
            (base.bottom() - shadow_y).max(0.0),
        );
        if shadow.w > 0.0 && shadow.h > 0.0 {
            let shadow_color = Color::hex(0).alpha(if self.p.dark {
                0.40
            } else {
                0.10 + 0.04 * lift
            });
            frame.within(self.shadow_clip, |frame| {
                frame.shadow(
                    shadow,
                    14.0,
                    14.0 + 10.0 * lift,
                    8.0 + 4.0 * lift,
                    shadow_color,
                    None,
                )
            });
        }
        let top = base.y + left;
        frame.polygon_gradient(
            &front,
            (top, Color::hex(front_top)),
            (base.bottom(), Color::hex(front_bottom)),
            self.clip,
        );
        let line = |(a, b): (&(f32, f32), &(f32, f32))| Stroke::Line(a.0, a.1, b.0, b.1);
        let hair: Vec<_> = front
            .iter()
            .zip(front.iter().cycle().skip(1))
            .map(line)
            .collect();
        frame.stroke(&hair, 1.0, self.p.paper_tokens().border, self.clip);
        frame.stroke(
            &hair[..26],
            1.2,
            Color::hex(0xffffff).alpha(if self.p.dark {
                0.18
            } else {
                0.85 + 0.15 * pose.flap.clamp(0.0, 1.0)
            }),
            self.clip,
        );

        // Optional non-default folder icon on the front flap (§4.4.1).
        if icon != crate::app::workspace::writing::FolderIcon::Folder {
            let icon_size = (rect.w * 0.12).clamp(14.0, 24.0);
            let icon_inset = rect.w * 0.085;
            let icon_fg = self.p.text_muted;
            icons::ui(
                frame,
                icon.ui_icon(),
                (
                    rect.x + icon_inset + icon_size * 0.5,
                    base.bottom() - icon_inset - icon_size * 0.5,
                ),
                icon_size,
                icon_fg,
                self.clip,
            );
        }
    }

    fn folder_button(
        &self,
        frame: &mut Frame<'_>,
        rect: Rect,
        target: LibraryTarget,
        hover: Hover,
        reveal: f32,
    ) {
        frame.within(self.clip, |frame| {
            frame.with_opacity(reveal, |frame| {
                frame.shadow(
                    rect,
                    14.0,
                    7.0,
                    2.0,
                    Color::hex(0).alpha(0.15),
                    Some(frame.covered(rect, 14.0)),
                );
                let fill = if hover == Hover::Library(target) {
                    over(self.p.popup_bg, self.p.hover)
                } else {
                    self.p.popup_bg
                };
                frame.rect_clipped(rect, fill, 14.0, self.clip);
                let at = center(rect);
                match target {
                    LibraryTarget::NewInFolder(_) => icons::plus(
                        frame,
                        at,
                        15.0 * (0.7 + 0.3 * reveal),
                        self.p.text,
                        self.clip,
                    ),
                    LibraryTarget::FolderMenu(_) => icons::more(frame, at, self.p.text, self.clip),
                    _ => {}
                }
            })
        });
    }

    fn tilted_sheet(&self, frame: &mut Frame<'_>, rect: Rect, angle: f32, seed: u64, sketch: bool) {
        let (cx, cy) = center(rect);
        let (s, c) = angle.sin_cos();
        let turn = |(x, y)| {
            let (dx, dy) = (x - cx, y - cy);
            (cx + c * dx - s * dy, cy + s * dx + c * dy)
        };
        frame.within(self.clip, |frame| {
            frame.shadow(
                rect,
                10.0,
                10.0,
                3.0,
                Color::hex(0).alpha(if self.p.dark { 0.30 } else { 0.07 }),
                Some(frame.covered(rect.inset(3.0, 3.0), 9.0)),
            )
        });
        rounded_surface(
            frame,
            rect.inset(-0.5, -0.5),
            Corners::all(10.5),
            self.p.text.alpha(0.08),
            self.clip,
            turn,
        );
        rounded_surface(
            frame,
            rect,
            Corners::all(10.0),
            self.p.popup_bg,
            self.clip,
            turn,
        );
        if !sketch || rect.w <= 24.0 {
            return;
        }
        // Quiet MD's seed-based sketches for the papers behind the real preview.
        let mut rng = seed.max(1);
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng % 1000) as f32 / 1000.0
        };
        let (x, full) = (rect.x + 12.0, rect.w - 24.0);
        let len = full * (0.42 + 0.3 * next());
        let title = Rect::new(x, rect.y + 14.0, len, 4.0);
        rounded_surface(
            frame,
            title,
            Corners::all(2.0),
            self.p.text.alpha(0.55),
            self.clip,
            turn,
        );
        let mut y = rect.y + 30.0;
        while y < rect.bottom() - 14.0 {
            let len = if next() < 0.2 {
                full * (0.3 + 0.3 * next())
            } else {
                full * (0.72 + 0.28 * next())
            };
            rounded_surface(
                frame,
                Rect::new(x, y - 1.5, len, 3.0),
                Corners::all(1.5),
                self.p.text.alpha(0.10),
                self.clip,
                turn,
            );
            y += 8.5;
        }
    }
}

/// 上沿的台阶沿 Quiet MD 的曲线；每条水平扫描线只覆盖一个区间。
fn folder_outline(
    rect: Rect,
    left: f32,
    right: f32,
    inset: f32,
    step: f32,
    controls: [f32; 4],
) -> Vec<(f32, f32)> {
    let w = rect.w;
    let h = rect.h;
    let r = 18.0_f32.min(w * 0.12).min(h * 0.12);
    let unit = (w / 190.0).min(1.0);
    let [from, c1, c2, to] = controls.map(|v| step + v * unit);
    let mut points = Vec::with_capacity(45);
    let mut curve = |[a, b, c, d]: [(f32, f32); 4]| {
        points.extend((0..=8).map(|i| {
            let t = i as f32 / 8.0;
            let s = 1.0 - t;
            let mix = |a, b, c, d| {
                s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d
            };
            (
                rect.x + mix(a.0, b.0, c.0, d.0),
                rect.y + mix(a.1, b.1, c.1, d.1),
            )
        }));
    };
    let quad = |start: (f32, f32), ctrl: (f32, f32), end: (f32, f32)| {
        let control = |(x, y): (f32, f32)| ((x + 2.0 * ctrl.0) / 3.0, (y + 2.0 * ctrl.1) / 3.0);
        [start, control(start), control(end), end]
    };
    curve(quad((inset, left + r), (inset, left), (inset + r, left)));
    curve([(from, left), (c1, left), (c2, right), (to, right)]);
    curve(quad(
        (w - inset - r, right),
        (w - inset, right),
        (w - inset, right + r),
    ));
    curve(quad((w, h - r), (w, h), (w - r, h)));
    curve(quad((r, h), (0.0, h), (0.0, h - r)));
    points
}

/// 用变形后的凸圆角轮廓绘制纸张，不变更卡片的点击区域。
fn rounded_surface(
    frame: &mut Frame<'_>,
    rect: Rect,
    radius: Corners,
    color: Color,
    clip: Rect,
    map: impl Fn((f32, f32)) -> (f32, f32),
) {
    use std::f32::consts::FRAC_PI_2;
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let [tl, tr, br, bl] = radius.to_array();
    let centers = [
        (rect.right() - tr, rect.y + tr, tr),
        (rect.right() - br, rect.bottom() - br, br),
        (rect.x + bl, rect.bottom() - bl, bl),
        (rect.x + tl, rect.y + tl, tl),
    ];
    let outline: [(f32, f32); 24] = std::array::from_fn(|i| {
        let (x, y, r) = centers[i / 6];
        let angle = ((i / 6) as f32 - 1.0 + (i % 6) as f32 / 5.0) * FRAC_PI_2;
        let (s, c) = angle.sin_cos();
        map((x + r * c, y + r * s))
    });
    frame.polygon(&outline, color, clip);
}

pub(in crate::view) fn home_icon(
    frame: &mut Frame<'_>,
    center: (f32, f32),
    color: Color,
    clip: Rect,
) {
    icons::ui(frame, icons::UiIcon::Home, center, 15.0, color, clip);
}

pub(in crate::view) fn draw_card_drag(app: &App, frame: &mut Frame<'_>) {
    let Some(drag) = app.library.card_drag.as_ref().filter(|d| d.started) else {
        return;
    };
    let p = &app.palette;
    let [x, y, w, h] = drag.rect.p;
    let rect = Rect::new(x, y, w, h);
    let area = app.layout.window;
    let radius = 10.0;
    let covered = frame.covered(rect, radius);
    frame.shadow(
        rect,
        radius,
        14.0,
        5.0,
        Color::hex(0).alpha(if p.dark { 0.42 } else { 0.16 }),
        Some(covered),
    );
    if drag.is_folder {
        frame.rounded(rect, p.popup_bg, radius);
        let outline = icons::rounded_outline(
            rect.x + 0.5,
            rect.y + 0.5,
            rect.w - 1.0,
            rect.h - 1.0,
            radius,
        );
        frame.stroke(&outline, 1.0, p.chrome_border(), area);
        let cy = icon_center_y(app, rect, app.fonts.ui);
        icons::folder(
            frame,
            (rect.x + 12.0, (cy - 6.0).round()),
            false,
            p.folder,
            rect,
        );
        let text_x = rect.x + 34.0;
        let text_w = (rect.right() - 12.0 - text_x).max(0.0);
        let label = ellipsize(frame, &drag.name, app.fonts.ui, text_w);
        ui_text(frame, app, text_x, rect, &label, p.text, rect);
    } else {
        let brush = CardBrush {
            p,
            clip: area,
            shadow_clip: area,
            hot: false,
        };
        brush.tilted_sheet(frame, rect, 0.0, drag.seed, true);
    }
}
