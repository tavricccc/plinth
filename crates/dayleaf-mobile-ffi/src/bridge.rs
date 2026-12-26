//! C ABI boundary; every `unsafe` operation of this crate is in this module.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::Path;

use serde::Serialize;

use crate::sync::{Reply, Request};
use crate::{blocks, edit, export, markdown, properties, spans, sync, templates, theme, typst};

/// Version of the interface in `dayleaf_mobile.h`.
pub const ABI_VERSION: u32 = 12;

/// Bytes borrowed for the duration of a call. A null `ptr` means "absent".
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DayleafBytes {
    /// First byte, or null.
    pub ptr: *const u8,
    /// Number of bytes.
    pub len: usize,
}

impl DayleafBytes {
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
    /// See [`DayleafBytes::slice`].
    unsafe fn text<'a>(self) -> std::borrow::Cow<'a, str> {
        // SAFETY: guaranteed by the caller.
        String::from_utf8_lossy(unsafe { self.slice() }.unwrap_or_default())
    }
}

/// Bytes owned by Rust, released with [`dayleaf_buffer_free`]. `ptr` is null when there is no
/// result.
#[repr(C)]
pub struct DayleafBuffer {
    /// First byte, or null.
    pub ptr: *mut u8,
    /// Number of bytes.
    pub len: usize,
}

impl DayleafBuffer {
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

/// Receives the response to one HTTP request; see [`dayleaf_http_respond`].
pub struct DayleafHttpReply(Reply);

/// Performs one HTTP request and calls [`dayleaf_http_respond`] before returning.
pub type DayleafHttpFn = extern "C" fn(
    context: *mut c_void,
    method: DayleafBytes,
    key: DayleafBytes,
    if_match: DayleafBytes,
    body: DayleafBytes,
    reply: *mut DayleafHttpReply,
);

/// Returns [`ABI_VERSION`].
#[unsafe(no_mangle)]
pub extern "C" fn dayleaf_abi_version() -> u32 {
    ABI_VERSION
}

fn packed(spans: Vec<spans::Span>) -> DayleafBuffer {
    let bytes = spans
        .into_iter()
        .flat_map(|s| [s.kind as usize, s.start, s.end, s.a, s.b])
        .flat_map(|v| (v as u32).to_ne_bytes())
        .collect();
    DayleafBuffer::new(bytes)
}

/// Editor styling of `text`: five native-endian `u32` per span (`kind`, `start`, `end`, `a`, `b`).
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_spans(text: DayleafBytes) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    packed(spans::spans(&unsafe { text.text() }))
}

/// Title, outline, word count and reading blocks of `text` as JSON.
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_parse(text: DayleafBytes) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    DayleafBuffer::json(&markdown::parse_for_mobile(&text))
}

/// The HTML file `html` as a static page, in the form of [`dayleaf_parse`].
///
/// # Safety
///
/// `html` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_parse_page(html: DayleafBytes) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let html = unsafe { html.text() };
    DayleafBuffer::json(&markdown::parse_page_for_mobile(&html))
}

/// Plans an editing command as JSON; no result when the default behaviour applies.
///
/// # Safety
///
/// `text` and `command` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_edit(
    text: DayleafBytes,
    start: usize,
    end: usize,
    command: DayleafBytes,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, command) = unsafe { (text.text(), command.text()) };
    edit::edit(&text, start, end, &command)
        .map_or_else(DayleafBuffer::none, |edit| DayleafBuffer::json(&edit))
}

/// Blocks and list items of `text` as JSON, in document order.
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_blocks(text: DayleafBytes) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    DayleafBuffer::json(&blocks::units(&text))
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
pub unsafe extern "C" fn dayleaf_move_blocks(
    text: DayleafBytes,
    from: *const usize,
    count: usize,
    to: usize,
    after: bool,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, from) = unsafe { (text.text(), offsets(from, count)) };
    blocks::move_units(&text, from, to, after)
        .map_or_else(DayleafBuffer::none, |edit| DayleafBuffer::json(&edit))
}

/// Plans deleting the blocks that start at `at`, as JSON; no result when there are none.
///
/// # Safety
///
/// `text` and the `count` offsets at `at` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_delete_blocks(
    text: DayleafBytes,
    at: *const usize,
    count: usize,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, at) = unsafe { (text.text(), offsets(at, count)) };
    blocks::delete_units(&text, at)
        .map_or_else(DayleafBuffer::none, |edit| DayleafBuffer::json(&edit))
}

/// Plans inserting a copy of the blocks that start at `at` after them, as JSON.
///
/// # Safety
///
/// `text` and the `count` offsets at `at` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_duplicate_blocks(
    text: DayleafBytes,
    at: *const usize,
    count: usize,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, at) = unsafe { (text.text(), offsets(at, count)) };
    blocks::duplicate_units(&text, at)
        .map_or_else(DayleafBuffer::none, |edit| DayleafBuffer::json(&edit))
}

/// Plans putting `new` in the place of the blocks that start at `at`, as JSON.
///
/// # Safety
///
/// `text`, `new` and the `count` offsets at `at` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_replace_blocks(
    text: DayleafBytes,
    at: *const usize,
    count: usize,
    new: DayleafBytes,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, at, new) = unsafe { (text.text(), offsets(at, count), new.text()) };
    blocks::replace_units(&text, at, &new)
        .map_or_else(DayleafBuffer::none, |edit| DayleafBuffer::json(&edit))
}

/// What the end of `before`, a line up to the caret, asks to complete, as JSON; no result when it
/// is ordinary text.
///
/// # Safety
///
/// `before` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_trigger(before: DayleafBytes) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let before = unsafe { before.text() };
    edit::trigger(&before).map_or_else(DayleafBuffer::none, |found| DayleafBuffer::json(&found))
}

/// Markdown of the blocks that start at `at`.
///
/// # Safety
///
/// `text` and the `count` offsets at `at` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_extract_blocks(
    text: DayleafBytes,
    at: *const usize,
    count: usize,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, at) = unsafe { (text.text(), offsets(at, count)) };
    blocks::extract_units(&text, at).map_or_else(DayleafBuffer::none, |text| {
        DayleafBuffer::new(text.into_bytes())
    })
}

/// Destination of the link at UTF-16 offset `at`; no result when there is none.
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_link_at(text: DayleafBytes, at: usize) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    edit::link_at(&text, at).map_or_else(DayleafBuffer::none, |url| {
        DayleafBuffer::new(url.into_bytes())
    })
}

/// Note properties of `text` as JSON.
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_properties(text: DayleafBytes) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    DayleafBuffer::json(&properties::panel(&text))
}

/// Plans a change of the note properties, given as JSON, as a JSON edit; no result when it is not
/// possible without touching anything else.
///
/// # Safety
///
/// `text` and `change` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_change_properties(
    text: DayleafBytes,
    change: DayleafBytes,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, change) = unsafe { (text.text(), change.text()) };
    serde_json::from_str(&change)
        .ok()
        .and_then(|change| properties::change(&text, &change))
        .map_or_else(DayleafBuffer::none, |edit| DayleafBuffer::json(&edit))
}

/// Built-in themes as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn dayleaf_themes() -> DayleafBuffer {
    DayleafBuffer::json(&theme::mobile_themes())
}

/// Templates for new notes as JSON: the user's own in the library `root` and the built-in ones,
/// filled in for `date` (`YYYY-MM-DD`). `used` has the ids of those used last, one on each line.
///
/// # Safety
///
/// All three texts are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_templates(
    root: DayleafBytes,
    used: DayleafBytes,
    date: DayleafBytes,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (root, used, date) = unsafe { (root.text(), used.text(), date.text()) };
    let used: Vec<String> = used.lines().map(str::to_owned).collect();
    DayleafBuffer::json(&templates::templates(Path::new(&*root), &used, &date))
}

/// Three-way merge; no result when both sides changed the same lines.
///
/// # Safety
///
/// All three texts are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_merge(
    base: DayleafBytes,
    ours: DayleafBytes,
    theirs: DayleafBytes,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (base, ours, theirs) = unsafe { (base.text(), ours.text(), theirs.text()) };
    sync::merge(&base, &ours, &theirs).map_or_else(DayleafBuffer::none, |text| {
        DayleafBuffer::new(text.into_bytes())
    })
}

/// Returns the pinned example path, no buffer when skipped, or an error prefixed by !.
///
/// # Safety
/// The paths and local date must be readable UTF-8 for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_install_starter(
    root: DayleafBytes,
    support: DayleafBytes,
    date: DayleafBytes,
) -> DayleafBuffer {
    use dayleaf_config::sync::starter;
    // SAFETY: guaranteed by the caller.
    let (root, support, date) = unsafe { (root.text(), support.text(), date.text()) };
    let Some(today) = dayleaf_markdown::daily::DateKey::parse(&date) else {
        return DayleafBuffer::none();
    };
    match starter::install(Path::new(&*root), &Path::new(&*support).join("Sync"), today) {
        Ok(true) => DayleafBuffer::new(starter::PIN.as_bytes().to_vec()),
        Ok(false) => DayleafBuffer::none(),
        Err(e) => DayleafBuffer::new(format!("!{e}").into_bytes()),
    }
}

/// Draws a picture in the given size into `pixels`, which has room for four bytes for each pixel:
/// red, green, blue and alpha, not multiplied. Returns whether it could.
pub type DayleafDrawFn =
    extern "C" fn(context: *mut c_void, width: u32, height: u32, pixels: *mut u8) -> bool;

/// Encodes a `width` x `height` picture as WebP, smaller if it is too large to sync. `quality` is a
/// percentage. No result if it cannot be drawn.
///
/// # Safety
///
/// `draw` may be called with `context` on the calling thread until this function returns, and writes
/// no more than the pixels it is asked for.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_webp(
    width: u32,
    height: u32,
    quality: u8,
    draw: DayleafDrawFn,
    context: *mut c_void,
) -> DayleafBuffer {
    let pixels = |width: u32, height: u32| {
        let mut pixels = vec![0; width as usize * height as usize * 4];
        draw(context, width, height, pixels.as_mut_ptr()).then_some(pixels)
    };
    dayleaf_preview::shrink::compress(width, height, quality, pixels)
        .map_or_else(DayleafBuffer::none, DayleafBuffer::new)
}

/// Runs one sync of the folder `root`, blocking until it finishes. Returns an outcome as JSON.
///
/// # Safety
///
/// The paths and `identity` are valid for the duration of the call, and `http` may be called with
/// `context` on the calling thread until this function returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_sync(
    root: DayleafBytes,
    support: DayleafBytes,
    identity: DayleafBytes,
    http: DayleafHttpFn,
    context: *mut c_void,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (root, support, identity) = unsafe { (root.text(), support.text(), identity.text()) };
    let send = |request: Request<'_>| {
        let mut reply = DayleafHttpReply(Reply::default());
        http(
            context,
            DayleafBytes::new(request.method.as_bytes()),
            DayleafBytes::new(request.key.as_bytes()),
            request.if_match.map_or(DayleafBytes::ABSENT, |etag| {
                DayleafBytes::new(etag.as_bytes())
            }),
            DayleafBytes::new(request.body),
            &raw mut reply,
        );
        reply.0
    };
    DayleafBuffer::json(&sync::sync(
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
/// `reply` is the pointer passed to the running [`DayleafHttpFn`]; `etag` and `body` are valid for
/// the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_http_respond(
    reply: *mut DayleafHttpReply,
    status: u16,
    etag: DayleafBytes,
    body: DayleafBytes,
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
pub unsafe extern "C" fn dayleaf_buffer_free(buffer: DayleafBuffer) {
    if !buffer.ptr.is_null() {
        let slice = std::ptr::slice_from_raw_parts_mut(buffer.ptr, buffer.len);
        // SAFETY: `ptr` and `len` come from `Box::into_raw` in `DayleafBuffer::new`.
        drop(unsafe { Box::from_raw(slice) });
    }
}

/// Writes `text` as a file for other apps; see [`export::write`]. Returns whether it is written.
///
/// # Safety
///
/// The arguments are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_export(
    text: DayleafBytes,
    title: DayleafBytes,
    folder: DayleafBytes,
    target: DayleafBytes,
) -> bool {
    // SAFETY: guaranteed by the caller.
    let [text, title, folder, target] = unsafe { [text, title, folder, target].map(|b| b.text()) };
    export::write(&text, &title, Path::new(&*folder), Path::new(&*target)).is_ok()
}

/// An open Typst document; see [`typst::Document`].
pub struct DayleafTypst(typst::Document);

/// Colours of the source of a Typst document, in the form of [`dayleaf_spans`].
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_spans(text: DayleafBytes) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    packed(typst::spans(&unsafe { text.text() }))
}

/// Outline, words and the first `lines` paragraphs of a Typst document, in the form of [`dayleaf_parse`].
///
/// # Safety
///
/// `text` is valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_parse(text: DayleafBytes, lines: usize) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let text = unsafe { text.text() };
    DayleafBuffer::json(&typst::parse(&text, lines))
}

/// Plans an editing command in a Typst document, in the form of [`dayleaf_edit`].
///
/// # Safety
///
/// `text` and `command` are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_edit(
    text: DayleafBytes,
    start: usize,
    end: usize,
    command: DayleafBytes,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (text, command) = unsafe { (text.text(), command.text()) };
    typst::edit(&text, start, end, &command)
        .map_or_else(DayleafBuffer::none, |edit| DayleafBuffer::json(&edit))
}

/// Opens the document `file` in the library `root`; an empty `root` allows it no other files. The bundled
/// fonts are in the folder `fonts`. Released with [`dayleaf_typst_close`].
///
/// # Safety
///
/// The paths are valid for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_open(
    root: DayleafBytes,
    file: DayleafBytes,
    fonts: DayleafBytes,
) -> *mut DayleafTypst {
    // SAFETY: guaranteed by the caller.
    let [root, file, fonts] = unsafe { [root, file, fonts].map(|b| b.text()) };
    Box::into_raw(Box::new(DayleafTypst(typst::Document::new(
        &root, &file, &fonts,
    ))))
}

/// Closes a document.
///
/// # Safety
///
/// `document` comes from [`dayleaf_typst_open`], is not closed yet, and no other call uses it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_close(document: *mut DayleafTypst) {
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
pub unsafe extern "C" fn dayleaf_typst_typeset(
    document: *mut DayleafTypst,
    text: DayleafBytes,
    utc_offset: i32,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let (document, text) = unsafe { (&mut *document, text.text()) };
    DayleafBuffer::json(&document.0.typeset(&text, utc_offset))
}

/// The pixels of the part of a page at `x`, `y` points, `width` times `height` in RGBA; no result if
/// there is no such page or it would be too large.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_picture(
    document: *const DayleafTypst,
    page: usize,
    x: f64,
    y: f64,
    scale: f64,
    width: u32,
    height: u32,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.picture(page, (x, y), scale, width, height))
        .map_or_else(DayleafBuffer::none, DayleafBuffer::new)
}

/// Where a tap on a page leads, as [`typst::Goal`] in JSON.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_click(
    document: *const DayleafTypst,
    page: usize,
    x: f64,
    y: f64,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.click(page, x, y))
        .map_or_else(DayleafBuffer::none, |goal| DayleafBuffer::json(&goal))
}

/// Where the text at UTF-16 offset `at` is on the pages, as [`typst::PagePlace`] in JSON.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_find(
    document: *const DayleafTypst,
    at: usize,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.find(at)).map_or_else(DayleafBuffer::none, |place| DayleafBuffer::json(&place))
}

/// The document as PDF; no result if there is none.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_pdf(document: *const DayleafTypst) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.pdf()).map_or_else(|_| DayleafBuffer::none(), DayleafBuffer::new)
}

/// Page `page` as PNG with `scale` pixels per point; no result if there is no such page.
///
/// # Safety
///
/// `document` is open and not being typeset.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dayleaf_typst_png(
    document: *const DayleafTypst,
    page: usize,
    scale: f64,
) -> DayleafBuffer {
    // SAFETY: guaranteed by the caller.
    let document = unsafe { &*document };
    (document.0.png(page, scale)).map_or_else(DayleafBuffer::none, DayleafBuffer::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> DayleafBytes {
        DayleafBytes::new(text.as_bytes())
    }

    fn take(buffer: DayleafBuffer) -> Option<Vec<u8>> {
        let view = DayleafBytes {
            ptr: buffer.ptr,
            len: buffer.len,
        };
        // SAFETY: `buffer` was just returned by the library and is released once.
        unsafe {
            let copy = view.slice().map(<[u8]>::to_vec);
            dayleaf_buffer_free(buffer);
            copy
        }
    }

    #[test]
    fn results_cross_the_boundary() {
        // SAFETY: all inputs are string literals.
        unsafe {
            let spans = take(dayleaf_spans(bytes("# 貓"))).unwrap();
            assert_eq!(spans.len() % 20, 0);
            assert_eq!(spans[..4], (spans::Kind::Heading as u32).to_ne_bytes());
            assert_eq!(take(dayleaf_spans(DayleafBytes::ABSENT)), Some(Vec::new()));
            assert!(take(dayleaf_edit(bytes("a"), 1, 1, bytes("nothing"))).is_none());
            assert!(take(dayleaf_edit(bytes("a"), 1, 1, bytes("bold"))).is_some());
            let at = [3usize];
            assert!(take(dayleaf_delete_blocks(bytes("a\n\nb"), at.as_ptr(), 1)).is_some());
            assert!(take(dayleaf_delete_blocks(bytes("a"), std::ptr::null(), 0)).is_none());
            assert!(take(dayleaf_merge(bytes("a"), bytes("b"), bytes("c"))).is_none());
        }
    }

    #[test]
    fn a_typst_document_crosses_the_boundary() {
        // SAFETY: the texts are literals, and the document is used by this thread alone until it is closed.
        unsafe {
            assert!(take(dayleaf_typst_spans(bytes("= a"))).is_some_and(|s| s.len() == 20));
            assert!(take(dayleaf_typst_edit(bytes("a"), 0, 1, bytes("bold"))).is_some());
            assert!(take(dayleaf_typst_edit(bytes("a"), 0, 1, bytes("task"))).is_none());
            let document =
                dayleaf_typst_open(bytes(""), bytes(""), bytes(typst::tests::FONTS_OF_WINDOWS));
            assert!(take(dayleaf_typst_pdf(document)).is_none());
            let made = take(dayleaf_typst_typeset(document, bytes("#rect()"), 0)).unwrap();
            assert!(
                String::from_utf8(made)
                    .unwrap()
                    .contains("\"typeset\":true")
            );
            let picture = take(dayleaf_typst_picture(document, 0, 0.0, 0.0, 1.0, 4, 3));
            assert_eq!(picture.map(|p| p.len()), Some(4 * 3 * 4));
            assert!(take(dayleaf_typst_picture(document, 7, 0.0, 0.0, 1.0, 4, 3)).is_none());
            assert!(take(dayleaf_typst_click(document, 7, 0.0, 0.0)).is_none());
            assert!(take(dayleaf_typst_find(document, 0)).is_none());
            assert!(take(dayleaf_typst_png(document, 0, 1.0)).is_some());
            dayleaf_typst_close(document);
        }
    }

    #[test]
    fn sync_calls_back_for_every_request() {
        extern "C" fn refuse(
            context: *mut c_void,
            _: DayleafBytes,
            key: DayleafBytes,
            _: DayleafBytes,
            _: DayleafBytes,
            reply: *mut DayleafHttpReply,
        ) {
            // SAFETY: `context` points to the counter below; `reply` comes from `dayleaf_sync`.
            unsafe {
                *context.cast::<u32>() += 1;
                assert_eq!(key.text(), "manifest.json");
                dayleaf_http_respond(reply, 401, DayleafBytes::ABSENT, DayleafBytes::ABSENT);
            }
        }
        let dir = std::env::temp_dir();
        let root = dir.join(format!("dayleaf-ffi-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.to_string_lossy();
        let mut calls = 0u32;
        // SAFETY: the inputs and the counter outlive the call.
        let outcome = unsafe {
            take(dayleaf_sync(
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
