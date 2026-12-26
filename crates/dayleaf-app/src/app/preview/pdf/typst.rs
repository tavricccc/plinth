//! The pages of a Typst document, shown by the same view as a PDF (see the parent module).
//!
//! Each shown document has a thread that typesets it (`dayleaf_typst::Engine`). The window sends the
//! text after every change; the thread takes the newest one and never typesets those between. It draws
//! the pages that are visible, finds the place of the caret, and follows clicks. Until a page is drawn
//! again its old picture stays, and while the text has an error the last good pages stay.

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use dayleaf_core::Lines;
use dayleaf_editor::{PreviewKind, PreviewMode};
use dayleaf_i18n::t;
use dayleaf_preview::image::Pixels;
use dayleaf_preview::pdf::PageSize;
use dayleaf_render::Rect;
use dayleaf_typst::{Engine, Fonts, Message, Page, Place, Reason, Spot, Target};
use ropey::Rope;

use super::{Done, GAP, Request, Wanted};
use crate::app::{App, ScrollTarget, UserEvent};

/// A new message is shown when nothing was typed for this long: half-written code is not an error yet.
const QUIET: Duration = Duration::from_millis(500);
/// The caret's place counts as visible if it is this far from the edges of the view (logical pixels).
const MARGIN: f32 = 24.0;
/// Where the caret's place goes in the view when it was not visible, as a share of the height.
const REVEAL: f32 = 0.35;

/// What the thread is asked for.
pub(super) enum Job {
    /// Typeset this text; the caret is at a character of it.
    Text {
        revision: u64,
        text: Rope,
        caret: usize,
    },
    /// Typeset the text again, because files on the disk changed.
    Again,
    Page(Request),
    /// Where the character is on the pages.
    Find(usize),
    /// Where a click leads.
    Click(Spot),
}

/// What the thread answers.
pub(super) enum Answer {
    Typeset(Typeset),
    Found(Option<Spot>),
    Clicked(Option<Target>),
}

/// The result of one run.
pub(super) struct Typeset {
    text: Rope,
    revision: u64,
    pages: Arc<[Page]>,
    marks: Vec<Mark>,
    /// Whether the document uses other files.
    files: bool,
    /// Where the caret is.
    caret: Option<Spot>,
}

/// A message about the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mark {
    /// Characters of the text it is about; `None` for the document as a whole.
    pub(crate) range: Option<Range<usize>>,
    pub(crate) error: bool,
    /// The message in one line.
    pub(crate) text: String,
    pub(crate) hints: Vec<String>,
}

impl Mark {
    /// The message with its hints, for the tooltip.
    pub(crate) fn tip(&self) -> String {
        let mut tip = self.text.clone();
        for hint in &self.hints {
            tip.push('\n');
            tip.push_str(hint);
        }
        tip
    }

    /// The same message, wherever it is.
    fn same(&self, other: &Self) -> bool {
        self.error == other.error && self.text == other.text
    }
}

/// The Typst side of a preview.
pub(super) struct Typst {
    jobs: mpsc::Sender<Job>,
    /// The revision that was sent last, and the one that was answered last.
    sent: Option<u64>,
    answered: Option<u64>,
    /// The last good pages, with their links.
    pages: Arc<[Page]>,
    /// Pages whose picture is outdated; the second value is true for the small ones.
    stale: HashSet<(usize, bool)>,
    /// The caret as it was sent last, and its place on the pages.
    caret: usize,
    spot: Option<Spot>,
    /// The messages that are shown, and the text and revision their places belong to.
    marks: Vec<Mark>,
    text: Rope,
    revision: u64,
    /// The messages of the last run while some of them wait to be shown.
    waiting: Option<Vec<Mark>>,
    /// When the text was changed last; `None` until then.
    edited: Option<Instant>,
    files: bool,
}

impl Typst {
    fn new(jobs: mpsc::Sender<Job>) -> Self {
        Self {
            jobs,
            sent: None,
            answered: None,
            pages: Arc::from([]),
            stale: HashSet::new(),
            caret: 0,
            spot: None,
            marks: Vec::new(),
            text: Rope::new(),
            revision: 0,
            waiting: None,
            edited: None,
            files: false,
        }
    }

    /// Whether the picture of a page shows the present text.
    pub(super) fn current(&self, page: usize, small: bool) -> bool {
        !self.stale.contains(&(page, small))
    }

    /// A page was drawn.
    pub(super) fn drawn(&mut self, page: usize, small: bool) {
        self.stale.remove(&(page, small));
    }

    /// Asks for a page; returns whether the thread is there.
    pub(super) fn request(&self, request: Request) -> bool {
        self.jobs.send(Job::Page(request)).is_ok()
    }

    /// Whether a run is under way.
    #[cfg(test)]
    pub(super) fn is_busy(&self) -> bool {
        self.sent != self.answered
    }

    /// Takes the pages of a run and notes which pictures are outdated.
    fn take_pages(&mut self, pages: Arc<[Page]>) {
        let print = |pages: &[Page], i: usize| pages.get(i).map(|page| page.print);
        for i in 0..pages.len() {
            if print(&pages, i) != print(&self.pages, i) {
                self.stale.extend([(i, false), (i, true)]);
            }
        }
        self.pages = pages;
    }

    /// Takes the messages of a run. One that is new waits while the user types.
    fn take_marks(&mut self, marks: Vec<Mark>, now: Instant) {
        let known = |mark: &Mark| self.marks.iter().any(|shown| shown.same(mark));
        let typing = self
            .edited
            .is_some_and(|at| now.saturating_duration_since(at) < QUIET);
        if !typing || marks.iter().all(known) {
            self.marks = marks;
            self.waiting = None;
        } else {
            self.marks = marks.iter().filter(|mark| known(mark)).cloned().collect();
            self.waiting = Some(marks);
        }
    }

    /// Moves the messages along with an edit, until the next run places them anew.
    fn carry_marks(&mut self, text: &Rope, revision: u64) {
        if self.revision == revision {
            return;
        }
        let waiting = self.waiting.iter_mut().flatten();
        let mut ranges = self.marks.iter_mut().chain(waiting).peekable();
        if ranges.peek().is_some() {
            let edit = Edit::between(&self.text, text);
            for range in ranges.filter_map(|mark| mark.range.as_mut()) {
                *range = edit.carry(range.start)..edit.carry(range.end);
            }
        }
        self.text = text.clone();
        self.revision = revision;
    }
}

/// The stretch in which two texts differ, in characters.
struct Edit {
    front: usize,
    back: usize,
    old: usize,
    new: usize,
}

impl Edit {
    fn between(old: &Rope, new: &Rope) -> Self {
        let same = |(a, b): &(char, char)| a == b;
        let (old_len, new_len) = (old.len_chars(), new.len_chars());
        let front = old.chars().zip(new.chars()).take_while(same).count();
        let room = old_len.min(new_len) - front;
        let ends = old.chars_at(old_len).reversed();
        let ends = ends.zip(new.chars_at(new_len).reversed());
        let back = ends.take(room).take_while(same).count();
        Self {
            front,
            back,
            old: old_len,
            new: new_len,
        }
    }

    fn carry(&self, at: usize) -> usize {
        if at <= self.front {
            at
        } else {
            self.new - self.back.min(self.old.saturating_sub(at))
        }
    }
}

/// The jobs that wait for the thread. Only the newest text, caret and click matter; pages come last and
/// in the order in which the view wants them.
#[derive(Default)]
struct Queue {
    text: Option<(u64, Rope, usize)>,
    again: bool,
    find: Option<usize>,
    click: Option<Spot>,
    pages: Vec<Request>,
}

impl Queue {
    fn add(&mut self, job: Job) {
        match job {
            Job::Text {
                revision,
                text,
                caret,
            } => {
                self.text = Some((revision, text, caret));
                // The run answers with the place of the caret.
                self.find = None;
            }
            Job::Again => self.again = true,
            Job::Page(request) => self.pages.push(request),
            Job::Find(at) => self.find = Some(at),
            Job::Click(spot) => self.click = Some(spot),
        }
    }

    fn is_empty(&self) -> bool {
        self.text.is_none()
            && !self.again
            && self.find.is_none()
            && self.click.is_none()
            && self.pages.is_empty()
    }

    /// The page to draw next; those the view does not want any more are dropped.
    fn next_page(&mut self, wanted: &Mutex<Wanted>) -> Option<Request> {
        let wanted = wanted.lock().ok()?;
        self.pages
            .retain(|r| wanted.contains_key(&(r.page, r.width)));
        let rank = |r: &Request| wanted.get(&(r.page, r.width)).copied();
        let best = (self.pages.iter().enumerate()).min_by_key(|(_, r)| rank(r))?;
        let best = best.0;
        Some(self.pages.swap_remove(best))
    }
}

/// The loop of the thread; ends when the preview is closed. `send` returns whether someone listens.
fn work(
    mut engine: Engine,
    jobs: &mpsc::Receiver<Job>,
    wanted: &Mutex<Wanted>,
    send: impl Fn(Sent) -> bool,
) {
    let mut queue = Queue::default();
    // The text of the last run: places are characters of it.
    let mut last: Option<(u64, Rope, usize)> = None;
    loop {
        if queue.is_empty() {
            match jobs.recv() {
                Ok(job) => queue.add(job),
                Err(_) => return,
            }
        }
        for job in jobs.try_iter() {
            queue.add(job);
        }
        let again = std::mem::take(&mut queue.again);
        let next = queue
            .text
            .take()
            .or_else(|| last.take_if(|_| again && queue.text.is_none()));
        let sent = if let Some((revision, text, caret)) = next {
            let answer = typeset(&mut engine, revision, &text, caret);
            last = Some((revision, text, caret));
            Sent::Answer(Answer::Typeset(answer))
        } else if let Some((_, text, caret)) = &mut last
            && let Some(at) = queue.find.take()
        {
            *caret = at;
            Sent::Answer(Answer::Found(find(&engine, text, at)))
        } else if let Some((_, text, _)) = &last
            && let Some(spot) = queue.click.take()
        {
            let to = engine.click(spot).map(|to| match to {
                Target::Text(at) => Target::Text(text.byte_to_char(at.min(text.len_bytes()))),
                other => other,
            });
            Sent::Answer(Answer::Clicked(to))
        } else if let Some(request) = queue.next_page(wanted) {
            let picture = engine.picture(request.page, request.width, request.height);
            let pixels = picture.map(|picture| {
                Arc::new(Pixels {
                    width: picture.width,
                    height: picture.height,
                    rgba: picture.rgba,
                })
            });
            Sent::Page(request, pixels)
        } else {
            (queue.find, queue.click) = (None, None);
            continue;
        };
        if !send(sent) {
            return;
        }
    }
}

/// What the thread hands over.
enum Sent {
    Answer(Answer),
    Page(Request, Option<Arc<Pixels>>),
}

fn find(engine: &Engine, text: &Rope, at: usize) -> Option<Spot> {
    engine.find(text.char_to_byte(at.min(text.len_chars())))
}

/// What `message` says, in one line, with the other file it is about.
pub(in crate::app) fn said(message: &Message) -> String {
    let text = match message.reason {
        Some(Reason::Package) => t!("preview-typst-package"),
        Some(Reason::Crash) => t!("preview-typst-crash"),
        None => message.text.as_str(),
    };
    // Typst writes several lines for some messages.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match &message.file {
        Some((file, line)) => format!("{file}:{line} {text}"),
        None => text,
    }
}

fn typeset(engine: &mut Engine, revision: u64, text: &Rope, caret: usize) -> Typeset {
    let outcome = engine.typeset(&text.to_string());
    let chars = |at: usize| text.byte_to_char(at.min(text.len_bytes()));
    let marks = outcome.messages.into_iter().map(|message| {
        let says = said(&message);
        let range = message.range.map(|r| {
            let (start, end) = (chars(r.start), chars(r.end));
            // Something is always underlined, also for a place without extent.
            if start < end {
                start..end
            } else if start < text.len_chars() && !matches!(text.char(start), '\n' | '\r') {
                start..start + 1
            } else {
                start.saturating_sub(1)..start
            }
        });
        Mark {
            range,
            error: message.error,
            text: says,
            hints: if message.reason.is_some() {
                Vec::new()
            } else {
                message.hints
            },
        }
    });
    let marks = marks.collect();
    Typeset {
        text: text.clone(),
        revision,
        pages: engine.pages(),
        marks,
        files: !engine.files().is_empty(),
        caret: find(engine, text, caret),
    }
}

/// The fonts for all documents, found when the first one is opened.
pub(in crate::app) fn fonts() -> Arc<Fonts> {
    static FONTS: OnceLock<Arc<Fonts>> = OnceLock::new();
    FONTS
        .get_or_init(|| Arc::new(Fonts::new(&crate::app::settings::note_font::typst_fonts())))
        .clone()
}

/// Which files a document may use: those of the library, or of its own folder if it lies elsewhere.
pub(in crate::app) fn place(library: Option<&Path>, file: Option<&Path>) -> Place {
    let library = library.filter(|root| file.is_none_or(|file| file.starts_with(root)));
    let root = library.or_else(|| file.and_then(Path::parent));
    Place {
        root: root.map(Path::to_path_buf),
        file: file.map(Path::to_path_buf),
    }
}

impl App {
    /// Starts to typeset the current document if it is a Typst document, and sends what changed: its
    /// text, or the place of the caret. Ends the thread when the document is not shown any more.
    ///
    /// Called before each frame.
    pub(in crate::app::preview) fn advance_typst(&mut self) {
        if self.library_shown() || self.settings.standalone {
            return;
        }
        let Some(doc) = self
            .editor
            .active()
            .filter(|doc| doc.preview_kind() == Some(PreviewKind::Typst) && !doc.is_pending())
        else {
            if self.preview.pdf.typst.is_some() {
                self.preview.pdf.reset();
            }
            return;
        };
        let Some(text) = doc.text().rope().cloned() else {
            return;
        };
        let (id, revision, caret) = (doc.id, doc.revision, doc.selection.head);
        let path = doc.path.clone();
        let pdf = &self.preview.pdf;
        if pdf.typst.is_none() || pdf.doc != Some((id, 0)) || pdf.path != path {
            self.start_typst(id, path);
        }
        let shown = self.typst_area().is_some();
        let Some(typst) = &mut self.preview.pdf.typst else {
            return;
        };
        if typst.sent != Some(revision) {
            if typst.sent.is_some() {
                typst.edited = Some(Instant::now());
            }
            typst.carry_marks(&text, revision);
            typst.sent = Some(revision);
            typst.caret = caret;
            let _ = typst.jobs.send(Job::Text {
                revision,
                text,
                caret,
            });
        } else if typst.caret != caret {
            typst.caret = caret;
            if shown {
                let _ = typst.jobs.send(Job::Find(caret));
            }
        }
    }

    /// Opens the document `id` in the preview, at the place where it was read last.
    fn start_typst(&mut self, id: dayleaf_editor::DocumentId, path: Option<PathBuf>) {
        let pdf = &self.preview.pdf;
        let same = pdf.doc == Some((id, 0));
        let scroll = same.then_some(pdf.scroll);
        let saved = path.as_deref().filter(|_| !same).and_then(|path| {
            (pdf.places.get(path).copied()).or_else(|| self.saved_pdf_place(path))
        });
        let place = place(self.library_root(), path.as_deref());
        let pdf = &mut self.preview.pdf;
        pdf.reset();
        pdf.scroll = scroll.unwrap_or(0.0);
        pdf.restore = saved;
        pdf.path = path;
        pdf.doc = Some((id, 0));
        let (jobs, queue) = mpsc::channel();
        let (generation, sender, wanted, proxy) = (
            pdf.generation,
            pdf.sender.clone(),
            Arc::clone(&pdf.wanted),
            self.link.proxy.clone(),
        );
        let started = std::thread::Builder::new()
            .name("dayleaf-typst".to_owned())
            .spawn(move || {
                let mut engine = Engine::new(fonts(), &place);
                engine.set_utc_offset(crate::system::utc_offset_minutes());
                work(engine, &queue, &wanted, |sent| {
                    let done = match sent {
                        Sent::Answer(answer) => Done::Typst(generation, answer),
                        Sent::Page(request, pixels) => {
                            let pixels = pixels.ok_or_else(String::new);
                            Done::Rendered(
                                generation,
                                request.page,
                                request.width,
                                request.thumb,
                                pixels,
                            )
                        }
                    };
                    let heard = sender.send(done).is_ok();
                    if heard && let Some(proxy) = &proxy {
                        let _ = proxy.send_event(UserEvent::ImageReady);
                    }
                    heard
                });
            });
        pdf.typst = started.is_ok().then(|| Typst::new(jobs));
        self.reveal_pdf_tools();
    }

    /// Takes an answer of the thread.
    pub(super) fn accept_typst(&mut self, answer: Answer) {
        match answer {
            Answer::Typeset(run) => {
                let followed = self.typst_spot_visible();
                let had_marks = self.typst_message().is_some();
                let pdf = &mut self.preview.pdf;
                let Some(typst) = &mut pdf.typst else { return };
                // A revision that is not the newest is shown as well: with fast typing in a long
                // document the pages would stand still otherwise.
                typst.answered = Some(run.revision);
                typst.files = run.files;
                typst.spot = run.caret;
                let sizes = |page: &Page| PageSize {
                    width: page.width,
                    height: page.height,
                };
                if !run.pages.is_empty() {
                    pdf.pages = Some(Ok(run.pages.iter().map(sizes).collect()));
                    pdf.failed.clear();
                    typst.take_pages(run.pages);
                }
                let (newest, newest_text) = (typst.revision, typst.text.clone());
                typst.take_marks(run.marks, Instant::now());
                (typst.text, typst.revision) = (run.text, run.revision);
                typst.carry_marks(&newest_text, newest);
                // Typing past the end of the view moves on; otherwise the view stays where it is.
                if followed {
                    self.reveal_typst_spot();
                }
                if self.typst_message().is_some() != had_marks {
                    self.relayout();
                }
            }
            Answer::Found(spot) => {
                if let Some(typst) = &mut self.preview.pdf.typst {
                    typst.spot = spot;
                }
                self.reveal_typst_spot();
            }
            Answer::Clicked(Some(to)) => self.follow_typst(to),
            Answer::Clicked(None) => {}
        }
    }

    /// The part of the window that shows the pages, if any.
    fn typst_area(&self) -> Option<Rect> {
        self.preview.pdf.typst.as_ref()?;
        let mode = self.editor.active()?.preview_mode();
        let area = match mode {
            PreviewMode::Preview => self.layout.editor,
            PreviewMode::Split => self.layout.split,
            PreviewMode::Source => return None,
        };
        (area.w > 0.0).then_some(area)
    }

    /// Whether the current document's keys go to the pages: not while its text is shown beside them.
    pub(super) fn pages_have_keys(&self) -> bool {
        let pdf = &self.preview.pdf;
        pdf.doc.is_some()
            && (pdf.typst.is_none()
                || (self.editor.active()).is_some_and(|d| d.preview_mode() == PreviewMode::Preview))
    }

    /// Whether the pages stand beside the text.
    pub(crate) fn pages_beside_text(&self) -> bool {
        self.preview.pdf.typst.is_some() && !self.pages_have_keys()
    }

    /// The height of `spot` in the scrolled content.
    fn typst_height(&self, spot: Spot) -> Option<f32> {
        let pdf = &self.preview.pdf;
        let rect = *pdf.current_rects()?.get(spot.page)?;
        let page = pdf.typst.as_ref()?.pages.get(spot.page)?;
        Some(rect.y + (spot.y / page.height.max(1.0)) as f32 * rect.h)
    }

    fn typst_spot_visible(&self) -> bool {
        let pdf = &self.preview.pdf;
        let spot = pdf.typst.as_ref().and_then(|typst| typst.spot);
        let view = pdf.scroll + MARGIN..=pdf.scroll + pdf.area.h - MARGIN;
        pdf.area.h > 0.0
            && spot
                .and_then(|spot| self.typst_height(spot))
                .is_some_and(|y| view.contains(&y))
    }

    /// Scrolls to the place of the caret if it is not visible.
    fn reveal_typst_spot(&mut self) {
        let pdf = &self.preview.pdf;
        let spot = pdf.typst.as_ref().and_then(|typst| typst.spot);
        if pdf.area.h > 0.0
            && !self.typst_spot_visible()
            && let Some(y) = spot.and_then(|spot| self.typst_height(spot))
        {
            let to = (y - self.preview.pdf.area.h * REVEAL).max(0.0);
            self.glide_pane_to(ScrollTarget::Pdf, to);
        }
        self.request_redraw();
    }

    /// The place of the window's point (`x`, `y`) on the pages.
    fn typst_spot_at(&self, x: f32, y: f32) -> Option<Spot> {
        let pdf = &self.preview.pdf;
        let typst = pdf.typst.as_ref()?;
        let body = pdf.body();
        if !body.contains(x, y) {
            return None;
        }
        let (x, y) = (x - body.x + pdf.scroll_x, y - body.y + pdf.scroll);
        let rects = pdf.current_rects()?;
        let page = rects.iter().position(|rect| rect.contains(x, y))?;
        let (rect, size) = (rects[page], typst.pages.get(page)?);
        Some(Spot {
            page,
            x: f64::from((x - rect.x) / rect.w.max(1.0)) * size.width,
            y: f64::from((y - rect.y) / rect.h.max(1.0)) * size.height,
        })
    }

    /// The link at the window's point (`x`, `y`): its page and number there.
    pub(in crate::app) fn typst_link_at(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let spot = self.typst_spot_at(x, y)?;
        let page = self.preview.pdf.typst.as_ref()?.pages.get(spot.page)?;
        let inside = |link: &dayleaf_typst::Link| {
            (link.x..=link.x + link.width).contains(&spot.x)
                && (link.y..=link.y + link.height).contains(&spot.y)
        };
        Some((spot.page, page.links.iter().rposition(inside)?))
    }

    /// The address of a link and its place in the window, for the tooltip; `None` for one that stays
    /// in the document.
    pub(crate) fn typst_link(&self, (page, link): (usize, usize)) -> Option<(Rect, &str)> {
        let pdf = &self.preview.pdf;
        let size = pdf.typst.as_ref()?.pages.get(page)?;
        let link = size.links.get(link)?;
        let Target::Url(url) = &link.to else {
            return None;
        };
        let (body, rect) = (pdf.body(), *pdf.current_rects()?.get(page)?);
        let scale = rect.w / size.width.max(1.0) as f32;
        let at = Rect::new(
            body.x + rect.x - pdf.scroll_x + link.x as f32 * scale,
            body.y + rect.y - pdf.scroll + link.y as f32 * scale,
            link.width as f32 * scale,
            link.height as f32 * scale,
        );
        Some((at.intersect(body), url))
    }

    /// Whether the window's point (`x`, `y`) is on the pages of a Typst document.
    pub(in crate::app) fn on_typst_pages(&self, x: f32, y: f32) -> bool {
        let pdf = &self.preview.pdf;
        pdf.typst.is_some() && pdf.body().contains(x, y)
    }

    /// A click on the pages: follows a link, or moves the caret to what was clicked.
    pub(in crate::app) fn click_typst(&mut self, x: f32, y: f32) {
        if let Some((page, link)) = self.typst_link_at(x, y) {
            let pages = (self.preview.pdf.typst.as_ref()).map(|typst| Arc::clone(&typst.pages));
            let to = pages.and_then(|pages| Some(pages.get(page)?.links.get(link)?.to.clone()));
            if let Some(to) = to {
                self.follow_typst(to);
            }
        } else if let Some(spot) = self.typst_spot_at(x, y)
            && let Some(typst) = &self.preview.pdf.typst
        {
            let _ = typst.jobs.send(Job::Click(spot));
        }
    }

    fn follow_typst(&mut self, to: Target) {
        match to {
            Target::Text(at) => {
                let Some(doc) = self.editor.active() else {
                    return;
                };
                let (line, col) = doc.text().pos_to_line_col(at.min(doc.text().end_pos()));
                if doc.shows_text() {
                    self.jump_to(line, col, 0);
                }
            }
            Target::File(path, at) => {
                self.open_path(&path);
                self.when_loaded(move |app| {
                    let Some(doc) = app.editor.active() else {
                        return;
                    };
                    if let Some(rope) = doc.text().rope() {
                        let at = rope.byte_to_char(at.min(rope.len_bytes()));
                        let (line, col) = doc.text().pos_to_line_col(at);
                        app.jump_to(line, col, 0);
                    }
                });
            }
            Target::Page(spot) => {
                if let Some(y) = self.typst_height(spot) {
                    self.scroll_pdf_to((y - GAP * 2.0).max(0.0));
                }
            }
            Target::Url(url) => self.open_markdown_link_target(&url),
        }
    }

    /// Typesets again if the document uses other files, because something on the disk changed.
    pub(in crate::app) fn refresh_typst(&mut self) {
        let again = |preview: &super::PdfPreview| {
            if let Some(typst) = preview.typst.as_ref().filter(|typst| typst.files) {
                let _ = typst.jobs.send(Job::Again);
            }
        };
        again(&self.preview.pdf);
        for preview in self.parked_previews() {
            again(preview.pages());
        }
    }

    /// The messages about the current document's text.
    pub(crate) fn typst_marks(&self) -> &[Mark] {
        let pdf = &self.preview.pdf;
        let id = self.editor.active().map(|doc| (doc.id, 0));
        match &pdf.typst {
            Some(typst) if pdf.doc == id => &typst.marks,
            _ => &[],
        }
    }

    /// The message for the quiet line, by its number: the one in the caret's line, or else the first
    /// error, or else the first warning.
    pub(crate) fn typst_message(&self) -> Option<usize> {
        let marks = self.typst_marks();
        if marks.is_empty() {
            return None;
        }
        let doc = self.editor.active()?;
        let line = |at: usize| doc.text().pos_to_line_col(at.min(doc.text().end_pos())).0;
        let caret = line(doc.selection.head);
        let here = |mark: &Mark| {
            let range = mark.range.as_ref();
            range.is_some_and(|r| (line(r.start)..=line(r.end)).contains(&caret))
        };
        (marks.iter().position(here))
            .or_else(|| marks.iter().position(|mark| mark.error))
            .or(Some(0))
    }

    /// Moves the caret to the place of message `index`.
    pub(in crate::app) fn show_typst_mark(&mut self, index: usize) {
        let place = self.typst_marks().get(index).and_then(|m| m.range.clone());
        if let Some(range) = place {
            self.follow_typst(Target::Text(range.start));
        }
    }

    /// Shows the messages that waited for a pause; returns when to look again.
    pub(in crate::app) fn typst_tick(&mut self, now: Instant) -> Option<Instant> {
        let typst = self.preview.pdf.typst.as_mut()?;
        let due = typst.edited.filter(|_| typst.waiting.is_some())? + QUIET;
        if now < due {
            return Some(due);
        }
        typst.marks = typst.waiting.take()?;
        self.relayout();
        self.request_redraw();
        None
    }
}

#[cfg(test)]
mod tests;
