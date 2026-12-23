#ifndef PLINTH_MOBILE_H
#define PLINTH_MOBILE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* Keep in step with crates/plinth-mobile-ffi/src/bridge.rs. */

/** Bytes borrowed for the duration of a call; a null `ptr` means "absent". */
typedef struct PlinthBytes {
    const uint8_t *_Nullable ptr;
    size_t len;
} PlinthBytes;

/** Bytes owned by Rust; release with plinth_buffer_free(). `ptr` is null when there is no result. */
typedef struct PlinthBuffer {
    uint8_t *_Nullable ptr;
    size_t len;
} PlinthBuffer;

typedef struct PlinthHttpReply PlinthHttpReply;

/** Performs one HTTP request and calls plinth_http_respond() before returning. */
typedef void (*PlinthHttpFn)(void *_Nullable context,
                             PlinthBytes method,
                             PlinthBytes key,
                             PlinthBytes if_match,
                             PlinthBytes body,
                             PlinthHttpReply *_Nonnull reply);

uint32_t plinth_abi_version(void);
void plinth_buffer_free(PlinthBuffer buffer);

/** Five uint32_t per span: kind, start, end, a, b (UTF-16 offsets; kinds in src/spans.rs). */
PlinthBuffer plinth_spans(PlinthBytes text);
/** JSON: title, wordCount, frontmatter, headings, blocks. */
PlinthBuffer plinth_parse(PlinthBytes text);
/** The same for an HTML file as a static page: nothing in it runs or loads from the web. */
PlinthBuffer plinth_parse_page(PlinthBytes html);
/** JSON edit, or no result when the text view's default applies. */
PlinthBuffer plinth_edit(PlinthBytes text, size_t start, size_t end, PlinthBytes command);
/** JSON: start, end, depth, list for every block and list item. */
PlinthBuffer plinth_blocks(PlinthBytes text);
/** JSON edits for the blocks that start at the given offsets, or no result when nothing changes. */
PlinthBuffer plinth_move_blocks(PlinthBytes text, const size_t *_Nullable from, size_t count,
                                size_t to, bool after);
PlinthBuffer plinth_delete_blocks(PlinthBytes text, const size_t *_Nullable at, size_t count);
PlinthBuffer plinth_duplicate_blocks(PlinthBytes text, const size_t *_Nullable at, size_t count);
/** Puts `replacement` in the place of the blocks; the edit selects it. */
PlinthBuffer plinth_replace_blocks(PlinthBytes text, const size_t *_Nullable at, size_t count,
                                   PlinthBytes replacement);
/** JSON: link, start, query for what a line up to the caret asks to complete. */
PlinthBuffer plinth_trigger(PlinthBytes before);
/** Markdown of the blocks that start at the given offsets. */
PlinthBuffer plinth_extract_blocks(PlinthBytes text, const size_t *_Nullable at, size_t count);
PlinthBuffer plinth_link_at(PlinthBytes text, size_t at);
/** JSON: readable, source, fields of the YAML front matter; see src/properties.rs. */
PlinthBuffer plinth_properties(PlinthBytes text);
/** JSON edit for a change given as JSON, or no result when it is not possible. */
PlinthBuffer plinth_change_properties(PlinthBytes text, PlinthBytes change);
/** Writes a note as HTML or Markdown, by the extension of `target`; see src/export.rs. */
bool plinth_export(PlinthBytes text, PlinthBytes title, PlinthBytes folder, PlinthBytes target);
PlinthBuffer plinth_themes(void);
/** JSON: id, name, text of every template, filled in for `date`. `used` has the ids of those used
    last, one on each line; they come first. */
PlinthBuffer plinth_templates(PlinthBytes root, PlinthBytes used, PlinthBytes date);
/** Merged text, or no result when both sides changed the same lines. */
PlinthBuffer plinth_merge(PlinthBytes base, PlinthBytes ours, PlinthBytes theirs);

/** Returns the pinned path, no buffer if skipped, or ! followed by a filesystem error. */
PlinthBuffer plinth_install_starter(PlinthBytes root, PlinthBytes support, PlinthBytes date);

/** Draws a picture in this size into `pixels`: red, green, blue and alpha of each pixel, the alpha not
    multiplied. Returns whether it could. */
typedef bool (*PlinthDrawFn)(void *_Nullable context, uint32_t width, uint32_t height, uint8_t *_Nonnull pixels);
/** WebP file of a picture, smaller if it is too large to sync. `quality` is a percentage. */
PlinthBuffer plinth_webp(uint32_t width,
                         uint32_t height,
                         uint8_t quality,
                         PlinthDrawFn _Nonnull draw,
                         void *_Nullable context);

/** Blocks until one sync has finished; JSON: localChanged, swept, conflicts, error, message. `support`
    gets the folders Sync, with the state of the sync, and Trash, with notes deleted elsewhere. */
PlinthBuffer plinth_sync(PlinthBytes root,
                         PlinthBytes support,
                         PlinthBytes identity,
                         PlinthHttpFn _Nonnull http,
                         void *_Nullable context);
/** `status` 0 means the server was not reached; `body` is then the reason. */
void plinth_http_respond(PlinthHttpReply *_Nonnull reply,
                         uint16_t status,
                         PlinthBytes etag,
                         PlinthBytes body);

/** An open Typst document. Its calls block, and only one may run at a time. Places in the text are
    UTF-16 offsets, those on a page points; pages count from 0. */
typedef struct PlinthTypst PlinthTypst;

/** The source of a Typst document in the form of plinth_spans(), plinth_parse() and plinth_edit(). */
PlinthBuffer plinth_typst_spans(PlinthBytes text);
PlinthBuffer plinth_typst_parse(PlinthBytes text, size_t lines);
PlinthBuffer plinth_typst_edit(PlinthBytes text, size_t start, size_t end, PlinthBytes command);

/** An empty `root` allows the document no other files. `fonts` is the folder of the bundled fonts. */
PlinthTypst *_Nonnull plinth_typst_open(PlinthBytes root, PlinthBytes file, PlinthBytes fonts);
void plinth_typst_close(PlinthTypst *_Nonnull document);
/** JSON: typeset, files, pages, messages; see src/typst.rs. */
PlinthBuffer plinth_typst_typeset(PlinthTypst *_Nonnull document, PlinthBytes text, int32_t utc_offset);
/** Opaque RGBA pixels of a part of a page, `scale` for each point. */
PlinthBuffer plinth_typst_picture(const PlinthTypst *_Nonnull document, size_t page, double x, double y,
                                  double scale, uint32_t width, uint32_t height);
/** JSON: kind (text, file, page, url) and where a tap leads, or no result. */
PlinthBuffer plinth_typst_click(const PlinthTypst *_Nonnull document, size_t page, double x, double y);
/** JSON: page, x, y of the text at `at`, or no result. */
PlinthBuffer plinth_typst_find(const PlinthTypst *_Nonnull document, size_t at);
PlinthBuffer plinth_typst_pdf(const PlinthTypst *_Nonnull document);
PlinthBuffer plinth_typst_png(const PlinthTypst *_Nonnull document, size_t page, double scale);

#endif
