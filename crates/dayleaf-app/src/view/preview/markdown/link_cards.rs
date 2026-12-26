//! Standalone `[[Note]]`, `![[Note]]` and web link cards inside the Markdown preview.
//!
//! The layout (`dayleaf_typeset`, `link_cards` option) already gives such a paragraph the height of
//! a card; this pass paints the card over it. A paragraph that holds the caret is left alone, so
//! its Markdown shows and can be edited.

use dayleaf_i18n::t;
use dayleaf_markdown::web_link::{LinkCard, display_host};
use dayleaf_preview::markdown::Block;
use dayleaf_render::{Faux, FontKind, Frame, Rect};
use dayleaf_typeset::{LINK_CARD_GAP, NoteEmbed, link_card_height};

use crate::app::App;
use crate::icons::{self, UiIcon};
use crate::theme::R_CARD;
use crate::view::writing::stroke_hairline_outside;
use crate::view::writing::tiles::truncate_to_width;

/// Click target recorded when a standalone note or web link card is painted.
#[derive(Debug, Clone)]
pub(crate) enum LinkCardKind {
    Note(String),
    Embed(String),
    Web(String),
}

/// Interactive hit record for a painted standalone link card.
#[derive(Debug, Clone)]
pub(crate) struct LinkCardHit {
    pub rect: Rect,
    pub kind: LinkCardKind,
}

const BOLD: Faux = Faux {
    bold: false,
    italic: false,
    weight: Some(600),
};

/// What one card shows, whatever it links to.
struct Face {
    symbol: UiIcon,
    title: String,
    /// Second line: the folder of a note, the host of a page, or why the note does not open.
    detail: Option<String>,
    /// The note does not exist: the title is as quiet as the second line.
    faint: bool,
    /// Where a click leads; a card without it is not clickable and has no arrow.
    kind: Option<LinkCardKind>,
}

/// The face of a link to a note, or of a note that is written into this one with `embed`.
fn note_face(app: &App, target: String, title: Option<String>, embed: bool) -> Face {
    let state = app.card_note(&target, embed);
    let missing = matches!(state, NoteEmbed::Missing);
    let written = dayleaf_markdown::note_links::embed_label(&target).to_owned();
    let (name, detail) = match state {
        NoteEmbed::Pending => (written, t!("preview-markdown-embed-loading").to_owned()),
        NoteEmbed::Missing => (written, t!("preview-markdown-embed-missing").to_owned()),
        NoteEmbed::Ambiguous => (written, t!("preview-markdown-embed-choose").to_owned()),
        NoteEmbed::Found(path) => {
            let folder = path
                .parent()
                .filter(|folder| !folder.as_os_str().is_empty())
                .map_or_else(
                    || t!("workspace-library-home").to_owned(),
                    |folder| folder.to_string_lossy().into_owned(),
                );
            let stem = path.file_stem().map(|stem| stem.to_string_lossy());
            (stem.map_or(written, |stem| stem.into_owned()), folder)
        }
    };
    let kind = if embed {
        // Only a plain link creates the note it names.
        (!missing).then_some(LinkCardKind::Embed(target))
    } else {
        Some(LinkCardKind::Note(target))
    };
    Face {
        symbol: UiIcon::FileText,
        title: title.unwrap_or(name),
        detail: Some(detail),
        faint: missing,
        kind,
    }
}

/// The face of a link to a web page.
fn web_face(app: &mut App, url: String, title: Option<String>) -> Face {
    let host = display_host(&url).unwrap_or_else(|| url.clone());
    let fetch = app.config.markdown_fetch_link_titles != Some(false);
    let title = title.or_else(|| {
        let previews = &mut app.writing.link_previews;
        previews.title_or_fetch(&url, fetch).map(str::to_owned)
    });
    let (title, detail) = match title {
        Some(title) => (title, Some(host)),
        None => (host, None),
    };
    Face {
        symbol: UiIcon::Globe,
        title,
        detail,
        faint: false,
        kind: Some(LinkCardKind::Web(url)),
    }
}

/// Draw standalone note-link cards and web-link cards over their paragraph bounds.
pub(super) fn draw_link_cards(
    app: &mut App,
    frame: &mut Frame<'_>,
    area: Rect,
    left: f32,
    origin_y: f32,
    live_caret: Option<usize>,
) {
    app.writing.link_card_hits.clear();
    if !app.writing_workspace() {
        return;
    }
    let Some(parsed) = app.preview.markdown.session.parsed.as_ref() else {
        return;
    };
    let Some(laid) = app.preview.markdown.session.layout.as_ref() else {
        return;
    };

    let base = laid.key.base;
    let card_h = link_card_height(base);
    let content_w = laid.key.width;
    let skip_first = parsed.properties.is_some();
    let mut cards = Vec::new();
    for (i, block_top, laid_block) in laid.iter_blocks() {
        if skip_first && i == 0 {
            continue;
        }
        let Some(Block::Paragraph(inline)) = parsed.blocks.get(i) else {
            continue;
        };
        let Some(range) = parsed.ranges.get(i) else {
            continue;
        };
        if live_caret.is_some_and(|c| c >= range.start && c <= range.end) {
            continue;
        }
        let top = origin_y + block_top;
        if laid_block.height < card_h || top > area.bottom() || top + laid_block.height < area.y {
            continue;
        }
        if let Some(card) = LinkCard::of(inline) {
            let block = Rect::new(left, top, content_w, laid_block.height);
            cards.push((block, card));
        }
    }

    let p = app.palette;
    let accent = app.active_accent();
    let mouse = app.mouse();
    if (cards.iter()).any(|(_, card)| !matches!(card, LinkCard::Web { .. })) {
        app.ensure_note_links();
    }
    let mut hits = Vec::with_capacity(cards.len());
    for (block, card) in cards {
        let rect = Rect::new(block.x, block.y + LINK_CARD_GAP, block.w, card_h);
        let clip = block.intersect(area);
        if clip.w <= 0.0 || clip.h <= 0.0 {
            continue;
        }
        let face = match card {
            LinkCard::Note { target, title } => note_face(app, target, Some(title), false),
            LinkCard::Embed { target, title } => note_face(app, target, title, true),
            LinkCard::Web { url, title } => web_face(app, url, title),
        };
        // The paragraph's own text is laid out underneath; the card replaces it.
        frame.rect_clipped(block, p.editor_bg, 0.0, clip);
        let hovered = face.kind.is_some() && rect.contains(mouse.0, mouse.1);
        let cy = rect.y + rect.h * 0.5;
        let edge = if hovered {
            accent.text.alpha(0.45)
        } else {
            p.text.alpha(if p.dark { 0.19 } else { 0.13 })
        };
        frame.within(clip, |frame| {
            let fill = if hovered {
                p.ink_wash()
            } else {
                p.text.alpha(0.018)
            };
            frame.rect_clipped(rect, fill, R_CARD, clip);
            stroke_hairline_outside(frame, rect.inset(1.0, 1.0), R_CARD - 1.0, edge);
        });
        let d = (card_h - 16.0).clamp(24.0, 40.0);
        let tile = Rect::new(rect.x + 10.0, cy - d * 0.5, d, d);
        let quiet = if face.faint { p.text_dim } else { p.text_muted };
        frame.rect_clipped(tile, p.ink_tile(), crate::theme::RADIUS_SMALL, clip);
        let middle = (tile.x + d * 0.5, cy);
        icons::ui(frame, face.symbol, middle, d * 0.5, quiet, clip);

        let x = tile.right() + 12.0;
        let room = rect.right() - 40.0 - x;
        let size = (base * 0.94).round();
        let title = truncate_to_width(frame, FontKind::Heading, size, &face.title, room);
        // Baselines: a title alone sits in the middle, otherwise a little above it.
        let title_y = match face.detail {
            Some(_) => cy - 2.0,
            None => cy + size * 0.36,
        };
        let ink = if face.faint { p.text_muted } else { p.text };
        let heading = FontKind::Heading;
        frame.text_faux(heading, BOLD, size, x, title_y, &title, ink, clip);
        if let Some(detail) = &face.detail {
            let size = (base * 0.78).round();
            let detail = truncate_to_width(frame, FontKind::Body, size, detail, room);
            let y = cy + size + 4.0;
            frame.text(FontKind::Body, size, x, y, &detail, p.text_muted, clip);
        }
        let Some(kind) = face.kind else {
            continue;
        };
        let arrow = if hovered { accent.text } else { quiet };
        let at = (rect.right() - 21.0, cy);
        if matches!(kind, LinkCardKind::Web(_)) {
            icons::ui(frame, UiIcon::ExternalLink, at, 13.0, arrow, clip);
        } else {
            icons::chevron(frame, at, 6.0, icons::Direction::Right, arrow, clip);
        }
        hits.push(LinkCardHit {
            rect: rect.intersect(area),
            kind,
        });
    }
    app.writing.link_card_hits = hits;
}
