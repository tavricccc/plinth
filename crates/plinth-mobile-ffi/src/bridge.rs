//! C ABI boundary; every `unsafe` operation of this crate is in this module.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::Path;

use serde::Serialize;

use crate::sync::{Reply, Request};
use crate::{blocks, edit, export, markdown, properties, spans, sync, templates, theme, typst};

/// Version of the interface in `plinth_mobile.h`.
pub const ABI_VERSION: u32 = 12;

/// Bytes borrowed for the duration of a call. A null `ptr` means "absent".
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlinthBytes {
    /// First byte, or null.
    pub ptr: *const u8,
    /// Number of bytes.
    pub len: usize,
}

impl PlinthBytes {
    fn new(bytes: &[u8]) -> Self {
        Self {
            ptr: bytes.as_ptr(),
            len: bytes.len(),
        }
    }

    const ABSENT: Self = Self {
        ptr: std::ptr::null(),
        len: 0,
    };

    /// # Safety
    ///
    /// `ptr` is null or valid for `len` readable bytes for as long as `'a`.
    unsafe fn slice<'a>(self) -> Option<&'a [u8]> {
        // SAFETY: guaranteed by the caller.
        (!self.ptr.is_null()).then(|| unsafe { std::slice::from_raw_parts(self.ptr, self.len) })
    }

    /// # Safety
    ///
    /// See [`PlinthBytes::slice`].
    unsafe fn text<'a>(self) -> std::borrow::Cow<'a, str> {
        // SAFETY: guaranteed by the caller.
        String::from_utf8_lossy(unsafe { self.slice() }.unwrap_or_default())
    }
}

/// Bytes owned by Rust, released with [`plinth_buffer_free`]. `ptr` is null when there is no
/// result.
#[repr(C)]
pub struct PlinthBuffer {
    /// First byte, or null.
    pub ptr: *mut u8,
    /// Number of bytes.
    pub len: usize,
}

impl PlinthBuffer {
    fn new(bytes: Vec<u8>) -> Self {
        let len = bytes.len();
        Self {
            ptr: Box::into_raw(bytes.into_boxed_slice()).cast(),
            len,
        }
    }

    fn none() -> Self {
        Self {
            ptr: std::ptr::null_mut(),
            len: 0,
        }
    }

    fn json(value: &impl Serialize) -> Self {
        serde_json::to_vec(value).map_or_else(|_| Self::none(), Self::new)
    }
}

/// Receives the response to one HTTP request; see [`plinth_http_respond`].
pub struct PlinthHttpReply(Reply);

/// Performs one HTTP request and calls [`plinth_http_respond`] before returning.
pub type PlinthHttpFn = extern "C" fn(
    context: *mut c_void,
    method: PlinthBytes,
    key: PlinthBytes,
    if_match: PlinthBytes,
    body: PlinthBytes,
    reply: *mut PlinthHttpReply,
);

/// Returns [`ABI_VERSION`].
#[unsafe(no_mangle)]
pub extern "C" fn plinth_abi_version() -> u32 {
    ABI_VERSION
}

fn packed(spans: Vec<spans::Span>) -> PlinthBuffer {
    let bytes = spans
        .into_iter()
        .flat_map(|s| [s.kind as usize, s.start, s.end, s.a, s.b])
        .flat_map(|v| (v as u32).to_ne_bytes())
        .collect();
    PlinthBuffer::new(bytes)
}

/// Editor styling of `text`: five native-endian `u32` per span (`kind`, `start`, `end`, `a`, `b`).
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_spans(text: PlinthBytes) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    packed(spans::spans(&unsafe { text.text() }))
}

/// Title, outline, word count and reading blocks of `text` as JSON.
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_parse(text: PlinthBytes) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    PlinthBuffer::json(&markdown::parse_for_mobile(&text))
}

/// The HTML file `html` as a static page, in the form of [`plinth_parse`].
///
/// # Safety
///
/// `html` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_parse_page(html: PlinthBytes) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let html = unsafe { html.text() };
    PlinthBuffer::json(&markdown::parse_page_for_mobile(&html))
}

/// Plans an editing command as JSON; no result when the default behaviour applies.
///
/// # Safety
///
/// `text` and `command` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_edit(
    text: PlinthBytes,
    start: usize,
    end: usize,
    command: PlinthBytes,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, command) = unsafe { (text.text(), command.text()) };
    edit::edit(&text, start, end, &command)
        .map_or_else(PlinthBuffer::none, |edit| PlinthBuffer::json(&edit))
}

/// Blocks and list items of `text` as JSON, in document order.
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_blocks(text: PlinthBytes) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    PlinthBuffer::json(&blocks::units(&text))
}

/// Offsets borrowed for the duration of a call.
///
/// # Safety
///
/// `ptr` is null or valid for `count` readable values for as long as `'a`.
unsafe fn offsets<'a>(ptr: *const usize, count: usize) -> &'a [usize] {
    if ptr.is_null() {
        return &[];
    }
    // SAFETY: guaranteed by the caller.
    unsafe { std::slice::from_raw_parts(ptr, count) }
}

/// Plans moving the blocks at `from` before or after the one at `to`, as JSON; no result when
/// nothing would change.
///
/// # Safety
///
/// `text` and the `count` offsets at `from` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_move_blocks(
    text: PlinthBytes,
    from: *const usize,
    count: usize,
    to: usize,
    after: bool,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, from) = unsafe { (text.text(), offsets(from, count)) };
    blocks::move_units(&text, from, to, after)
        .map_or_else(PlinthBuffer::none, |edit| PlinthBuffer::json(&edit))
}

/// Plans deleting the blocks that start at `at`, as JSON; no result when there are none.
///
/// # Safety
///
/// `text` and the `count` offsets at `at` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_delete_blocks(
    text: PlinthBytes,
    at: *const usize,
    count: usize,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, at) = unsafe { (text.text(), offsets(at, count)) };
    blocks::delete_units(&text, at)
        .map_or_else(PlinthBuffer::none, |edit| PlinthBuffer::json(&edit))
}

/// Plans inserting a copy of the blocks that start at `at` after them, as JSON.
///
/// # Safety
///
/// `text` and the `count` offsets at `at` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_duplicate_blocks(
    text: PlinthBytes,
    at: *const usize,
    count: usize,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, at) = unsafe { (text.text(), offsets(at, count)) };
    blocks::duplicate_units(&text, at)
        .map_or_else(PlinthBuffer::none, |edit| PlinthBuffer::json(&edit))
}

/// Plans putting `new` in the place of the blocks that start at `at`, as JSON.
///
/// # Safety
///
/// `text`, `new` and the `count` offsets at `at` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_replace_blocks(
    text: PlinthBytes,
    at: *const usize,
    count: usize,
    new: PlinthBytes,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, at, new) = unsafe { (text.text(), offsets(at, count), new.text()) };
    blocks::replace_units(&text, at, &new)
        .map_or_else(PlinthBuffer::none, |edit| PlinthBuffer::json(&edit))
}

/// What the end of `before`, a line up to the caret, asks to complete, as JSON; no result when it
/// is ordinary text.
///
/// # Safety
///
/// `before` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_trigger(before: PlinthBytes) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let before = unsafe { before.text() };
    edit::trigger(&before).map_or_else(PlinthBuffer::none, |found| PlinthBuffer::json(&found))
}

/// Markdown of the blocks that start at `at`.
///
/// # Safety
///
/// `text` and the `count` offsets at `at` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_extract_blocks(
    text: PlinthBytes,
    at: *const usize,
    count: usize,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, at) = unsafe { (text.text(), offsets(at, count)) };
    blocks::extract_units(&text, at).map_or_else(PlinthBuffer::none, |text| {
        PlinthBuffer::new(text.into_bytes())
    })
}

/// Destination of the link at UTF-16 offset `at`; no result when there is none.
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_link_at(text: PlinthBytes, at: usize) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    edit::link_at(&text, at).map_or_else(PlinthBuffer::none, |url| {
        PlinthBuffer::new(url.into_bytes())
    })
}

/// Note properties of `text` as JSON.
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_properties(text: PlinthBytes) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    PlinthBuffer::json(&properties::panel(&text))
}

/// Plans a change of the note properties, given as JSON, as a JSON edit; no result when it is not
/// possible without touching anything else.
///
/// # Safety
///
/// `text` and `change` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_change_properties(
    text: PlinthBytes,
    change: PlinthBytes,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, change) = unsafe { (text.text(), change.text()) };
    serde_json::from_str(&change)
        .ok()
        .and_then(|change| properties::change(&text, &change))
        .map_or_else(PlinthBuffer::none, |edit| PlinthBuffer::json(&edit))
}

/// Built-in themes as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn plinth_themes() -> PlinthBuffer {
    PlinthBuffer::json(&theme::mobile_themes())
}

/// Templates for new notes as JSON: the user's own in the library `root` and the built-in ones,
/// filled in for `date` (`YYYY-MM-DD`). `used` has the ids of those used last, one on each line.
///
/// # Safety
///
/// All three texts are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_templates(
    root: PlinthBytes,
    used: PlinthBytes,
    date: PlinthBytes,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (root, used, date) = unsafe { (root.text(), used.text(), date.text()) };
    let used: Vec<String> = used.lines().map(str::to_owned).collect();
    PlinthBuffer::json(&templates::templates(Path::new(&*root), &used, &date))
}

/// Three-way merge; no result when both sides changed the same lines.
///
/// # Safety
///
/// All three texts are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_merge(
    base: PlinthBytes,
    ours: PlinthBytes,
    theirs: PlinthBytes,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (base, ours, theirs) = unsafe { (base.text(), ours.text(), theirs.text()) };
    sync::merge(&base, &ours, &theirs).map_or_else(PlinthBuffer::none, |text| {
        PlinthBuffer::new(text.into_bytes())
    })
}

/// Returns the pinned example path, no buffer when skipped, or an error prefixed by !.
///
/// # Safety
/// The paths and local date must be readable UTF-8 for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_install_starter(
    root: PlinthBytes,
    support: PlinthBytes,
    date: PlinthBytes,
) -> PlinthBuffer {
    use plinth_config::sync::starter;
    // SAFETY: guaranteed by the caller.
    let (root, support, date) = unsafe { (root.text(), support.text(), date.text()) };
    let Some(today) = plinth_markdown::daily::DateKey::parse(&date) else {
        return PlinthBuffer::none();
    };
    match starter::install(Path::new(&*root), &Path::new(&*support).join("Sync"), today) {
        Ok(true) => PlinthBuffer::new(starter::PIN.as_bytes().to_vec()),
        Ok(false) => PlinthBuffer::none(),
        Err(e) => PlinthBuffer::new(format!("!{e}").into_bytes()),
    }
}

/// Draws a picture in the given size into `pixels`, which has room for four bytes for each pixel:
/// red, green, blue and alpha, not multiplied. Returns whether it could.
pub type PlinthDrawFn =
    extern "C" fn(context: *mut c_void, width: u32, height: u32, pixels: *mut u8) -> bool;

/// Encodes a `width` x `height` picture as WebP, smaller if it is too large to sync. `quality` is a
/// percentage. No result if it cannot be drawn.
///
/// # Safety
///
/// `draw` may be called with `context` on the calling thread until this function returns, and writes
/// no more than the pixels it is asked for.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_webp(
    width: u32,
    height: u32,
    quality: u8,
    draw: PlinthDrawFn,
    context: *mut c_void,
) -> PlinthBuffer {
    let pixels = |width: u32, height: u32| {
        let mut pixels = vec![0; width as usize * height as usize * 4];
        draw(context, width, height, pixels.as_mut_ptr()).then_some(pixels)
    };
    plinth_preview::shrink::compress(width, height, quality, pixels)
        .map_or_else(PlinthBuffer::none, PlinthBuffer::new)
}

/// Runs one sync of the folder `root`, blocking until it finishes. Returns an outcome as JSON.
///
/// # Safety
///
/// The paths and `identity` are valid for the duration of the call, and `http` may be called with
/// `context` on the calling thread until this function returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_sync(
    root: PlinthBytes,
    support: PlinthBytes,
    identity: PlinthBytes,
    http: PlinthHttpFn,
    context: *mut c_void,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (root, support, identity) = unsafe { (root.text(), support.text(), identity.text()) };
    let send = |request: Request<'_>| {
        let mut reply = PlinthHttpReply(Reply::default());
        http(
            context,
            PlinthBytes::new(request.method.as_bytes()),
            PlinthBytes::new(request.key.as_bytes()),
            request.if_match.map_or(PlinthBytes::ABSENT, |etag| {
                PlinthBytes::new(etag.as_bytes())
            }),
            PlinthBytes::new(request.body),
            &raw mut reply,
        );
        reply.0
    };
    PlinthBuffer::json(&sync::sync(
        Path::new(&*root),
        Path::new(&*support),
        &identity,
        send,
    ))
}

/// Stores the response of a request. `status` 0 means the server was not reached.
///
/// # Safety
///
/// `reply` is the pointer passed to the running [`PlinthHttpFn`]; `etag` and `body` are valid for
/// the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_http_respond(
    reply: *mut PlinthHttpReply,
    status: u16,
    etag: PlinthBytes,
    body: PlinthBytes,
) {
    // SAFETY: guaranteed by the caller.
    let (reply, etag, body) = unsafe { (&mut *reply, etag.slice(), body.slice()) };
    reply.0 = Reply {
        status,
        etag: etag.map(|bytes| {
            let text = String::from_utf8_lossy(bytes);
            text.trim_start_matches("W/").trim_matches('"').to_owned()
        }),
        body: body.unwrap_or_default().to_vec(),
    };
}

/// Releases a buffer returned by this library.
///
/// # Safety
///
/// `buffer` was returned by this library and has not been released yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_buffer_free(buffer: PlinthBuffer) {
    if !buffer.ptr.is_null() {
        let slice = std::ptr::slice_from_raw_parts_mut(buffer.ptr, buffer.len);
        // SAFETY: `ptr` and `len` come from `Box::into_raw` in `PlinthBuffer::new`.
        drop(unsafe { Box::from_raw(slice) });
    }
}

/// Writes `text` as a file for other apps; see [`export::write`]. Returns whether it is written.
///
/// # Safety
///
/// The arguments are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_export(
    text: PlinthBytes,
    title: PlinthBytes,
    folder: PlinthBytes,
    target: PlinthBytes,
) -> bool {
    // SAFETY: guaranteed by the caller.
    let [text, title, folder, target] = unsafe { [text, title, folder, target].map(|b| b.text()) };
    export::write(&text, &title, Path::new(&*folder), Path::new(&*target)).is_ok()
}

/// An open Typst document; see [`typst::Document`].
pub struct PlinthTypst(typst::Document);

/// Colours of the source of a Typst document, in the form of [`plinth_spans`].
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_spans(text: PlinthBytes) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    packed(typst::spans(&unsafe { text.text() }))
}

/// Outline, words and the first `lines` paragraphs of a Typst document, in the form of [`plinth_parse`].
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_parse(text: PlinthBytes, lines: usize) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    PlinthBuffer::json(&typst::parse(&text, lines))
}

/// Plans an editing command in a Typst document, in the form of [`plinth_edit`].
///
/// # Safety
///
/// `text` and `command` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_edit(
    text: PlinthBytes,
    start: usize,
    end: usize,
    command: PlinthBytes,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, command) = unsafe { (text.text(), command.text()) };
    typst::edit(&text, start, end, &command)
        .map_or_else(PlinthBuffer::none, |edit| PlinthBuffer::json(&edit))
}

/// Opens the document `file` in the library `root`; an empty `root` allows it no other files. The bundled
/// fonts are in the folder `fonts`. Released with [`plinth_typst_close`].
///
/// # Safety
///
/// The paths are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_open(
    root: PlinthBytes,
    file: PlinthBytes,
    fonts: PlinthBytes,
) -> *mut PlinthTypst {
    // SAFETY: guaranteed by the caller.
    let [root, file, fonts] = unsafe { [root, file, fonts].map(|b| b.text()) };
    Box::into_raw(Box::new(PlinthTypst(typst::Document::new(
        &root, &file, &fonts,
    ))))
}

/// Closes a document.
///
/// # Safety
///
/// `document` comes from [`plinth_typst_open`], is not closed yet, and no other call uses it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_close(document: *mut PlinthTypst) {
    // SAFETY: guaranteed by the caller.
    drop(unsafe { Box::from_raw(document) });
}

/// Typesets `text` as [`typst::Typeset`] in JSON.
///
/// # Safety
///
/// `document` is open and used by no other call at the same time; `text` is valid for the duration of
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_typeset(
    document: *mut PlinthTypst,
    text: PlinthBytes,
    utc_offset: i32,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let (document, text) = unsafe { (&mut *document, text.text()) };
    PlinthBuffer::json(&document.0.typeset(&text, utc_offset))
}

/// The pixels of the part of a page at `x`, `y` points, `width` times `height` in RGBA; no result if
/// there is no such page or it would be too large.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_picture(
    document: *const PlinthTypst,
    page: usize,
    x: f64,
    y: f64,
    scale: f64,
    width: u32,
    height: u32,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.picture(page, (x, y), scale, width, height))
        .map_or_else(PlinthBuffer::none, PlinthBuffer::new)
}

/// Where a tap on a page leads, as [`typst::Goal`] in JSON.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_click(
    document: *const PlinthTypst,
    page: usize,
    x: f64,
    y: f64,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.click(page, x, y)).map_or_else(PlinthBuffer::none, |goal| PlinthBuffer::json(&goal))
}

/// Where the text at UTF-16 offset `at` is on the pages, as [`typst::PagePlace`] in JSON.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_find(
    document: *const PlinthTypst,
    at: usize,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.find(at)).map_or_else(PlinthBuffer::none, |place| PlinthBuffer::json(&place))
}

/// The document as PDF; no result if there is none.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_pdf(document: *const PlinthTypst) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.pdf()).map_or_else(|_| PlinthBuffer::none(), PlinthBuffer::new)
}

/// Page `page` as PNG with `scale` pixels per point; no result if there is no such page.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plinth_typst_png(
    document: *const PlinthTypst,
    page: usize,
    scale: f64,
) -> PlinthBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.png(page, scale)).map_or_else(PlinthBuffer::none, PlinthBuffer::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> PlinthBytes {
        PlinthBytes::new(text.as_bytes())
    }

    fn take(buffer: PlinthBuffer) -> Option<Vec<u8>> {
        let view = PlinthBytes {
            ptr: buffer.ptr,
            len: buffer.len,
        };
        // SAFETY: `buffer` was just returned by the library and is released once.
        unsafe {
            let copy = view.slice().map(<[u8]>::to_vec);
            plinth_buffer_free(buffer);
            copy
        }
    }

    #[test]
    fn results_cross_the_boundary() {
        // SAFETY: all inputs are string literals.
        unsafe {
            let spans = take(plinth_spans(bytes("# 貓"))).unwrap();
            assert_eq!(spans.len() % 20, 0);
            assert_eq!(spans[..4], (spans::Kind::Heading as u32).to_ne_bytes());
            assert_eq!(take(plinth_spans(PlinthBytes::ABSENT)), Some(Vec::new()));
            assert!(take(plinth_edit(bytes("a"), 1, 1, bytes("nothing"))).is_none());
            assert!(take(plinth_edit(bytes("a"), 1, 1, bytes("bold"))).is_some());
            let at = [3usize];
            assert!(take(plinth_delete_blocks(bytes("a\n\nb"), at.as_ptr(), 1)).is_some());
            assert!(take(plinth_delete_blocks(bytes("a"), std::ptr::null(), 0)).is_none());
            assert!(take(plinth_merge(bytes("a"), bytes("b"), bytes("c"))).is_none());
        }
    }

    #[test]
    fn a_typst_document_crosses_the_boundary() {
        // SAFETY: the texts are literals, and the document is used by this thread alone until it is closed.
        unsafe {
            assert!(take(plinth_typst_spans(bytes("= a"))).is_some_and(|s| s.len() == 20));
            assert!(take(plinth_typst_edit(bytes("a"), 0, 1, bytes("bold"))).is_some());
            assert!(take(plinth_typst_edit(bytes("a"), 0, 1, bytes("task"))).is_none());
            let document =
                plinth_typst_open(bytes(""), bytes(""), bytes(typst::tests::FONTS_OF_WINDOWS));
            assert!(take(plinth_typst_pdf(document)).is_none());
            let made = take(plinth_typst_typeset(document, bytes("#rect()"), 0)).unwrap();
            assert!(
                String::from_utf8(made)
                    .unwrap()
                    .contains("\"typeset\":true")
            );
            let picture = take(plinth_typst_picture(document, 0, 0.0, 0.0, 1.0, 4, 3));
            assert_eq!(picture.map(|p| p.len()), Some(4 * 3 * 4));
            assert!(take(plinth_typst_picture(document, 7, 0.0, 0.0, 1.0, 4, 3)).is_none());
            assert!(take(plinth_typst_click(document, 7, 0.0, 0.0)).is_none());
            assert!(take(plinth_typst_find(document, 0)).is_none());
            assert!(take(plinth_typst_png(document, 0, 1.0)).is_some());
            plinth_typst_close(document);
        }
    }

    #[test]
    fn sync_calls_back_for_every_request() {
        extern "C" fn refuse(
            context: *mut c_void,
            _: PlinthBytes,
            key: PlinthBytes,
            _: PlinthBytes,
            _: PlinthBytes,
            reply: *mut PlinthHttpReply,
        ) {
            // SAFETY: `context` points to the counter below; `reply` comes from `plinth_sync`.
            unsafe {
                *context.cast::<u32>() += 1;
                assert_eq!(key.text(), "manifest.json");
                plinth_http_respond(reply, 401, PlinthBytes::ABSENT, PlinthBytes::ABSENT);
            }
        }
        let dir = std::env::temp_dir();
        let root = dir.join(format!("plinth-ffi-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.to_string_lossy();
        let mut calls = 0u32;
        // SAFETY: the inputs and the counter outlive the call.
        let outcome = unsafe {
            take(plinth_sync(
                bytes(&root),
                bytes(&root),
                bytes("x"),
                refuse,
                (&raw mut calls).cast(),
            ))
        };
        let outcome = String::from_utf8(outcome.unwrap()).unwrap();
        assert!(outcome.contains("\"unauthorized\""), "{outcome}");
        assert_eq!(calls, 1);
    }
}
