#ifndef DAYLEAF_MOBILE_H
#define DAYLEAF_MOBILE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* Keep in step with crates/dayleaf-mobile-ffi/src/bridge.rs. */

/** Bytes borrowed for the duration of a call; a null `ptr` means "absent". */
typedef struct DayleafBytes {
    const uint8_t *_Nullable ptr;
    size_t len;
} DayleafBytes;

/** Bytes owned by Rust; release with dayleaf_buffer_free(). `ptr` is null when there is no result. */
typedef struct DayleafBuffer {
    uint8_t *_Nullable ptr;
    size_t len;
} DayleafBuffer;

typedef struct DayleafHttpReply DayleafHttpReply;

/** Performs one HTTP request and calls dayleaf_http_respond() before returning. */
typedef void (*DayleafHttpFn)(void *_Nullable context,
                             DayleafBytes method,
                             DayleafBytes key,
                             DayleafBytes if_match,
                             DayleafBytes body,
                             DayleafHttpReply *_Nonnull reply);

uint32_t dayleaf_abi_version(void);
void dayleaf_buffer_free(DayleafBuffer buffer);

/** Five uint32_t per span: kind, start, end, a, b (UTF-16 offsets; kinds in src/spans.rs). */
DayleafBuffer dayleaf_spans(DayleafBytes text);
/** JSON: title, wordCount, frontmatter, headings, blocks. */
DayleafBuffer dayleaf_parse(DayleafBytes text);
/** The same for an HTML file as a static page: nothing in it runs or loads from the web. */
DayleafBuffer dayleaf_parse_page(DayleafBytes html);
/** JSON edit, or no result when the text view's default applies. */
DayleafBuffer dayleaf_edit(DayleafBytes text, size_t start, size_t end, DayleafBytes command);
/** JSON: start, end, depth, list for every block and list item. */
DayleafBuffer dayleaf_blocks(DayleafBytes text);
/** JSON edits for the blocks that start at the given offsets, or no result when nothing changes. */
DayleafBuffer dayleaf_move_blocks(DayleafBytes text, const size_t *_Nullable from, size_t count,
                                size_t to, bool after);
DayleafBuffer dayleaf_delete_blocks(DayleafBytes text, const size_t *_Nullable at, size_t count);
DayleafBuffer dayleaf_duplicate_blocks(DayleafBytes text, const size_t *_Nullable at, size_t count);
/** Puts `replacement` in the place of the blocks; the edit selects it. */
DayleafBuffer dayleaf_replace_blocks(DayleafBytes text, const size_t *_Nullable at, size_t count,
                                   DayleafBytes replacement);
/** JSON: link, start, query for what a line up to the caret asks to complete. */
DayleafBuffer dayleaf_trigger(DayleafBytes before);
/** Markdown of the blocks that start at the given offsets. */
DayleafBuffer dayleaf_extract_blocks(DayleafBytes text, const size_t *_Nullable at, size_t count);
DayleafBuffer dayleaf_link_at(DayleafBytes text, size_t at);
/** JSON: readable, source, fields of the YAML front matter; see src/properties.rs. */
DayleafBuffer dayleaf_properties(DayleafBytes text);
/** JSON edit for a change given as JSON, or no result when it is not possible. */
DayleafBuffer dayleaf_change_properties(DayleafBytes text, DayleafBytes change);
/** Writes a note as HTML or Markdown, by the extension of `target`; see src/export.rs. */
bool dayleaf_export(DayleafBytes text, DayleafBytes title, DayleafBytes folder, DayleafBytes target);
DayleafBuffer dayleaf_themes(void);
/** JSON: id, name, text of every template, filled in for `date`. `used` has the ids of those used
    last, one on each line; they come first. */
DayleafBuffer dayleaf_templates(DayleafBytes root, DayleafBytes used, DayleafBytes date);
/** Merged text, or no result when both sides changed the same lines. */
DayleafBuffer dayleaf_merge(DayleafBytes base, DayleafBytes ours, DayleafBytes theirs);

/** Returns the pinned path, no buffer if skipped, or ! followed by a filesystem error. */
DayleafBuffer dayleaf_install_starter(DayleafBytes root, DayleafBytes support, DayleafBytes date);

/** Draws a picture in this size into `pixels`: red, green, blue and alpha of each pixel, the alpha not
    multiplied. Returns whether it could. */
typedef bool (*DayleafDrawFn)(void *_Nullable context, uint32_t width, uint32_t height, uint8_t *_Nonnull pixels);
/** WebP file of a picture, smaller if it is too large to sync. `quality` is a percentage. */
DayleafBuffer dayleaf_webp(uint32_t width,
                         uint32_t height,
                         uint8_t quality,
                         DayleafDrawFn _Nonnull draw,
                         void *_Nullable context);

/** Blocks until one sync has finished; JSON: localChanged, swept, conflicts, error, message. `support`
    gets the folders Sync, with the state of the sync, and Trash, with notes deleted elsewhere. */
DayleafBuffer dayleaf_sync(DayleafBytes root,
                         DayleafBytes support,
                         DayleafBytes identity,
                         DayleafHttpFn _Nonnull http,
                         void *_Nullable context);
/** `status` 0 means the server was not reached; `body` is then the reason. */
void dayleaf_http_respond(DayleafHttpReply *_Nonnull reply,
                         uint16_t status,
                         DayleafBytes etag,
                         DayleafBytes body);

/** An open Typst document. Its calls block, and only one may run at a time. Places in the text are
    UTF-16 offsets, those on a page points; pages count from 0. */
typedef struct DayleafTypst DayleafTypst;

/** The source of a Typst document in the form of dayleaf_spans(), dayleaf_parse() and dayleaf_edit(). */
DayleafBuffer dayleaf_typst_spans(DayleafBytes text);
DayleafBuffer dayleaf_typst_parse(DayleafBytes text, size_t lines);
DayleafBuffer dayleaf_typst_edit(DayleafBytes text, size_t start, size_t end, DayleafBytes command);

/** An empty `root` allows the document no other files. `fonts` is the folder of the bundled fonts. */
DayleafTypst *_Nonnull dayleaf_typst_open(DayleafBytes root, DayleafBytes file, DayleafBytes fonts);
void dayleaf_typst_close(DayleafTypst *_Nonnull document);
/** JSON: typeset, files, pages, messages; see src/typst.rs. */
DayleafBuffer dayleaf_typst_typeset(DayleafTypst *_Nonnull document, DayleafBytes text, int32_t utc_offset);
/** Opaque RGBA pixels of a part of a page, `scale` for each point. */
DayleafBuffer dayleaf_typst_picture(const DayleafTypst *_Nonnull document, size_t page, double x, double y,
                                  double scale, uint32_t width, uint32_t height);
/** JSON: kind (text, file, page, url) and where a tap leads, or no result. */
DayleafBuffer dayleaf_typst_click(const DayleafTypst *_Nonnull document, size_t page, double x, double y);
/** JSON: page, x, y of the text at `at`, or no result. */
DayleafBuffer dayleaf_typst_find(const DayleafTypst *_Nonnull document, size_t at);
DayleafBuffer dayleaf_typst_pdf(const DayleafTypst *_Nonnull document);
DayleafBuffer dayleaf_typst_png(const DayleafTypst *_Nonnull document, size_t page, double scale);

#endif
