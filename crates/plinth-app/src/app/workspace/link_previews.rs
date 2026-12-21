//! Non-blocking background page title fetcher for standalone web link cards
//! (`docs/windows-redesign-plan.md` §4.4.4 & §5.4).
//!
//! Uses Plinth's existing system `curl` helper (`crate::web::curl`) with a 12-second timeout and
//! 256 KiB cap so no extra TLS/HTTP dependencies are introduced and system proxies are respected.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc;

/// Maximum time in seconds to wait for a remote page title fetch.
#[cfg(all(not(target_arch = "wasm32"), not(test)))]
const FETCH_TIMEOUT_SECS: &str = "12";
/// Maximum HTML bytes to download when extracting `<title>` (256 KiB).
#[cfg(all(not(target_arch = "wasm32"), not(test)))]
const FETCH_MAX_BYTES: &str = "262144";

/// In-memory cache & background receiver for web link page titles.
pub(crate) struct LinkPreviewCache {
    titles: HashMap<String, Option<String>>,
    in_flight: HashSet<String>,
    tx: mpsc::Sender<(String, Option<String>)>,
    rx: mpsc::Receiver<(String, Option<String>)>,
}

impl Default for LinkPreviewCache {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            titles: HashMap::new(),
            in_flight: HashSet::new(),
            tx,
            rx,
        }
    }
}

impl LinkPreviewCache {
    /// Drain completed background fetches into the cache. Returns `true` if any title arrived.
    pub(crate) fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok((url, title)) = self.rx.try_recv() {
            self.in_flight.remove(&url);
            self.titles.insert(url, title);
            changed = true;
        }
        changed
    }

    /// Look up a cached title for `url`, scheduling a background fetch when `enabled` is true.
    pub(crate) fn title_or_fetch(&mut self, url: &str, enabled: bool) -> Option<&str> {
        self.poll();
        if let Some(entry) = self.titles.get(url) {
            return entry.as_deref();
        }
        if !enabled || self.in_flight.contains(url) {
            return None;
        }
        self.in_flight.insert(url.to_owned());

        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        {
            let target = url.to_owned();
            let tx = self.tx.clone();
            plinth_editor::background::spawn(move || {
                let title = fetch_page_title(&target);
                let _ = tx.send((target, title));
            });
        }
        #[cfg(any(target_arch = "wasm32", test))]
        {
            let _ = &self.tx;
        }
        None
    }
}

#[cfg(all(not(target_arch = "wasm32"), not(test)))]
fn fetch_page_title(url: &str) -> Option<String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return None;
    }
    let output = crate::web::curl()
        .args([
            "--fail",
            "--silent",
            "--location",
            "--max-redirs",
            "5",
            "--max-time",
            FETCH_TIMEOUT_SECS,
            "--max-filesize",
            FETCH_MAX_BYTES,
            "--proto",
            "=http,https",
            "--",
            url,
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let html = String::from_utf8_lossy(&output.stdout);
    extract_html_title(&html)
}

/// Extract a clean human-readable title from HTML (`og:title` preferred if `<title>` is absent).
pub(crate) fn extract_html_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    if let Some(open) = lower.find("<title")
        && let Some(gt_rel) = lower[open..].find('>')
    {
        let start = open + gt_rel + 1;
        if let Some(close_rel) = lower[start..].find("</title>") {
            let raw = &html[start..start + close_rel];
            let cleaned = normalize_html_text(raw);
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }
    // Fallback: `<meta property="og:title" content="...">`
    let mut scan = 0usize;
    while let Some(rel) = lower[scan..].find("<meta") {
        let pos = scan + rel;
        let Some(end_rel) = lower[pos..].find('>') else {
            break;
        };
        let tag_lower = &lower[pos..pos + end_rel + 1];
        let tag_orig = &html[pos..pos + end_rel + 1];
        if tag_lower.contains("og:title")
            && let Some(content) = extract_attr(tag_orig, tag_lower, "content")
        {
            let cleaned = normalize_html_text(&content);
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
        scan = pos + end_rel + 1;
    }
    None
}

fn extract_attr(orig: &str, lower: &str, attr: &str) -> Option<String> {
    let needle = format!("{attr}=");
    let pos = lower.find(&needle)?;
    let rest = orig[pos + needle.len()..].trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = &rest[1..];
        let end = inner.find(quote)?;
        Some(inner[..end].to_owned())
    } else {
        let end = rest
            .find(|c: char| c.is_ascii_whitespace() || c == '>')
            .unwrap_or(rest.len());
        Some(rest[..end].to_owned())
    }
}

fn normalize_html_text(raw: &str) -> String {
    let decoded = raw
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ");
    let collapsed = decoded
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    collapsed.chars().take(120).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_title_and_decodes_entities() {
        let html = "<html><head><title>\n  Rust &amp; Plinth &#39;Notes&#39; \n</title></head></html>";
        assert_eq!(
            extract_html_title(html).as_deref(),
            Some("Rust & Plinth 'Notes'")
        );
    }

    #[test]
    fn falls_back_to_og_title() {
        let html = r#"<html><head><meta property="og:title" content="Plinth &quot;Desktop&quot;"></head></html>"#;
        assert_eq!(
            extract_html_title(html).as_deref(),
            Some("Plinth \"Desktop\"")
        );
    }
}
