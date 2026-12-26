//! Tells static HTML files by their name; their preview is `dayleaf_markdown::from_html::parse_page`.

use std::path::Path;

/// Whether `path` is a static HTML file (`.html` or `.htm`, whatever the case).
pub fn is_html(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_html_and_htm_extensions_case_insensitively() {
        assert!(is_html(Path::new("index.html")));
        assert!(is_html(Path::new("page.HTM")));
        assert!(is_html(Path::new("docs/guide.Html")));
        assert!(!is_html(Path::new("notes.md")));
        assert!(!is_html(Path::new("data.xml")));
    }
}
