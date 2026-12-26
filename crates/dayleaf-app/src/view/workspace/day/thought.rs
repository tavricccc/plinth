//! Keep link hit areas aligned with the same wrapped text that is painted.
use dayleaf_markdown::{Block, Style, web_link::display_host};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Line {
    text: String,
    links: Vec<(Range<usize>, String)>,
}

type Row<'a> = Vec<(&'a str, Option<&'a str>)>;

impl Line {
    pub(super) fn new(source: &str) -> Self {
        let plain = || Self {
            text: source.to_owned(),
            links: Vec::new(),
        };
        if !source.contains("http") && !source.contains("www.") {
            return plain();
        }
        let parsed = dayleaf_markdown::parse(source);
        let [Block::Paragraph(inline)] = parsed.blocks.as_slice() else {
            return plain();
        };
        if inline.links.is_empty() || !inline.images.is_empty() {
            return plain();
        }
        let mut line = Self::default();
        let mut start = 0;
        for run in &inline.runs {
            let part = &inline.text[start..run.end];
            start = run.end;
            if run.style.has(Style::SYNTAX) {
                continue;
            }
            let from = line.text.len();
            line.text.push_str(part);
            if let Some(link) = run.style.link.checked_sub(1)
                && let Some(url) = inline.links.get(usize::from(link))
                && display_host(url).is_some()
            {
                line.links.push((from..line.text.len(), url.clone()));
            }
        }
        if line.links.is_empty() { plain() } else { line }
    }

    pub(super) fn wrap(&self, width: f32, measure: impl FnMut(&str) -> f32) -> Vec<Row<'_>> {
        let mut rows = Vec::new();
        for part in crate::layout::wrap_text(&self.text, width, measure) {
            // Wrapping trims spaces at soft breaks. Recover the actual slice offset.
            let start = part.as_ptr() as usize - self.text.as_ptr() as usize;
            let end = start + part.len();
            let mut row = Vec::new();
            let mut pos = start;
            for (range, url) in &self.links {
                if range.start >= end {
                    break;
                }
                if range.end <= start {
                    continue;
                }
                let left = range.start.max(start);
                if left > pos {
                    row.push((&self.text[pos..left], None));
                }
                pos = range.end.min(end);
                row.push((&self.text[left..pos], Some(url.as_str())));
            }
            if pos < end {
                row.push((&self.text[pos..end], None));
            }
            rows.push(row);
        }
        rows
    }
}

#[test]
fn mixed_text_wraps_only_the_visible_label_and_keeps_each_destination() {
    let line = Line::new("看 [長連結標題](https://a.dev) 和 https://b.dev。");
    assert_eq!(line.text, "看 長連結標題 和 https://b.dev。");
    let rows = line.wrap(4.0, |s| s.chars().count() as f32);
    let linked = |url: &str| {
        rows.iter()
            .flatten()
            .filter_map(|(text, link)| (*link == Some(url)).then_some(*text))
            .collect::<String>()
    };
    assert_eq!(linked("https://a.dev"), "長連結標題");
    assert_eq!(linked("https://b.dev"), "https://b.dev");
}
