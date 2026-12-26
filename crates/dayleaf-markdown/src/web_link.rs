//! Standalone web link parsing and formatting matching `ios/Dayleaf/Core/WebLink.swift`.

use std::ops::Range;

/// A line that consists solely of a web link: `[Title](https://...)` or a bare `https://...`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebLink {
    /// Target `http://` or `https://` URL.
    pub url: String,
    /// Byte range within the input line for the displayed title (or host for untitled links).
    pub title_range: Range<usize>,
    /// Whether the link was written with an explicit Markdown `[title](url)` label.
    pub titled: bool,
    /// Normalized host name without a leading `www.`.
    pub host: String,
}

impl WebLink {
    /// Parse a single line (without trailing newline) as a standalone web link.
    pub fn parse(line: &str) -> Option<Self> {
        if line.starts_with("http") {
            let host = parse_url_host(line)?;
            let display_host = strip_www(&host);
            let pos = line.find(display_host)?;
            return Some(Self {
                url: line.to_owned(),
                title_range: pos..pos + display_host.len(),
                titled: false,
                host: display_host.to_owned(),
            });
        }
        if line.starts_with('[') && line.ends_with(')') {
            let close_bracket = line.find("](")?;
            let label = &line[1..close_bracket];
            if label.is_empty() || label.contains(['[', ']']) {
                return None;
            }
            let url = &line[close_bracket + 2..line.len() - 1];
            let host = parse_url_host(url)?;
            return Some(Self {
                url: url.to_owned(),
                title_range: 1..close_bracket,
                titled: true,
                host: strip_www(&host).to_owned(),
            });
        }
        None
    }

    /// Format a Markdown link line `[Title](address)`, matching iOS `WebLink.markdown`.
    pub fn markdown(title: &str, address: &str) -> String {
        let collapsed: String = title
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace('[', "(")
            .replace(']', ")");
        let truncated: String = collapsed.trim().chars().take(120).collect();
        format!("[{truncated}]({address})")
    }
}

/// What a paragraph that holds nothing but one link is drawn as in the writing view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkCard {
    /// `[[Note]]` or `[[Note|Title]]`.
    Note {
        /// Note the link points to, as written.
        target: String,
        /// Text shown on the card.
        title: String,
    },
    /// `![[Note]]` or `![[Note|Title]]`.
    Embed {
        /// Note that is written into this one, as written.
        target: String,
        /// Title written after the `|`; `None` without one.
        title: Option<String>,
    },
    /// `https://…` or `[Title](https://…)`.
    Web {
        /// Address the link opens.
        url: String,
        /// Title written in the link; `None` for a bare address.
        title: Option<String>,
    },
}

impl LinkCard {
    /// Recognize a parsed paragraph whose visible text is one single link or embedded note.
    ///
    /// Layout and drawing both call this, so the space a card takes and the card drawn in it
    /// always agree.
    pub fn of(inline: &crate::Inline) -> Option<Self> {
        if let [image] = inline.images.as_slice()
            && image.wiki
            && inline.text.trim().chars().eq([crate::IMAGE_MARK])
        {
            crate::note_links::embedded_note(&image.url)?;
            let label = image.alt.trim();
            return Some(Self::Embed {
                target: image.url.clone(),
                title: (!label.is_empty() && label != image.url).then(|| label.to_owned()),
            });
        }
        if !inline.images.is_empty() || inline.links.len() != 1 {
            return None;
        }
        let mut start = 0;
        let mut visible = String::new();
        for run in &inline.runs {
            let piece = inline.text.get(start..run.end)?;
            start = run.end;
            if run.style.has(crate::Style::SYNTAX) {
                continue;
            }
            if run.style.link != 1 && !piece.trim().is_empty() {
                return None;
            }
            visible.push_str(piece);
        }
        let visible = visible.trim();
        if visible.is_empty() || visible.contains('\n') {
            return None;
        }
        let link = &inline.links[0];
        if let Some(target) = link.strip_prefix(crate::note_links::WIKI_TARGET) {
            let target = target.trim();
            return (!target.is_empty()).then(|| Self::Note {
                target: target.to_owned(),
                title: visible.to_owned(),
            });
        }
        parse_url_host(link)?;
        Some(Self::Web {
            url: link.clone(),
            title: (visible != link).then(|| visible.to_owned()),
        })
    }
}

fn parse_url_host(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    if url.chars().any(char::is_whitespace) {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.split('@').next_back()?;
    let host = host.split(':').next()?;
    if host.is_empty() || !host.contains('.') || host.starts_with('.') || host.ends_with('.') {
        return None;
    }
    Some(host.to_owned())
}

/// Host of an `http(s)://` address without a leading `www.`, as shown under a web link card.
pub fn display_host(url: &str) -> Option<String> {
    parse_url_host(url).map(|host| strip_www(&host).to_owned())
}

fn strip_www(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

/// Return all untitled standalone URL lines in `text` (candidates for background title fetching).
pub fn lone_addresses(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim_end_matches('\r');
            let link = WebLink::parse(trimmed)?;
            (!link.titled).then_some(link.url)
        })
        .collect()
}

/// Ensure every standalone web-link line sits in its own paragraph separated by blank lines.
pub fn with_links_apart(text: &str) -> String {
    let joined = text
        .split('\n')
        .map(|line| {
            if WebLink::parse(line.trim_end_matches('\r')).is_some() {
                format!("\n{line}\n")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut collapsed = String::with_capacity(joined.len());
    let mut run = 0usize;
    for ch in joined.chars() {
        if ch == '\n' {
            run += 1;
            if run <= 2 {
                collapsed.push('\n');
            }
        } else {
            run = 0;
            collapsed.push(ch);
        }
    }
    collapsed.trim_matches('\n').to_owned()
}

/// Replace any standalone untitled line matching `address` with `[title](address)`.
pub fn replace_lone_url(text: &str, address: &str, title: &str) -> String {
    let replacement = WebLink::markdown(title, address);
    text.split('\n')
        .map(|line| {
            if line.trim_end_matches('\r') == address {
                replacement.as_str()
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bare_and_titled_web_links() {
        let bare = WebLink::parse("https://www.example.com/post").unwrap();
        assert!(!bare.titled);
        assert_eq!(bare.host, "example.com");
        assert_eq!(
            &"https://www.example.com/post"[bare.title_range],
            "example.com"
        );

        let titled = WebLink::parse("[Dayleaf Docs](https://example.com/docs)").unwrap();
        assert!(titled.titled);
        assert_eq!(titled.host, "example.com");
        assert_eq!(
            &"[Dayleaf Docs](https://example.com/docs)"[titled.title_range],
            "Dayleaf Docs"
        );

        assert!(WebLink::parse("not a url").is_none());
        assert!(WebLink::parse("https://localhost/foo").is_none());
        assert!(WebLink::parse("see https://example.com").is_none());
    }

    fn card(text: &str) -> Option<LinkCard> {
        match crate::parse(text).blocks.first()? {
            crate::Block::Paragraph(inline) => LinkCard::of(inline),
            _ => None,
        }
    }

    #[test]
    fn recognizes_paragraphs_that_are_one_link() {
        assert_eq!(
            card("[[週末行程]]"),
            Some(LinkCard::Note {
                target: "週末行程".to_owned(),
                title: "週末行程".to_owned()
            })
        );
        assert_eq!(
            card("[Dayleaf](https://github.com/x/y)"),
            Some(LinkCard::Web {
                url: "https://github.com/x/y".to_owned(),
                title: Some("Dayleaf".to_owned())
            })
        );
        assert!(matches!(
            card("https://example.com/a"),
            Some(LinkCard::Web { title: None, .. })
        ));
        assert_eq!(card("see [[週末行程]]"), None);
        assert_eq!(card("[a](https://a.com) [b](https://b.com)"), None);
        assert_eq!(card("[local](notes/a.md)"), None);
        assert_eq!(
            display_host("https://www.rust-lang.org/x").as_deref(),
            Some("rust-lang.org")
        );
    }

    #[test]
    fn separates_standalone_links_and_formats_titles() {
        let input = "想法\nhttps://example.com/a\n後續";
        assert_eq!(
            with_links_apart(input),
            "想法\n\nhttps://example.com/a\n\n後續"
        );
        assert_eq!(lone_addresses(input), ["https://example.com/a"]);
        assert_eq!(
            WebLink::markdown("Hello  [World]\n!", "https://example.com"),
            "[Hello (World) !](https://example.com)"
        );
        assert_eq!(
            replace_lone_url(
                "hi\nhttps://example.com/a\n",
                "https://example.com/a",
                "範例"
            ),
            "hi\n[範例](https://example.com/a)\n"
        );
    }
}
