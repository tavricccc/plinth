//! The library: the folders as chips, the notes as cards, and the way from one folder to another.

use std::path::Path;

use dayleaf_i18n::t;
use dayleaf_markdown::daily::DateKey;

use super::*;
use crate::app::workspace::library::{
    AttachmentPreview, Attachments, Card, CardContent, Grid, IncomingLayer, JsonExcerpt,
    LibraryTarget, NavDirection, OutgoingLayer, PreviewLine,
};
use crate::app::workspace::writing::{WritingArea, diary_day_of, local_today};
use crate::view::writing::bold_text;
use crate::view::writing::page::{HeadTools, SMALL, TEXT, draw_none, draw_title, margin};
use crate::view::writing::tiles::truncate_to_width;

/// Size of the name of the page.
const TITLE: f32 = 26.0;
const CHIP_ICON: f32 = 17.0;
const CHIP_PAD: f32 = 14.0;
/// Space around what a card says, and the height of one line of it.
const CARD_PAD: f32 = 18.0;
const LINE: f32 = 21.0;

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
    measure_chips(frame, &mut app.library.cards);

    if app.library.transition.is_some() {
        draw_transition(app, frame, area, root.as_deref());
        return;
    }

    app.hits.library = draw_live(app, frame, area, root.as_deref(), true);
    draw_grid_scrollbar(app, frame);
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
                let page = Page {
                    folder: old.folder.as_deref(),
                    cards: &old.cards,
                    attachments: &old.attachments,
                    error: old.error.as_deref(),
                    scroll: old.scroll,
                    loading: false,
                };
                draw_page(app, frame, area, root, &page, false);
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
            draw_live(app, frame, area, root, false);
        }
        return;
    }

    // 目录项已就绪：正式起表（保证第一动画帧严格从 t = 0 开始平滑加速）。
    if let Some(transition) = app.library.transition.as_mut() {
        transition.start_now();
    }

    let grid = Grid::new(area, &app.library.cards);
    let scroll = app.library.scroll.min(grid.max_scroll());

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
    app.hits.library = (grid.visible(scroll))
        .map(|index| {
            let clip = grid.card(index, scroll).intersect(grid.body);
            (clip, LibraryTarget::Card(index))
        })
        .collect();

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
        draw_live(app, frame, area, root, false);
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

/// A folder as it is, or as it was before going to another one.
struct Page<'a> {
    folder: Option<&'a Path>,
    cards: &'a [Card],
    attachments: &'a Attachments,
    error: Option<&'a str>,
    scroll: f32,
    loading: bool,
}

/// Give each chip the width of its folder icon, name and count.
fn measure_chips(frame: &mut Frame<'_>, cards: &mut [Card]) {
    for card in cards {
        if let CardContent::Folder(count) = card.content {
            let count = count.map(|n| n.to_string()).unwrap_or_default();
            let count_w = frame.measure(FontKind::Ui, SMALL, &count);
            let name = frame.measure(FontKind::Ui, TEXT, &card.name).min(220.0);
            let gap = if count.is_empty() { 0.0 } else { 7.0 };
            card.chip_w = (CHIP_PAD * 2.0 + CHIP_ICON + 9.0 + name + gap + count_w).ceil() + 1.0;
        }
    }
}

fn draw_live(
    app: &App,
    frame: &mut Frame<'_>,
    area: Rect,
    root: Option<&Path>,
    live: bool,
) -> Vec<(Rect, LibraryTarget)> {
    let library = &app.library;
    let page = Page {
        folder: library.folder.as_deref(),
        cards: &library.cards,
        attachments: &library.attachments,
        error: library.error.as_deref(),
        scroll: library.scroll,
        loading: library.loading_visual(),
    };
    draw_page(app, frame, area, root, &page, live)
}

/// Draw a page and tell where its buttons and cards are. A page that is not `live` is a picture for
/// the way to another folder: nothing in it follows the pointer.
fn draw_page(
    app: &App,
    frame: &mut Frame<'_>,
    area: Rect,
    root: Option<&Path>,
    page: &Page<'_>,
    live: bool,
) -> Vec<(Rect, LibraryTarget)> {
    let p = &app.palette;
    let grid = Grid::new(area, page.cards);
    let scroll = page.scroll.min(grid.max_scroll());
    let today = local_today();
    let phase = if live && app.animations_on() {
        Some(app.library.loading_phase())
    } else {
        None
    };
    let mut hits = Vec::new();

    frame.within(area, |frame| {
        draw_head(app, frame, area, root, page.folder, &mut hits);
        if page.cards.is_empty() {
            if page.loading {
                draw_skeleton(frame, p, area, phase);
                return;
            }
            let said = page.error.map_or_else(
                || t!("writing-notes-none").to_owned(),
                |error| t!("workspace-library-failed", error = error),
            );
            let said = ellipsize(frame, &said, TEXT, grid.body.w);
            draw_none(app, frame, grid.body.x, grid.body.y + 2.0, &said, grid.body);
            return;
        }
        for index in grid.visible(scroll) {
            let card = &page.cards[index];
            let mut rect = grid.card(index, scroll);
            if live && app.library.card_dragging(&card.path) {
                let corners = if card.is_folder() { R_FOLDER } else { R_CARD };
                frame.rect_clipped(rect, p.ink_wash(), corners, grid.body);
                continue;
            }
            let target = LibraryTarget::Card(index);
            hits.push((rect.intersect(grid.body), target));
            if live {
                let [dx, dy] = app.library.card_offset(&card.path);
                (rect.x, rect.y) = (rect.x + dx, rect.y + dy);
            }
            let brush = CardBrush {
                p,
                clip: rect.intersect(grid.body),
                hot: live && app.pointer.hover == Hover::Library(target),
            };
            if let CardContent::Folder(count) = card.content {
                let icon = folder_icon_of(app, root, &card.path);
                let takes = live && app.library.drop_over_folder() == Some(card.path.as_path());
                brush.folder(
                    frame,
                    app.active_accent(),
                    rect,
                    &card.name,
                    count,
                    icon,
                    takes,
                );
            } else {
                let picture = page.attachments.get(&card.path).map(std::sync::Arc::as_ref);
                brush.note(
                    frame,
                    rect,
                    card,
                    picture,
                    today,
                    skeleton_wave(phase, index),
                );
            }
        }
    });
    hits
}

/// Draw the name of the page, the folder around it, and the button for a new note.
fn draw_head(
    app: &App,
    frame: &mut Frame<'_>,
    area: Rect,
    root: Option<&Path>,
    folder: Option<&Path>,
    hits: &mut Vec<(Rect, LibraryTarget)>,
) {
    let p = &app.palette;
    let home = || {
        if app.writing_workspace() {
            WritingArea::Notes.title().to_owned()
        } else {
            t!("workspace-library-home").to_owned()
        }
    };
    let name_of = |folder: &Path| {
        if Some(folder) == root {
            home()
        } else {
            dayleaf_editor::display_name(folder).into_owned()
        }
    };
    let add = HeadTools::new(area).icon(app, frame, icons::UiIcon::Plus);
    hits.push((add, LibraryTarget::CreateNote));

    let name = folder.map_or_else(home, name_of);
    let (left, right) = (area.x + margin(area), add.x - 12.0);
    let parent = folder
        .filter(|folder| Some(*folder) != root)
        .and_then(Path::parent);
    let Some(parent) = parent else {
        let name = truncate_to_width(frame, FontKind::Ui, TITLE, &name, right - left);
        draw_title(app, frame, area, &name, "");
        return;
    };
    let baseline = area.y + 24.0;
    let around = truncate_to_width(
        frame,
        FontKind::Ui,
        TITLE,
        &name_of(parent),
        (right - left) * 0.4,
    );
    let w = frame.measure(FontKind::Ui, TITLE, &around);
    let back = Rect::new(left - 6.0, area.y - 3.0, w + 12.0, 36.0);
    let (x, y) = app.page_mouse();
    let ink = if back.contains(x, y) {
        p.text
    } else {
        p.text_muted
    };
    frame.text(FontKind::Ui, TITLE, left, baseline, &around, ink, area);
    hits.push((back, LibraryTarget::Parent));
    let at = (left + w + 16.0, baseline - 8.5);
    icons::chevron(
        frame,
        at,
        9.0,
        crate::icons::Direction::Right,
        p.text_dim,
        area,
    );
    let x = left + w + 32.0;
    let name = truncate_to_width(frame, FontKind::Ui, TITLE, &name, (right - x).max(0.0));
    bold_text(frame, TITLE, x, baseline, &name, p.text, area);
}

/// What the bottom of a note card says: when it was changed, or for a day how far away it is.
fn card_words(card: &Card, today: DateKey) -> (String, String) {
    if let CardContent::TodayDiary(day) = card.content {
        return (day.name_zh_tw(today), day.relative_label_zh_tw(today));
    }
    if let Some(day) = diary_day_of(&card.path) {
        return (day.name_zh_tw(today), day.relative_label_zh_tw(today));
    }
    let changed = card.modified.map(|secs| modified_label(secs, today));
    (card.name.clone(), changed.unwrap_or_default())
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

fn folder_icon_of(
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

/// How bright the card at `index` of a page that is being read is, from 0 to 1.
fn skeleton_wave(phase: Option<f32>, index: usize) -> f32 {
    phase.map_or(0.5, |phase| {
        0.5 + 0.5 * (phase * 3.6 - index as f32 * 0.42).sin()
    })
}

/// Draw empty cards while the folder is read.
fn draw_skeleton(frame: &mut Frame<'_>, p: &Palette, area: Rect, phase: Option<f32>) {
    let grid = Grid::of_notes(area, 6);
    for index in grid.visible(0.0) {
        let rect = grid.card(index, 0.0);
        let ground = p
            .paper_tokens()
            .card_bg
            .alpha(0.5 + 0.5 * skeleton_wave(phase, index));
        frame.rect_clipped(rect, ground, R_CARD, grid.body);
    }
}

struct CardBrush<'a> {
    p: &'a Palette,
    clip: Rect,
    hot: bool,
}

impl CardBrush<'_> {
    #[allow(clippy::too_many_arguments)]
    fn folder(
        &self,
        frame: &mut Frame<'_>,
        accent: dayleaf_theme::Accent,
        rect: Rect,
        name: &str,
        count: Option<usize>,
        icon: crate::app::workspace::writing::FolderIcon,
        takes: bool,
    ) {
        let (fill, ink, quiet) = if takes {
            (accent.fill, accent.on_fill, accent.on_fill)
        } else {
            (accent.soft, accent.text, self.p.text_muted)
        };
        frame.rect_clipped(rect, fill, R_FOLDER, self.clip);
        if self.hot && !takes {
            frame.rect_clipped(rect, self.p.ink_wash(), R_FOLDER, self.clip);
        }
        let middle = center(rect).1;
        let mut x = rect.x + CHIP_PAD;
        let at = (x + CHIP_ICON * 0.5, middle);
        icons::ui(frame, icon.ui_icon(), at, CHIP_ICON, ink, self.clip);
        x += CHIP_ICON + 9.0;
        let count = count.map(|n| n.to_string()).unwrap_or_default();
        let count_w = frame.measure(FontKind::Ui, SMALL, &count);
        let end = rect.right() - CHIP_PAD - count_w;
        let gap = if count.is_empty() { 0.0 } else { 6.0 };
        let name = truncate_to_width(frame, FontKind::Ui, TEXT, name, end - gap - x);
        frame.text(FontKind::Ui, TEXT, x, middle + 5.4, &name, ink, self.clip);
        frame.text(
            FontKind::Ui,
            SMALL,
            end,
            middle + 5.0,
            &count,
            quiet,
            self.clip,
        );
    }

    /// Draw a note, or another file, as its name, what is in it, and when it was changed.
    fn note(
        &self,
        frame: &mut Frame<'_>,
        rect: Rect,
        card: &Card,
        picture: Option<&AttachmentPreview>,
        today: DateKey,
        wave: f32,
    ) {
        let (p, clip) = (self.p, self.clip);
        frame.rect_clipped(rect, p.paper_tokens().card_bg, R_CARD, clip);
        if self.hot {
            frame.rect_clipped(rect, p.ink_wash(), R_CARD, clip);
        }
        let (name, words) = card_words(card, today);
        let (x, w) = (rect.x + CARD_PAD, (rect.w - 2.0 * CARD_PAD).max(0.0));
        let name = truncate_to_width(frame, FontKind::Ui, 16.0, &name, w);
        bold_text(frame, 16.0, x, rect.y + 33.0, &name, p.text, clip);
        let foot = rect.bottom() - 17.0;
        frame.text(FontKind::Ui, SMALL, x, foot, &words, p.text_muted, clip);

        let inside = Rect::new(x, rect.y + 44.0, w, LINE * 4.0);
        match (&card.content, picture) {
            (CardContent::Note(lines), _) => self.excerpt(frame, inside, lines, &card.name),
            (CardContent::TodayDiary(_), _) => {
                let hint = [PreviewLine::Text(t!("writing-diary-hint").to_owned())];
                self.excerpt(frame, inside, &hint, &card.name);
            }
            (CardContent::PendingNote, _) => {
                for (row, share) in [0.92, 0.84, 0.56].into_iter().enumerate() {
                    let y = inside.y + 7.0 + row as f32 * LINE;
                    let bar = Rect::new(x, y, w * share, 7.0);
                    let ink = p.text.alpha(0.04 + 0.03 * wave);
                    frame.rect_clipped(bar, ink, crate::theme::R_BUD, clip);
                }
            }
            (_, Some(AttachmentPreview::Image(pixels))) => {
                let room = Rect::new(x, inside.y + 4.0, w, inside.h - 8.0);
                let (pw, ph) = (pixels.width as f32, pixels.height as f32);
                let fit = (room.w / pw).min(room.h / ph);
                frame.pixels_scaled(
                    Rect::new(room.x, room.y, pw * fit, ph * fit),
                    pixels.width,
                    pixels.height,
                    &pixels.rgba,
                    clip,
                );
            }
            (_, Some(AttachmentPreview::Json(excerpt))) => self.json(frame, inside, excerpt),
            _ => {}
        }
    }

    /// Draw the first four lines of a note; the last one fades when there is more.
    fn excerpt(&self, frame: &mut Frame<'_>, area: Rect, lines: &[PreviewLine], name: &str) {
        let clip = self.clip.intersect(area);
        let mut row = 0;
        for (i, line) in lines.iter().enumerate() {
            let table;
            let text = match line {
                // The name is over it already.
                PreviewLine::Heading(s) if i == 0 && s == name => continue,
                PreviewLine::Rule => continue,
                PreviewLine::Table(t) => {
                    table = t.rows.first().map(|row| row.join("  ")).unwrap_or_default();
                    &table
                }
                PreviewLine::Text(s)
                | PreviewLine::Heading(s)
                | PreviewLine::List(s)
                | PreviewLine::Task(s, _)
                | PreviewLine::Quote(s)
                | PreviewLine::Code(s) => s,
            };
            let wrapped =
                crate::layout::wrap_text(text, area.w, |s| frame.measure(FontKind::Ui, SMALL, s));
            for line in wrapped {
                if row == 4 {
                    self.fade_last_line(frame, area, clip);
                    return;
                }
                let y = area.y + row as f32 * LINE + 15.0;
                frame.text(
                    FontKind::Ui,
                    SMALL,
                    area.x,
                    y,
                    line,
                    self.p.text_muted,
                    clip,
                );
                row += 1;
            }
        }
    }

    fn fade_last_line(&self, frame: &mut Frame<'_>, area: Rect, clip: Rect) {
        let (top, bottom) = (area.bottom() - LINE * 1.2, area.bottom());
        let corners = [
            (area.x, top),
            (area.right(), top),
            (area.right(), bottom),
            (area.x, bottom),
        ];
        let ground = if self.hot {
            over(self.p.paper_tokens().card_bg, self.p.ink_wash())
        } else {
            self.p.paper_tokens().card_bg
        };
        frame.polygon_gradient(&corners, (top, ground.alpha(0.0)), (bottom, ground), clip);
    }

    fn json(&self, frame: &mut Frame<'_>, area: Rect, excerpt: &JsonExcerpt) {
        const SIZE: f32 = 11.5;
        let p = self.p;
        let clip = self.clip.intersect(area);
        let y_at = |i: usize| area.y + 14.0 + i as f32 * LINE;
        match excerpt {
            JsonExcerpt::Fields { rows, more } => {
                use crate::view::preview::json::value_text;
                let details = Rect::new(area.x + area.w * 0.5, area.y, area.w * 0.5, area.h);
                let labels = Rect::new(area.x, area.y, area.w * 0.5 - 6.0, area.h);
                let shown = if *more || rows.len() > 4 { 3 } else { 4 };
                for (i, row) in rows.iter().take(shown).enumerate() {
                    let (value, kind) = value_text(&row.value);
                    let place = if row.key.is_empty() { area } else { details };
                    let (ink, key_clip) = (p.syntax_property, clip.intersect(labels));
                    frame.text(
                        FontKind::Mono,
                        SIZE,
                        area.x,
                        y_at(i),
                        &row.key,
                        ink,
                        key_clip,
                    );
                    let ink = kind.map_or(p.text_muted, |kind| p.token(kind));
                    let value_clip = clip.intersect(place);
                    frame.text(
                        FontKind::Mono,
                        SIZE,
                        place.x,
                        y_at(i),
                        &value,
                        ink,
                        value_clip,
                    );
                }
                if shown == 3 {
                    frame.text(
                        FontKind::Mono,
                        SIZE,
                        area.x,
                        y_at(3),
                        "…",
                        p.text_muted,
                        clip,
                    );
                }
            }
            JsonExcerpt::Source(lines) => {
                for (i, line) in lines.iter().take(4).enumerate() {
                    frame.text(
                        FontKind::Mono,
                        SIZE,
                        area.x,
                        y_at(i),
                        line,
                        p.text_muted,
                        clip,
                    );
                }
            }
        }
    }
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
    crate::view::writing::paper::draw_floating(frame, p, rect, R_FOLDER);
    let icon = if drag.is_folder {
        icons::UiIcon::Folder
    } else {
        WritingArea::Notes.icon()
    };
    let at = (rect.x + CHIP_PAD + CHIP_ICON * 0.5, center(rect).1);
    icons::ui(frame, icon, at, CHIP_ICON, p.text_muted, rect);
    let x = rect.x + CHIP_PAD + CHIP_ICON + 9.0;
    let name = truncate_to_width(
        frame,
        FontKind::Ui,
        TEXT,
        &drag.name,
        rect.right() - 12.0 - x,
    );
    frame.text(
        FontKind::Ui,
        TEXT,
        x,
        center(rect).1 + 5.4,
        &name,
        p.text,
        rect,
    );
}
