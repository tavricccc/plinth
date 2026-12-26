//! One document: typesetting its text, and everything that is read from the pages.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use typst::diag::{Severity, SourceDiagnostic};
use typst::foundations::Smart;
use typst::introspection::PagedPosition;
use typst::layout::{Abs, Frame, FrameItem, Point, Size, Transform};
use typst::model::Destination;
use typst::syntax::{LinkedNode, Side, Source, Span, SyntaxKind};
use typst::text::{FontInfo, FontVariant};
use typst::utils::{Scalar, hash128};
use typst::visualize::Geometry;
use typst::{World, WorldExt};
use typst_ide::{Jump, jump_from_click, jump_from_cursor};
use typst_layout::PagedDocument;

use crate::fonts::Fonts;
use crate::on_large_stack;
use crate::world::{Desk, Earlier, PACKAGE, Place};

/// Runs after which a result that was not needed again leaves the cache.
const CACHE_AGE: usize = 10;
/// How often a run is repeated because fonts of the system were added.
const FONT_ROUNDS: usize = 4;
/// The largest picture of a page in pixels, about 256 MB.
const MAX_PIXELS: f64 = 64_000_000.0;

/// A message about the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Whether it is an error; otherwise a warning.
    pub error: bool,
    /// The place in the document in bytes. For a problem in another file, the place that uses that file.
    /// `None` if no place is known.
    pub range: Option<Range<usize>>,
    /// The other file the problem is in, relative to the root, with the line (from 1).
    pub file: Option<(String, usize)>,
    /// What is wrong, in English as Typst says it.
    pub text: String,
    /// Typst's advice.
    pub hints: Vec<String>,
    /// Set if the message is not from Typst; the host has to say it then, because `text` is empty or not
    /// for people.
    pub reason: Option<Reason>,
}

/// Why a document cannot be typeset although Typst finds no fault in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// It asks for an online package, which is not supported.
    Package,
    /// Typst itself failed on it.
    Crash,
}

/// A page, measured in points.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Its width.
    pub width: f64,
    /// Its height.
    pub height: f64,
    /// Changes whenever the page looks different.
    pub print: u128,
    /// What can be clicked besides the text.
    pub links: Vec<Link>,
}

/// A link on a page: its box in points from the top left corner of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Left edge.
    pub x: f64,
    /// Upper edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
    /// Where it leads.
    pub to: Target,
}

/// Where a click leads.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A place in the document, in bytes.
    Text(usize),
    /// A place in another file of the document, in bytes.
    File(PathBuf, usize),
    /// A place on a page.
    Page(Spot),
    /// An address outside the document.
    Url(String),
}

/// A place on a page in points; pages count from 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// The page.
    pub page: usize,
    /// From the left edge.
    pub x: f64,
    /// From the upper edge.
    pub y: f64,
}

/// The picture of a page: opaque RGBA, one byte each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The pixels, row by row.
    pub rgba: Vec<u8>,
}

/// What a run brought.
#[derive(Debug, Clone, Default)]
pub struct Outcome {
    /// Whether there are new pages. After an error the last good ones stay.
    pub typeset: bool,
    /// Errors first, then warnings, each in the order of Typst.
    pub messages: Vec<Message>,
}

/// A document that is typeset again and again while its text changes.
///
/// All calls block; make them on a thread that may wait. The size of the stack of that thread does not
/// matter.
pub struct Engine {
    desk: Desk,
    /// The last good pages and the text they were made from.
    shown: Option<(PagedDocument, Source)>,
    pages: Arc<[Page]>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("main", &self.desk.main())
            .field("pages", &self.pages.len())
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// A document at `place`, without text so far.
    #[must_use]
    pub fn new(fonts: Arc<Fonts>, place: &Place) -> Self {
        Self {
            desk: Desk::new(fonts, place),
            shown: None,
            pages: Arc::from([]),
        }
    }

    /// Says how many minutes the local time is ahead of UTC, for `datetime.today()`.
    pub fn set_utc_offset(&mut self, minutes: i32) {
        self.desk.offset = minutes;
    }

    /// Typesets `text`. Files of the document that changed on the disk are read again.
    pub fn typeset(&mut self, text: &str) -> Outcome {
        self.desk.start();
        let desk = &mut self.desk;
        let run = on_large_stack(|| {
            desk.source.replace(text);
            let mut round = 0;
            loop {
                let run = typst::compile::<PagedDocument>(&*desk);
                round += 1;
                if round < FONT_ROUNDS && add_fonts(desk, run.output.as_ref().ok(), &run.warnings) {
                    continue;
                }
                let pages = run.output.as_ref().ok().map(pages);
                return (run.output, run.warnings, pages);
            }
        });
        self.desk.finish();
        comemo::evict(CACHE_AGE);
        let Some((output, warnings, pages)) = run else {
            return self.crashed(text);
        };
        let mut messages = Vec::new();
        let typeset = match output {
            Ok(document) => {
                self.shown = Some((document, self.desk.source.clone()));
                self.pages = pages.unwrap_or_default().into();
                true
            }
            Err(errors) => {
                messages.extend(errors.iter().map(|e| self.message(e)));
                false
            }
        };
        messages.extend(warnings.iter().map(|w| self.message(w)));
        Outcome { typeset, messages }
    }

    /// Typst panicked on `text`, perhaps while it took it over: it is parsed anew, and the last good pages
    /// stay.
    fn crashed(&mut self, text: &str) -> Outcome {
        let id = self.desk.main();
        self.desk.source = on_large_stack(|| Source::new(id, text.to_owned()))
            .unwrap_or_else(|| Source::new(id, String::new()));
        Outcome {
            typeset: false,
            messages: vec![Message {
                error: true,
                range: None,
                file: None,
                text: String::new(),
                hints: Vec::new(),
                reason: Some(Reason::Crash),
            }],
        }
    }

    /// The last good pages.
    #[must_use]
    pub fn pages(&self) -> Arc<[Page]> {
        Arc::clone(&self.pages)
    }

    /// The files the document used in the last run, found or not. When one changes on the disk, the
    /// document should be typeset again.
    #[must_use]
    pub fn files(&self) -> Vec<PathBuf> {
        self.desk.files()
    }

    /// Draws page `page` with exactly this size in pixels, on white. `None` if there is no such page or
    /// the picture would be too large.
    #[must_use]
    pub fn picture(&self, page: usize, width: u32, height: u32) -> Option<Picture> {
        let page = self.shown.as_ref()?.0.pages().get(page)?;
        if f64::from(width) * f64::from(height) > MAX_PIXELS || width == 0 || height == 0 {
            return None;
        }
        let pixmap = draw(
            page,
            f64::from(width) / page.frame.width().to_pt().max(1e-6),
        )?;
        Some(opaque(&pixmap, width, height))
    }

    /// Draws the part of page `page` at `x`, `y`, measured in points, with `scale` pixels per point: what
    /// is on screen stays sharp however far the page is magnified. `None` as for [`Engine::picture`].
    #[must_use]
    pub fn part(
        &self,
        page: usize,
        (x, y): (f64, f64),
        scale: f64,
        width: u32,
        height: u32,
    ) -> Option<Picture> {
        let page = self.shown.as_ref()?.0.pages().get(page)?;
        let drawable = scale.is_finite() && scale > 0.0 && x.is_finite() && y.is_finite();
        if !drawable
            || f64::from(width) * f64::from(height) > MAX_PIXELS
            || width == 0
            || height == 0
        {
            return None;
        }
        let side = |pixels: u32| Abs::pt(f64::from(pixels) / scale);
        let mut frame = Frame::hard(Size::new(side(width), side(height)));
        let at = Point::new(Abs::pt(-x), Abs::pt(-y));
        // As a shape on the page the background keeps its place, also when it is a gradient.
        if let Some(fill) = page.fill_or_white() {
            let sheet = Geometry::Rect(page.frame.size()).filled(fill);
            frame.push(at, FrameItem::Shape(sheet, Span::detached()));
        }
        frame.push_frame(at, page.frame.clone());
        let part = typst_layout::Page {
            frame,
            fill: Smart::Custom(None),
            ..page.clone()
        };
        Some(opaque(&draw(&part, scale)?, width, height))
    }

    /// Where a click on `spot` leads: along a link, or to the place in the text.
    #[must_use]
    pub fn click(&self, spot: Spot) -> Option<Target> {
        let (document, source) = self.shown.as_ref()?;
        let desk = Earlier {
            desk: &self.desk,
            source,
        };
        let position = PagedPosition {
            page: spot.page.checked_add(1)?.try_into().ok()?,
            point: Point::new(Abs::pt(spot.x), Abs::pt(spot.y)),
        };
        match on_large_stack(|| jump_from_click(&desk, document, &position))?? {
            Jump::File(id, at) if id == source.id() => Some(Target::Text(carry(
                source.text(),
                self.desk.source.text(),
                at,
            ))),
            Jump::File(id, at) => {
                let root = self.desk.root()?;
                Some(Target::File(id.vpath().realize(root).ok()?, at))
            }
            Jump::Url(url) => Some(Target::Url(url.to_string())),
            Jump::Position(position) => Some(Target::Page(spot_of(position))),
        }
    }

    /// The place on the pages that shows the text at byte `at`, or the nearest text before it, or
    /// after it. A text that is shown several times gives its first place.
    #[must_use]
    pub fn find(&self, at: usize) -> Option<Spot> {
        let (document, source) = self.shown.as_ref()?;
        let at = carry(self.desk.source.text(), source.text(), at);
        on_large_stack(|| {
            let jump = |at| jump_from_cursor(document, source, at).first().copied();
            jump(at)
                .or_else(|| {
                    // Markup, code and empty lines are not on the pages themselves.
                    let root = LinkedNode::new(source.root());
                    let start = || root.leaf_at(at, Side::Before);
                    let shown = |leaf: LinkedNode<'_>| {
                        matches!(leaf.kind(), SyntaxKind::Text | SyntaxKind::MathText)
                            .then(|| jump(leaf.offset() + 1))
                            .flatten()
                    };
                    let mut before = start();
                    for _ in 0..NEAR {
                        before = before.as_ref().and_then(LinkedNode::prev_leaf);
                        if let Some(spot) = shown(before.clone()?) {
                            return Some(spot);
                        }
                    }
                    None
                })
                .or_else(|| {
                    let root = LinkedNode::new(source.root());
                    let mut after = root.leaf_at(at, Side::After);
                    for _ in 0..NEAR {
                        after = after.as_ref().and_then(LinkedNode::next_leaf);
                        let leaf = after.clone()?;
                        if matches!(leaf.kind(), SyntaxKind::Text | SyntaxKind::MathText)
                            && let Some(spot) = jump(leaf.offset() + 1)
                        {
                            return Some(spot);
                        }
                    }
                    None
                })
                .map(spot_of)
        })?
    }

    /// The document as PDF.
    ///
    /// # Errors
    /// The reason in English if there are no pages yet or the PDF cannot be made.
    pub fn pdf(&self) -> Result<Vec<u8>, String> {
        let (document, _) = self.shown.as_ref().ok_or("nothing to export")?;
        let options = typst_pdf::PdfOptions {
            creator: Smart::Custom(Some("Dayleaf".to_owned())),
            ..typst_pdf::PdfOptions::default()
        };
        let pdf = on_large_stack(|| typst_pdf::pdf(document, &options));
        pdf.ok_or("Typst failed")?.map_err(|errors| {
            let texts: Vec<_> = errors.iter().map(|e| e.message.as_str()).collect();
            texts.join("; ")
        })
    }

    /// Page `page` as PNG with `scale` pixels per point; a page without background stays transparent.
    /// The scale is reduced for a page that would be too large.
    #[must_use]
    pub fn png(&self, page: usize, scale: f64) -> Option<Vec<u8>> {
        let page = self.shown.as_ref()?.0.pages().get(page)?;
        let area = page.frame.width().to_pt() * page.frame.height().to_pt();
        let scale = scale.min((MAX_PIXELS / area.max(1.0)).sqrt());
        draw(page, scale)?.encode_png().ok()
    }

    /// Page `page` as SVG.
    #[must_use]
    pub fn svg(&self, page: usize) -> Option<String> {
        let page = self.shown.as_ref()?.0.pages().get(page)?;
        on_large_stack(|| typst_svg::svg(page, &typst_svg::SvgOptions::default()))
    }

    /// Turns a message of Typst into one with places a host understands.
    fn message(&self, from: &SourceDiagnostic) -> Message {
        let main = self.desk.main();
        let inside = |span: Span| span.id() == Some(main);
        let own = from.span.id() == Some(main);
        let range = if own {
            self.desk.range(from.span)
        } else {
            // The place in this document that led to the other file.
            (from.trace.iter().map(|point| point.span))
                .find(|span| inside(*span))
                .and_then(|span| self.desk.range(span))
        };
        let file = from.span.id().filter(|_| !own).map(|id| {
            let line = (self.desk.range(from.span))
                .zip(self.desk.source(id).ok())
                .and_then(|(range, source)| source.lines().byte_to_line(range.start));
            let path = id.vpath().get_without_slash().to_owned();
            (path, line.map_or(1, |line| line + 1))
        });
        Message {
            error: from.severity == Severity::Error,
            range,
            file,
            text: from.message.to_string(),
            hints: from.hints.iter().map(|hint| hint.v.to_string()).collect(),
            reason: (from.message.contains(PACKAGE)).then_some(Reason::Package),
        }
    }
}

/// How many pieces of the text are tried on each side when the place itself is not on the pages.
const NEAR: usize = 24;

/// Draws `page` with `scale` pixels per point.
fn draw(page: &typst_layout::Page, scale: f64) -> Option<tiny_skia::Pixmap> {
    let side = |length: Abs| length.to_pt() * scale;
    let (w, h) = (side(page.frame.width()), side(page.frame.height()));
    let area = w.max(1.0) * h.max(1.0);
    if area.is_nan() || area > MAX_PIXELS * 1.01 {
        return None;
    }
    let options = typst_render::RenderOptions {
        pixel_per_pt: Scalar::new(scale),
        ..typst_render::RenderOptions::default()
    };
    on_large_stack(|| typst_render::render(page, &options))
}

/// `pixmap` on white, cut or filled up to exactly this size. The proportions are the same, so at most a row
/// is missing or left over from rounding.
fn opaque(pixmap: &tiny_skia::Pixmap, width: u32, height: u32) -> Picture {
    let mut rgba = vec![255; width as usize * height as usize * 4];
    let (from, to) = (pixmap.width() as usize * 4, width as usize * 4);
    for (row, drawn) in rgba
        .chunks_exact_mut(to)
        .zip(pixmap.data().chunks_exact(from))
    {
        let pixels = row.as_chunks_mut::<4>().0.iter_mut();
        for (out, px) in pixels.zip(drawn.as_chunks::<4>().0) {
            // The colours are multiplied by the opacity already.
            let white = 255 - px[3];
            for (out, value) in out.iter_mut().zip(&px[..3]) {
                *out = value.saturating_add(white);
            }
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

/// Looks for the fonts that were missing in a run; returns whether some were found.
fn add_fonts(
    desk: &mut Desk,
    document: Option<&PagedDocument>,
    warnings: &[SourceDiagnostic],
) -> bool {
    let mut found = false;
    for warning in warnings {
        if let Some(name) = warning.message.strip_prefix("unknown font family: ") {
            found |= desk.fonts.add_family(name);
        }
    }
    let mut missing = Vec::new();
    for page in document.map(PagedDocument::pages).unwrap_or_default() {
        missing_chars(&page.frame, &mut missing);
    }
    for (c, like, variant) in missing {
        found |= desk.fonts.add_char(c, &like, variant);
    }
    if found {
        desk.fonts_changed();
    }
    found
}

/// Collects the characters in `frame` that are drawn as an empty box.
fn missing_chars(frame: &Frame, out: &mut Vec<(char, FontInfo, FontVariant)>) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => missing_chars(&group.frame, out),
            FrameItem::Text(text) => {
                for glyph in text.glyphs.iter().filter(|glyph| glyph.id == 0) {
                    let c = text.text.get(glyph.range()).and_then(|s| s.chars().next());
                    if let Some(c) = c.filter(|c| !out.iter().any(|(known, ..)| known == c)) {
                        let info = text.font.font().info();
                        out.push((c, info.clone(), info.variant));
                    }
                }
            }
            _ => {}
        }
    }
}

/// Describes the pages of `document`.
fn pages(document: &PagedDocument) -> Vec<Page> {
    let mut all = Vec::with_capacity(document.pages().len());
    for page in document.pages() {
        let mut links = Vec::new();
        collect_links(document, &page.frame, Transform::identity(), &mut links);
        all.push(Page {
            width: page.frame.width().to_pt(),
            height: page.frame.height().to_pt(),
            print: hash128(page),
            links,
        });
    }
    all
}

/// Collects the links in `frame`, whose content is moved by `ts`.
fn collect_links(document: &PagedDocument, frame: &Frame, ts: Transform, out: &mut Vec<Link>) {
    for (pos, item) in frame.items() {
        let ts = ts.pre_concat(Transform::translate(pos.x, pos.y));
        match item {
            FrameItem::Group(group) => {
                collect_links(document, &group.frame, ts.pre_concat(group.transform), out);
            }
            FrameItem::Link(to, size) => {
                let to = match to {
                    Destination::Url(url) => Target::Url(url.to_string()),
                    Destination::Position(position) => Target::Page(spot_of(*position)),
                    Destination::Location(location) => {
                        match document.introspector().position(*location) {
                            Some(position) => Target::Page(spot_of(position)),
                            None => continue,
                        }
                    }
                };
                let corners = [
                    Point::zero(),
                    Point::with_x(size.x),
                    Point::with_y(size.y),
                    size.to_point(),
                ]
                .map(|corner| corner.transform(ts));
                let (xs, ys) = (corners.map(|p| p.x.to_pt()), corners.map(|p| p.y.to_pt()));
                let least = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min);
                let most = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max);
                out.push(Link {
                    x: least(xs),
                    y: least(ys),
                    width: most(xs) - least(xs),
                    height: most(ys) - least(ys),
                    to,
                });
            }
            _ => {}
        }
    }
}

fn spot_of(position: PagedPosition) -> Spot {
    Spot {
        page: position.page.get() - 1,
        x: position.point.x.to_pt(),
        y: position.point.y.to_pt(),
    }
}

/// Where byte `at` of the text `old` is in `new`: the texts are taken to differ in one stretch, whose
/// inside moves to its end.
#[must_use]
pub fn carry(old: &str, new: &str, at: usize) -> usize {
    let at = at.min(old.len());
    let same = |(a, b): &(u8, u8)| a == b;
    let front = old.bytes().zip(new.bytes()).take_while(same).count();
    if at <= front && at < old.len() {
        return floor(new, at);
    }
    let room = old.len().min(new.len()) - front;
    let ends = old.bytes().rev().zip(new.bytes().rev());
    let back = ends.take(room).take_while(same).count();
    floor(new, new.len() - back.min(old.len() - at))
}

/// The last place at or before `at` where a character of `text` begins.
fn floor(text: &str, at: usize) -> usize {
    text.floor_char_boundary(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_keeps_the_pages_and_the_next_run_works() {
        let mut engine = Engine::new(Arc::new(Fonts::new(&[])), &crate::Place::default());
        engine.typeset("#rect()");
        let before = engine.pages();
        assert_eq!(before.len(), 1);
        let outcome = engine.crashed("#rect() #pagebreak() #rect()");
        assert!(!outcome.typeset);
        assert_eq!(outcome.messages[0].reason, Some(Reason::Crash));
        assert_eq!(engine.pages(), before);
        assert!(engine.typeset("#rect() #pagebreak() #rect()").typeset);
        assert_eq!(engine.pages().len(), 2);
    }
}
