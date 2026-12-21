//! Standalone `[[Note]]` link cards and web link cards inside the Markdown preview
//! (`docs/windows-redesign-plan.md` §4.2 & §4.4.4).
//!
//! The layout (`plinth_typeset`, `link_cards` option) already gives such a paragraph the height of
//! a card; this pass paints the card over it. A paragraph that holds the caret is left alone, so
//! its Markdown shows and can be edited.

use plinth_markdown::web_link::{LinkCard, display_host};
use plinth_preview::markdown::Block;
use plinth_render::{Faux, FontKind, Frame, Rect};
use plinth_typeset::{LINK_CARD_GAP, link_card_height};

use crate::app::App;
use crate::icons::{self, UiIcon};
use crate::theme::R_CARD;
use crate::view::writing::stroke_hairline_outside;
use crate::view::writing::tiles::truncate_to_width;

/// Click target recorded when a standalone note or web link card is painted.
#[derive(Debug, Clone)]
pub(crate) enum LinkCardKind {
    Note(String),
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
    let fetch_enabled = app.config.markdown_fetch_link_titles != Some(false);
    let mut hits = Vec::with_capacity(cards.len());
    for (block, card) in cards {
        let rect = Rect::new(block.x, block.y + LINK_CARD_GAP, block.w, card_h);
        let clip = block.intersect(area);
        if clip.w <= 0.0 || clip.h <= 0.0 {
            continue;
        }
        // The paragraph's own text is laid out underneath; the card replaces it.
        frame.rect_clipped(block, p.editor_bg, 0.0, clip);
        let hovered = rect.contains(mouse.0, mouse.1);
        let cy = rect.y + rect.h * 0.5;
        let note = matches!(card, LinkCard::Note { .. });
        let edge = if hovered {
            accent.text.alpha(0.45)
        } else {
            p.text.alpha(if p.dark { 0.19 } else { 0.13 })
        };
        frame.within(clip, |frame| {
            frame.rect_clipped(
                rect,
                if hovered {
                    p.ink_wash()
                } else {
                    p.text.alpha(0.018)
                },
                R_CARD,
                clip,
            );
            stroke_hairline_outside(frame, rect.inset(1.0, 1.0), R_CARD - 1.0, edge);
        });
        let d = (card_h - 16.0).clamp(24.0, 40.0);
        let tile = Rect::new(rect.x + 10.0, cy - d * 0.5, d, d);
        let (symbol, tint, ink) = if note {
            (UiIcon::FileText, accent.soft, accent.text)
        } else {
            (UiIcon::Globe, p.ink_tile(), p.text_muted)
        };
        frame.rect_clipped(tile, tint, 10.0, clip);
        icons::ui(frame, symbol, (tile.x + d * 0.5, cy), d * 0.5, ink, clip);
        let x = tile.right() + 12.0;
        let text_right = rect.right() - 40.0;
        let arrow = if hovered { accent.text } else { p.text_muted };

        match card {
            LinkCard::Note { target, title } => {
                let size = (base * 0.94).round();
                let shown =
                    truncate_to_width(frame, FontKind::Heading, size, &title, text_right - x);
                frame.text_faux(
                    FontKind::Heading,
                    BOLD,
                    size,
                    x,
                    cy + size * 0.36,
                    &shown,
                    p.text,
                    clip,
                );
                icons::chevron(
                    frame,
                    (rect.right() - 21.0, cy),
                    6.0,
                    icons::Direction::Right,
                    arrow,
                    clip,
                );
                hits.push(LinkCardHit {
                    rect: rect.intersect(area),
                    kind: LinkCardKind::Note(target),
                });
            }
            LinkCard::Web { url, title } => {
                let host = display_host(&url).unwrap_or_else(|| url.clone());
                let fetched = if title.is_none() {
                    app.writing
                        .link_previews
                        .title_or_fetch(&url, fetch_enabled)
                        .map(str::to_owned)
                } else {
                    None
                };
                let title = title.or(fetched);

                let host_size = (base * 0.78).round();
                if let Some(title) = title {
                    let size = (base * 0.94).round();
                    let shown =
                        truncate_to_width(frame, FontKind::Heading, size, &title, text_right - x);
                    // Baselines: the title a little above the middle, the host below it.
                    let title_y = cy - 2.0;
                    frame.text_faux(
                        FontKind::Heading,
                        BOLD,
                        size,
                        x,
                        title_y,
                        &shown,
                        p.text,
                        clip,
                    );
                    let host =
                        truncate_to_width(frame, FontKind::Body, host_size, &host, text_right - x);
                    frame.text(
                        FontKind::Body,
                        host_size,
                        x,
                        cy + host_size + 4.0,
                        &host,
                        p.text_muted,
                        clip,
                    );
                } else {
                    let size = (base * 0.94).round();
                    let host =
                        truncate_to_width(frame, FontKind::Heading, size, &host, text_right - x);
                    frame.text_faux(
                        FontKind::Heading,
                        BOLD,
                        size,
                        x,
                        cy + size * 0.36,
                        &host,
                        p.text,
                        clip,
                    );
                }
                icons::ui(
                    frame,
                    UiIcon::ExternalLink,
                    (rect.right() - 21.0, cy),
                    13.0,
                    arrow,
                    clip,
                );
                hits.push(LinkCardHit {
                    rect: rect.intersect(area),
                    kind: LinkCardKind::Web(url),
                });
            }
        }
    }
    app.writing.link_card_hits = hits;
}
