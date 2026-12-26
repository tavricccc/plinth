//! The writing keys in the text of a Typst document. What they write is decided by `dayleaf_typst`.

use dayleaf_core::Selection;
use dayleaf_editor::{Command, PreviewMode};
use dayleaf_typst::Format;

use crate::app::App;
use crate::keymap::Action;

/// The markup that `action` writes in Typst; `None` for commands that only Markdown has.
pub(in crate::app) fn typst_format(action: Action) -> Option<Format> {
    use Action::*;
    Some(match action {
        MarkdownBold => Format::Bold,
        MarkdownItalic => Format::Italic,
        MarkdownUnderline => Format::Underline,
        MarkdownStrikethrough => Format::Strike,
        MarkdownHighlight => Format::Highlight,
        MarkdownCode => Format::Code,
        MarkdownInlineMath => Format::Math,
        MarkdownCodeBlock => Format::CodeBlock,
        MarkdownMathBlock => Format::MathBlock,
        MarkdownParagraph => Format::Heading(0),
        MarkdownHeading1 => Format::Heading(1),
        MarkdownHeading2 => Format::Heading(2),
        MarkdownHeading3 => Format::Heading(3),
        MarkdownHeading4 => Format::Heading(4),
        MarkdownHeading5 => Format::Heading(5),
        MarkdownHeading6 => Format::Heading(6),
        MarkdownBulletList => Format::Bullets,
        MarkdownOrderedList => Format::Numbers,
        _ => return None,
    })
}

impl App {
    /// Whether the writing keys work on the text of a Typst document.
    pub(in crate::app) fn typst_keys(&self) -> bool {
        self.config.markdown_shortcuts != Some(false)
            && self.active_is_typst()
            && self.editor.active().is_some_and(|doc| {
                doc.edits_text()
                    && doc.readonly_reason().is_none()
                    && !doc.has_cursors()
                    && doc.preview_mode() != PreviewMode::Preview
            })
    }

    /// Gives the selected text the markup `format`, or takes it away.
    pub(in crate::app) fn format_typst(&mut self, format: Format) {
        let Some(doc) = self.editor.active_mut() else {
            return;
        };
        let Some(rope) = doc.text().rope().cloned() else {
            return;
        };
        let bytes = |at: usize| rope.char_to_byte(at.min(rope.len_chars()));
        let selected = doc.selection.range();
        let selected = bytes(selected.start)..bytes(selected.end);
        let edit = dayleaf_typst::format(&rope.to_string(), selected, format);

        let start = rope.byte_to_char(edit.range.start);
        // The new selection lies in the text that is written, or right at its edges.
        let place = |at: usize| {
            let within = at.saturating_sub(edit.range.start).min(edit.text.len());
            start + edit.text[..within].chars().count()
        };
        let after = Selection::new(place(edit.selection.start), place(edit.selection.end));
        doc.selection = Selection::new(start, rope.byte_to_char(edit.range.end));
        if edit.text.is_empty() {
            self.run_source_edit(Command::Backspace { word: false });
        } else {
            self.run_source_edit(Command::Insert(edit.text));
        }
        self.select(after.anchor, after.head);
    }
}
