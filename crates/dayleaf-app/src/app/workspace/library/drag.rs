//! Dragging a note or a folder of the library: into another folder, or to another place among its
//! own kind.
//! Ported and adapted from Quiet MD (`folder_card.rs`, revision 2450b5b6).
//! Copyright (c) 2026 s1dashu, MIT; see the repository NOTICE.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::{CardContent, Grid};
use crate::app::animation::spring::Spring;
use crate::app::{App, Rect};

const DRAG_THRESHOLD: f32 = 5.0;
/// Size of what the pointer carries.
const CARRIED_W: f32 = 200.0;
const CARRIED_H: f32 = 40.0;
const EDGE_MARGIN: f32 = 48.0;
const EDGE_SPEED: f32 = 600.0;

#[derive(Clone)]
struct SlotItem {
    path: PathBuf,
    /// Unscrolled card rectangle in editor coordinates (`y + initial_scroll`).
    rect: Rect,
}

impl SlotItem {
    fn at(&self, scroll: f32) -> Rect {
        let r = self.rect;
        Rect::new(r.x, r.y - scroll, r.w, r.h)
    }
}

pub(crate) struct LibraryCardDrag {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) is_folder: bool,
    start: (f32, f32),
    at: (f32, f32),
    pub(crate) started: bool,
    pub(crate) returning: bool,
    /// Where along its width it was taken, from 0 to 1.
    grab: f32,
    origin_content: Rect,
    pub(crate) rect: Spring<4>,
    /// The places of the notes when a note is dragged, of the folders when it is a folder.
    slots: Vec<SlotItem>,
    /// The folders it can be dropped into.
    folders: Vec<SlotItem>,
    pub(crate) source: usize,
    pub(crate) target: usize,
    pub(crate) over: Option<PathBuf>,
    last: Option<Instant>,
}

impl LibraryCardDrag {
    fn slot_rect(&self, index: usize, scroll: f32) -> Rect {
        self.slots[index].at(scroll)
    }

    fn rest_rect(&self, scroll: f32) -> [f32; 4] {
        let o = Rect::new(
            self.origin_content.x,
            self.origin_content.y - scroll,
            self.origin_content.w,
            self.origin_content.h,
        );
        let w = CARRIED_W.min(o.w);
        let x = o.x + (o.w - w) / 2.0;
        let y = o.y + (o.h - CARRIED_H) / 2.0;
        [x, y, w, CARRIED_H]
    }

    fn drag_order(&self) -> Vec<&Path> {
        let mut order: Vec<&Path> = self
            .slots
            .iter()
            .map(|s| s.path.as_path())
            .filter(|p| *p != self.path.as_path())
            .collect();
        order.insert(self.target.min(order.len()), self.path.as_path());
        order
    }

    fn aim_reorder(&self, at: (f32, f32), scroll: f32) -> (Option<PathBuf>, Option<usize>) {
        // A folder leaves its edges to the folders that want to go beside it.
        let inset = if self.is_folder { 0.25 } else { 0.0 };
        let into = self.folders.iter().find(|folder| {
            let b = folder.at(scroll).inset(folder.rect.w * inset, 0.0);
            b.contains(at.0, at.1)
        });
        if let Some(folder) = into {
            return (Some(folder.path.clone()), None);
        }
        let order = self.drag_order();
        let placed = (0..self.slots.len()).map(|i| (i, self.slot_rect(i, scroll)));
        let away =
            |r: Rect| (at.0 - (r.x + r.w * 0.5)).powi(2) + (at.1 - (r.y + r.h * 0.5)).powi(2);
        let hit = placed.clone().find(|(_, b)| b.contains(at.0, at.1));
        let nearest = || placed.min_by(|(_, a), (_, b)| away(*a).total_cmp(&away(*b)));
        let Some((k, b)) = hit.or_else(nearest) else {
            return (None, None);
        };
        let Some(&occupant) = order.get(k).filter(|&&o| o != self.path.as_path()) else {
            return (None, None);
        };
        let rx = ((at.0 - b.x) / b.w.max(1.0)).clamp(0.0, 1.0);
        let Some(j) = order
            .iter()
            .filter(|&&o| o != self.path.as_path())
            .position(|&o| o == occupant)
        else {
            return (None, None);
        };
        let after = rx >= 0.5;
        (None, Some(j + usize::from(after)))
    }
}

impl super::Library {
    pub(crate) fn has_card_drag(&self) -> bool {
        self.card_drag.is_some()
    }

    pub(crate) fn card_dragging(&self, path: &Path) -> bool {
        self.card_drag
            .as_ref()
            .is_some_and(|d| d.started && d.path == path)
    }

    pub(crate) fn drop_over_folder(&self) -> Option<&Path> {
        self.card_drag
            .as_ref()
            .filter(|d| d.started && !d.returning)
            .and_then(|d| d.over.as_deref())
    }
}

impl App {
    pub(super) fn arm_library_card_drag(&mut self, index: usize, at: (f32, f32)) {
        let Some(card) = self.library.cards.get(index) else {
            return;
        };
        let grid = Grid::new(self.layout.editor, &self.library.cards);
        let scroll = self.library.scroll.min(grid.max_scroll());
        let is_folder = card.is_folder();
        let origin = grid.card(index, scroll);
        let origin_content = Rect::new(origin.x, origin.y + scroll, origin.w, origin.h);
        let grab = ((at.0 - origin.x) / origin.w.max(1.0)).clamp(0.0, 1.0);
        let places = |folders: bool| -> Vec<SlotItem> {
            (self.library.cards.iter().enumerate())
                .filter(|(_, c)| c.is_folder() == folders)
                .map(|(i, c)| SlotItem {
                    path: c.path.clone(),
                    rect: grid.card(i, 0.0),
                })
                .collect()
        };
        let slots = places(is_folder);
        let mut folders = places(true);
        folders.retain(|folder| folder.path != card.path);
        let source = slots.iter().position(|slot| slot.path == card.path);
        let source = source.unwrap_or_default();
        self.library.card_drag = Some(LibraryCardDrag {
            path: card.path.clone(),
            name: card.name.clone(),
            is_folder,
            start: at,
            at,
            started: false,
            returning: false,
            grab,
            origin_content,
            rect: Spring::new([origin.x, origin.y, origin.w, origin.h]),
            slots,
            folders,
            source,
            target: source,
            over: None,
            last: None,
        });
    }

    pub(in crate::app) fn drag_library_card(&mut self, x: f32, y: f32) {
        let Some(d) = self.library.card_drag.as_mut() else {
            return;
        };
        if d.returning {
            return;
        }
        d.at = (x, y);
        if !d.started {
            if (x - d.start.0).hypot(y - d.start.1) < DRAG_THRESHOLD {
                return;
            }
            d.started = true;
            self.library.pressed = None;
            self.library.press_shot = None;
        }

        let scroll = self.library.scroll;
        let (over, target) = {
            let Some(d) = self.library.card_drag.as_ref() else {
                return;
            };
            d.aim_reorder((x, y), scroll)
        };
        let Some(d) = self.library.card_drag.as_mut() else {
            return;
        };
        if over.is_some() {
            d.target = d.source;
        } else if let Some(t) = target {
            d.target = t;
        }
        d.over = over;
        self.request_redraw();
    }

    pub(in crate::app) fn release_library_card(&mut self) -> bool {
        let Some(drag) = self.library.card_drag.as_ref() else {
            return false;
        };
        if drag.returning {
            return true;
        }
        if !drag.started {
            let path = drag.path.clone();
            let is_folder = drag.is_folder;
            let source = drag.slot_rect(drag.source, self.library.scroll);
            self.library.card_drag = None;
            self.library.pressed = None;
            if let Some(index) = self.library_card_at_pointer()
                && let Some(card) = self
                    .library
                    .cards
                    .get(index)
                    .filter(|c| c.path == path)
                    .cloned()
            {
                if !is_folder {
                    self.writing.card_origin =
                        Some((source.x + source.w * 0.5, source.y + source.h * 0.5));
                    self.writing.card_snapshot =
                        self.library.press_shot.take().map(|(_, shot)| shot);
                }
                if let CardContent::TodayDiary(today) = card.content {
                    self.open_day(today, true);
                } else if is_folder {
                    self.release_library_folder(index, &path);
                } else if let Some(root) = self.library_root()
                    && let Ok(rel) = path.strip_prefix(root)
                    && let Some((date, part)) = dayleaf_markdown::daily::day_place(
                        &rel.to_string_lossy().replace('\\', "/"),
                    )
                    && part == dayleaf_markdown::daily::DayPart::Thoughts
                {
                    self.open_day(date, false);
                } else {
                    self.open_path(&path);
                }
            }
            return true;
        }

        let Some(drag) = self.library.card_drag.take() else {
            return false;
        };
        self.library.pressed = None;
        self.library.press_shot = None;
        let animate = self.window.handle.is_some() && self.animations_on();
        let now = Instant::now();
        let scroll = self.library.scroll;

        // 1. Dropped onto a folder card's mouth: move into that folder!
        if let Some(folder_path) = drag.over.clone() {
            let rest_order: Vec<PathBuf> = drag
                .slots
                .iter()
                .map(|s| s.path.clone())
                .filter(|p| *p != drag.path)
                .collect();
            self.settle_library_card_motion(&drag, &rest_order, scroll, animate, now);

            if self.config.confirm_drag_and_drop == Some(true) && self.window.handle.is_some() {
                self.ask_move_library_item(drag.path, folder_path);
            } else {
                self.execute_library_move_into(drag.path, folder_path);
            }
            self.refresh_pointer_hover();
            self.request_redraw();
            return true;
        }

        // 2. Dropped into a different grid slot: commit manual reorder.
        if drag.target != drag.source
            && let Some(current_dir) = self.library.folder.clone()
        {
            let order: Vec<PathBuf> = drag
                .drag_order()
                .into_iter()
                .map(Path::to_path_buf)
                .collect();
            let [x, y, ..] = drag.rect.p;
            let landing = drag.slots.get(drag.target).map(|slot| {
                let dst = Rect::new(slot.rect.x, slot.rect.y - scroll, slot.rect.w, slot.rect.h);
                [x - dst.x, y - dst.y]
            });
            self.settle_library_card_motion(&drag, &order, scroll, animate, now);
            if animate && let Some(from) = landing {
                self.library.motion.glide(drag.path.clone(), from, now);
            }
            let (kept, moved) = (&self.library.cards, &order);
            let kept = (kept.iter())
                .filter(|card| card.is_folder() != drag.is_folder)
                .map(|card| &card.path);
            let all: Vec<&PathBuf> = if drag.is_folder {
                moved.iter().chain(kept).collect()
            } else {
                kept.chain(moved).collect()
            };
            let names: Vec<String> = all
                .iter()
                .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_owned))
                .collect();
            self.apply_manual_reorder(&current_dir, names);
            self.refresh_pointer_hover();
            self.request_redraw();
            return true;
        }

        // 3. Dropped back at origin slot: spring smoothly back to rest.
        if animate {
            let mut returning = drag;
            returning.returning = true;
            returning.rect.target = returning.rest_rect(scroll);
            self.library.card_drag = Some(returning);
        } else {
            self.library.motion.clear();
        }
        self.refresh_pointer_hover();
        self.request_redraw();
        true
    }

    fn settle_library_card_motion(
        &mut self,
        drag: &LibraryCardDrag,
        order: &[PathBuf],
        scroll: f32,
        animate: bool,
        now: Instant,
    ) {
        if !animate {
            self.library.motion.clear();
            return;
        }
        for (to, path) in order.iter().enumerate() {
            if *path == drag.path {
                continue;
            }
            let Some(from) = drag.slots.iter().position(|s| s.path == *path) else {
                continue;
            };
            if to >= drag.slots.len() {
                continue;
            }
            let a = drag.slot_rect(from, scroll);
            let b = drag.slot_rect(to, scroll);
            let current = self.library.motion.offset(path);
            let shifted = [current[0] - (b.x - a.x), current[1] - (b.y - a.y)];
            self.library.motion.glide(path.clone(), shifted, now);
        }
    }

    fn ask_move_library_item(&mut self, from: PathBuf, into: PathBuf) {
        use crate::app::AlertButton;
        use dayleaf_i18n::t;

        let message = t!(
            "workspace-tree-move-confirm-one",
            name = dayleaf_editor::display_name(&from),
            folder = dayleaf_editor::display_name(&into)
        );
        let buttons = vec![
            AlertButton::new(t!("workspace-tree-move")),
            AlertButton::cancel(t!("common-cancel")),
        ];
        let asked = Some((t!("workspace-tree-dont-ask"), false));
        self.show_alert(&message, "", buttons, asked, move |index, never| {
            (index == 0)
                .then(|| crate::app::UserEvent::Move(vec![from.clone()], into.clone(), never))
        });
    }

    fn execute_library_move_into(&mut self, from: PathBuf, into: PathBuf) {
        self.library.cards.retain(|c| c.path != from);
        if let Some(folder) = self.library.cards.iter_mut().find(|c| c.path == into)
            && let CardContent::Folder(Some(count)) = &mut folder.content
        {
            *count += 1;
        }
        self.move_entries(&[from], &into);
        self.refresh_library();
    }

    pub(in crate::app) fn cancel_library_card_drag(&mut self) {
        let Some(drag) = self.library.card_drag.take() else {
            return;
        };
        self.library.pressed = None;
        self.library.press_shot = None;
        let animate = self.window.handle.is_some() && self.animations_on();
        if animate && drag.started {
            let scroll = self.library.scroll;
            let mut returning = drag;
            returning.returning = true;
            returning.rect.target = returning.rest_rect(scroll);
            self.library.card_drag = Some(returning);
        } else {
            self.library.motion.clear();
        }
        self.refresh_pointer_hover();
        self.request_redraw();
    }

    pub(in crate::app) fn library_drag_tick(&mut self, now: Instant) -> Option<Instant> {
        let drag = self
            .library
            .card_drag
            .as_ref()
            .filter(|d| d.started && !d.returning)?;
        let at = drag.at;
        let grid = Grid::new(self.layout.editor, &self.library.cards);
        let top = grid.body.y;
        let bottom = grid.body.bottom();
        let dir = if at.1 < top + EDGE_MARGIN {
            -((top + EDGE_MARGIN - at.1) / EDGE_MARGIN).min(1.0)
        } else if at.1 > bottom - EDGE_MARGIN {
            ((at.1 - (bottom - EDGE_MARGIN)) / EDGE_MARGIN).min(1.0)
        } else {
            0.0
        };
        if dir == 0.0 {
            return None;
        }
        let max_scroll = grid.max_scroll();
        let dt = self.frame.frame_interval.as_secs_f32().min(0.032);
        let next_scroll = (self.library.scroll + dir * EDGE_SPEED * dt).clamp(0.0, max_scroll);
        if (next_scroll - self.library.scroll).abs() > 0.01 {
            self.library.scroll = next_scroll;
            self.drag_library_card(at.0, at.1);
            self.request_redraw();
        }
        Some(now + self.frame.frame_interval)
    }

    pub(super) fn sync_library_drag_motion(&mut self, now: Instant, animate: bool) {
        let mut offsets: HashMap<PathBuf, [f32; 2]> = HashMap::new();
        let scroll = self.library.scroll;
        if let Some(d) = self
            .library
            .card_drag
            .as_ref()
            .filter(|d| d.started && !d.returning)
        {
            let order = d.drag_order();
            for (to, path) in order.iter().enumerate() {
                if **path == d.path {
                    continue;
                }
                let Some(from) = d.slots.iter().position(|s| s.path.as_path() == *path) else {
                    continue;
                };
                if from != to && to < d.slots.len() {
                    let a = d.slot_rect(from, scroll);
                    let b = d.slot_rect(to, scroll);
                    offsets.insert((*path).to_path_buf(), [b.x - a.x, b.y - a.y]);
                }
            }
        }
        for slot in self
            .library
            .card_drag
            .as_ref()
            .map(|d| d.slots.as_slice())
            .unwrap_or(&[])
        {
            if self
                .library
                .card_drag
                .as_ref()
                .is_some_and(|d| d.path == slot.path)
            {
                continue;
            }
            let target = offsets.get(&slot.path).copied().unwrap_or([0.0, 0.0]);
            self.library.motion.aim(&slot.path, target, animate, now);
        }

        let mut finish_return = false;
        if let Some(d) = self.library.card_drag.as_mut().filter(|d| d.started) {
            let dt = d.last.replace(now).map_or(1.0 / 120.0, |last| {
                now.saturating_duration_since(last).as_secs_f32().min(0.032)
            });
            if !d.returning {
                let (w, h) = (CARRIED_W.min(d.origin_content.w), CARRIED_H);
                let grab = (d.grab * d.origin_content.w).clamp(24.0, (w - 24.0).max(24.0));
                let (x, y) = (d.at.0 - grab, d.at.1 - h * 0.5);
                d.rect.target = [x, y, w, h];
            } else {
                d.rect.target = d.rest_rect(scroll);
            }
            if !animate {
                d.rect.snap();
                if d.returning {
                    finish_return = true;
                }
            } else if !d.rect.step(dt) && d.returning {
                finish_return = true;
            }
        }
        if finish_return {
            self.library.card_drag = None;
        }
    }
}
