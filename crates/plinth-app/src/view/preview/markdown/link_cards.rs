//! Standalone `[[Note]]` link cards and `WebLink` cards inside Markdown preview
//! (`docs/windows-redesign-plan.md` §4.4.4 & §5.3).
//!
//! Only standalone link paragraphs whose source range does NOT contain the active editing caret
//! are painted as cards; moving the caret into the paragraph immediately exposes raw Markdown.

use plinth_markdown::web_link::WebLink;
use plinth_preview::markdown::Block;
use plinth_render::{FontKind, Frame, Rect};

use crate::app::App;
use crate::icons::{self, UiIcon};
use crate::theme::{R_CHIP, R_TILE};
use crate::view::writing::stroke_hairline_inside;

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

/// Parse a standalone wiki link paragraph (`[[Note]]` or `[[Note|Display]]`).
fn parse_standalone_wiki(trimmed: &str) -> Option<(String, String)> {
    let inner = trimmed.strip_prefix("[[")?.strip_suffix("]]")?;
    if inner.is_empty() || inner.contains("]]") || inner.contains("[[") || inner.contains('\n') {
        return None;
    }
    let (target, display) = match inner.split_once('|') {
        Some((t, d)) if !d.trim().is_empty() => (t.trim(), d.trim()),
        _ => (inner.trim(), inner.trim()),
    };
    if target.is_empty() {
        return None;
    }
    Some((target.to_owned(), display.to_owned()))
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
    let Some(doc) = app.editor.active() else {
        return;
    };
    let Some(rope) = doc.text().rope() else {
        return;
    };
    let Some(parsed) = app.preview.markdown.session.parsed.as_ref() else {
        return;
    };
    let Some(laid) = app.preview.markdown.session.layout.as_ref() else {
        return;
    };
    if parsed.len != rope.len_bytes() {
        return;
    }

    let p = app.palette;
    let tokens = p.paper_tokens();
    let card_bg = if app.is_sheet_theme() {
        tokens.code_block
    } else {
        p.group_bg
    };
    let mouse = app.mouse();
    let fetch_enabled = app.config.markdown_fetch_link_titles != Some(false);
    let content_w = laid.key.width;

    // Collect candidates first so we don't borrow `app` while querying `link_previews`.
    enum CardSpec {
        Note {
            rect: Rect,
            target: String,
            display: String,
        },
        Web {
            rect: Rect,
            link: WebLink,
            explicit_title: Option<String>,
        },
    }

    let mut cards = Vec::new();
    let skip_first = parsed.properties.is_some();
    for (i, block_top, laid_block) in laid.iter_blocks() {
        if skip_first && i == 0 {
            continue;
        }
        let Some(Block::Paragraph(_)) = parsed.blocks.get(i) else {
            continue;
        };
        let Some(range) = parsed.ranges.get(i) else {
            continue;
        };
        if range.is_empty() || range.end > rope.len_bytes() {
            continue;
        }
        // Keep raw Markdown visible while editing this paragraph!
        if live_caret.is_some_and(|c| c >= range.start && c <= range.end) {
            continue;
        }
        let top = origin_y + block_top;
        let h = laid_block.height.max(44.0);
        if top > area.bottom() || top + h < area.y {
            continue;
        }
        let raw = rope.byte_slice(range.start..range.end).to_string();
        let trimmed = raw.trim();
        let rect = Rect::new(left, top, content_w, h.max(46.0));
        if let Some((target, display)) = parse_standalone_wiki(trimmed) {
            cards.push(CardSpec::Note {
                rect,
                target,
                display,
            });
        } else if let Some(link) = WebLink::parse(trimmed) {
            let explicit_title = link
                .titled
                .then(|| trimmed.get(link.title_range.clone()).map(str::to_owned))
                .flatten()
                .filter(|s| !s.is_empty());
            cards.push(CardSpec::Web {
                rect,
                link,
                explicit_title,
            });
        }
    }

    let mut hits = Vec::with_capacity(cards.len());
    for card in cards {
        match card {
            CardSpec::Note {
                rect,
                target,
                display,
            } => {
                let clip = rect.intersect(area);
                if clip.w <= 0.0 || clip.h <= 0.0 {
                    continue;
                }
                // Clear underlying plain link text before painting the card.
                frame.rect_clipped(rect.inset(-2.0, -2.0), p.editor_bg, 0.0, area);
                frame.rect_clipped(rect, card_bg, R_CHIP, clip);
                if rect.contains(mouse.0, mouse.1) {
                    frame.rect_clipped(rect, p.ink_wash(), R_CHIP, clip);
                }
                stroke_hairline_inside(frame, rect, R_CHIP, card_bg, tokens.border);

                let cy = rect.y + rect.h * 0.5;
                icons::ui(
                    frame,
                    UiIcon::FileText,
                    (rect.x + 22.0, cy),
                    16.0,
                    p.text_muted,
                    clip,
                );
                let title_clip = Rect::new(rect.x + 40.0, rect.y, (rect.w - 72.0).max(0.0), rect.h)
                    .intersect(clip);
                frame.text_faux(
                    FontKind::Ui,
                    plinth_render::Faux {
                        bold: true,
                        italic: false,
                        weight: Some(600),
                    },
                    14.0,
                    rect.x + 40.0,
                    cy + 5.0,
                    &display,
                    p.text,
                    title_clip,
                );
                icons::chevron(
                    frame,
                    (rect.right() - 18.0, cy),
                    7.0,
                    icons::Direction::Right,
                    p.text_dim,
                    clip,
                );
                hits.push(LinkCardHit {
                    rect: clip,
                    kind: LinkCardKind::Note(target),
                });
            }
            CardSpec::Web {
                rect,
                link,
                explicit_title,
            } => {
                let clip = rect.intersect(area);
                if clip.w <= 0.0 || clip.h <= 0.0 {
                    continue;
                }
                let fetched = if explicit_title.is_none() {
                    app.writing
                        .link_previews
                        .title_or_fetch(&link.url, fetch_enabled)
                        .map(str::to_owned)
                } else {
                    None
                };
                let title = explicit_title
                    .as_deref()
                    .or(fetched.as_deref())
                    .unwrap_or(&link.host);

                frame.rect_clipped(rect.inset(-2.0, -2.0), p.editor_bg, 0.0, area);
                frame.rect_clipped(rect, card_bg, R_CHIP, clip);
                if rect.contains(mouse.0, mouse.1) {
                    frame.rect_clipped(rect, p.ink_wash(), R_CHIP, clip);
                }
                stroke_hairline_inside(frame, rect, R_CHIP, card_bg, tokens.border);

                let cy = rect.y + rect.h * 0.5;
                let icon_box = Rect::new(rect.x + 10.0, cy - 17.0, 34.0, 34.0);
                frame.rect_clipped(icon_box, p.editor_bg, R_TILE, clip);
                icons::ui(
                    frame,
                    UiIcon::Globe,
                    (icon_box.x + 17.0, icon_box.y + 17.0),
                    16.0,
                    p.text_muted,
                    clip,
                );

                let tx = icon_box.right() + 12.0;
                let text_clip = Rect::new(tx, rect.y, (rect.right() - tx - 34.0).max(0.0), rect.h)
                    .intersect(clip);
                frame.text_faux(
                    FontKind::Ui,
                    plinth_render::Faux {
                        bold: true,
                        italic: false,
                        weight: Some(600),
                    },
                    13.5,
                    tx,
                    cy - 2.0,
                    title,
                    p.text,
                    text_clip,
                );
                frame.text(
                    FontKind::Ui,
                    11.5,
                    tx,
                    cy + 14.0,
                    &link.host,
                    p.text_muted,
                    text_clip,
                );
                icons::ui(
                    frame,
                    UiIcon::ExternalLink,
                    (rect.right() - 18.0, cy),
                    14.0,
                    p.text_dim,
                    clip,
                );
                hits.push(LinkCardHit {
                    rect: clip,
                    kind: LinkCardKind::Web(link.url),
                });
            }
        }
    }
    app.writing.link_card_hits = hits;
}
