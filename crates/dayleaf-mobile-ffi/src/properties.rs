//! Note properties, the YAML front matter, for the panel of the app. The planning is the one of the
//! desktop: an edit patches a single field and leaves everything else as it was written.

use dayleaf_markdown::properties::path::{self, PathStep};
use dayleaf_markdown::properties::{self, Conversion, Header, Kind};
use serde::{Deserialize, Serialize};

use crate::edit::Edit;
use crate::utf16::Utf16Index;

/// The properties of a note.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    /// Whether the header is a mapping that can be shown field by field. Without a header it is.
    pub readable: bool,
    /// YAML between the delimiters; absent without a header.
    pub source: Option<String>,
    /// Fields in the order of the note.
    pub fields: Vec<Field>,
}

/// One property.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    /// Key.
    pub name: String,
    /// Identifier of the [`Kind`].
    pub kind: &'static str,
    /// Value as text; for a list see `items`.
    pub input: String,
    /// Entries of a list.
    pub items: Vec<String>,
    /// Whether the value can be edited on its own. Nested values are left to the source.
    pub editable: bool,
    /// Kinds that the value can become without losing anything.
    pub kinds: Vec<&'static str>,
}

/// A change to the properties.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    /// Gives `name` a value, or adds it.
    Set {
        /// Key.
        name: String,
        /// Identifier of the [`Kind`].
        kind: String,
        /// Value as text.
        input: String,
        /// Entries, for a list.
        items: Option<Vec<String>>,
        /// Whether the property is new.
        adding: bool,
    },
    /// Makes the value one of another kind.
    Convert {
        /// Key.
        name: String,
        /// Identifier of the new [`Kind`].
        kind: String,
    },
    /// Changes a key.
    Rename {
        /// Key.
        name: String,
        /// New key.
        to: String,
    },
    /// Takes a property away.
    Remove {
        /// Key.
        name: String,
    },
    /// Moves a property up (`-1`) or down (`1`).
    Move {
        /// Key.
        name: String,
        /// Distance.
        by: isize,
    },
    /// Puts `source` in the place of the whole YAML.
    Source {
        /// New YAML.
        source: String,
    },
}

/// The start of a note, up to where a header can end. Reading properties does not need the rest.
fn head(text: &str) -> &str {
    let mut end = text.len().min(properties::LIMIT + 1);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Reads the properties of `text`.
pub fn panel(text: &str) -> Panel {
    let text = head(text);
    let source = properties::source_range(text).map(|range| text[range].trim_end().to_owned());
    let (readable, fields) = match properties::header(text) {
        Header::Absent => (true, Vec::new()),
        Header::Unsupported => (false, Vec::new()),
        Header::Valid { fields, .. } => (true, fields.iter().map(field).collect()),
    };
    Panel {
        readable,
        source,
        fields,
    }
}

fn field(field: &properties::Field) -> Field {
    let is_list = field.kind == Kind::List;
    Field {
        name: field.name.clone(),
        kind: field.kind.id(),
        input: if is_list {
            String::new()
        } else {
            field.input.clone()
        },
        items: is_list
            .then(|| properties::list_items(&field.input))
            .flatten()
            .unwrap_or_default(),
        editable: field.editable,
        kinds: if field.editable {
            // The labels to choose from live in the settings of the desktop.
            properties::convertible_targets(&field.value, field.kind)
                .into_iter()
                .filter(|option| option.lossless && !option.kind.is_choice())
                .map(|option| option.kind.id())
                .collect()
        } else {
            Vec::new()
        },
    }
}

/// Plans `change`; `None` when it is not possible without touching anything else.
pub fn change(text: &str, change: &Change) -> Option<Edit> {
    let source = head(text);
    let (range, new) = match change {
        Change::Set {
            name,
            kind,
            input,
            items,
            adding,
        } => {
            let kind = Kind::from_id(kind)?;
            let input = items
                .as_ref()
                .map_or_else(|| input.clone(), |items| properties::list_input(items));
            set(source, name, kind, &input, *adding)?
        }
        Change::Convert { name, kind } => {
            let kind = Kind::from_id(kind)?;
            let node = path::node_at_path(source, &[PathStep::Key(name.clone())])?;
            let Conversion::Lossless(input) = properties::convert_node(&node, kind) else {
                return None;
            };
            properties::patch(source, name, kind, &input, false)?
        }
        Change::Rename { name, to } => properties::key_patch(source, name, Some(to))?,
        Change::Remove { name } => {
            let (range, new) = properties::key_patch(source, name, None)?;
            let mut rest = source.to_owned();
            rest.replace_range(range.clone(), &new);
            // Without its last property the header goes, too.
            match properties::header(&rest) {
                Header::Valid { end, fields }
                    if fields.is_empty()
                        && properties::source_range(&rest).is_some_and(|body| body.is_empty()) =>
                {
                    let start = source.len() - source.trim_start_matches('\u{feff}').len();
                    let end = end + (range.len() - new.len());
                    let gap =
                        text[end..].len() - text[end..].trim_start_matches(['\r', '\n']).len();
                    (start..end + gap, String::new())
                }
                _ => (range, new),
            }
        }
        Change::Move { name, by } => {
            path::move_path_patch(source, &[PathStep::Key(name.clone())], *by)?
        }
        Change::Source { source: raw } => {
            properties::source_patch(source, raw.trim_end_matches(['\r', '\n']))?
        }
    };
    let index = Utf16Index::new(text);
    let start = index.utf16(range.start);
    let caret = start + new.encode_utf16().count();
    Some(Edit {
        start,
        end: index.utf16(range.end),
        text: new,
        select_start: caret,
        select_end: caret,
    })
}

/// Sets a value, and leaves a list the way it is written: in brackets or on lines of its own.
fn set(
    source: &str,
    name: &str,
    kind: Kind,
    input: &str,
    adding: bool,
) -> Option<(std::ops::Range<usize>, String)> {
    let patch = properties::patch(source, name, kind, input, adding)?;
    let is_block = properties::field_list_style(source, name) == Some(properties::ListStyle::Block);
    if adding || kind != Kind::List || !is_block {
        return Some(patch);
    }
    let mut next = source.to_owned();
    next.replace_range(patch.0.clone(), &patch.1);
    let Some((range, new)) =
        properties::list_style_patch(&next, name, properties::ListStyle::Block)
    else {
        return Some(patch);
    };
    // Both replace the value of the same field, so the second one covers the first.
    let covers = range.start <= patch.0.start && range.end >= patch.0.start + patch.1.len();
    let end = range.end + patch.0.len() - patch.1.len();
    Some(if covers {
        (range.start..end, new)
    } else {
        patch
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\n# mine\ntitle: 貓 # 🐈\ntags:\n  - a\n  - \"b, c\"\ndone: false\ncount: 3\nday: 2026-12-22\nnested: {x: [1, 2], y: &a !t z}\nempty:\n---\n\n正文\n";

    fn apply(text: &str, change: &str) -> Option<String> {
        let edit = super::change(text, &serde_json::from_str(change).unwrap())?;
        let mut units: Vec<u16> = text.encode_utf16().collect();
        units.splice(edit.start..edit.end, edit.text.encode_utf16());
        Some(String::from_utf16(&units).unwrap())
    }

    #[test]
    fn reads_every_kind() {
        let panel = panel(NOTE);
        assert!(panel.readable);
        let all: Vec<_> = panel
            .fields
            .iter()
            .map(|f| (f.name.as_str(), f.kind, f.input.as_str(), f.editable))
            .collect();
        assert_eq!(
            all,
            [
                ("title", "text", "貓", true),
                ("tags", "list", "", true),
                ("done", "checkbox", "false", true),
                ("count", "number", "3", true),
                ("day", "date", "2026-12-22", true),
                ("nested", "text", "", false),
                ("empty", "text", "", true),
            ]
        );
        assert_eq!(panel.fields[1].items, ["a", "b, c"]);
        assert!(panel.fields[3].kinds.contains(&"text"));
        assert!(!panel.fields[0].kinds.contains(&"number"));
        assert!(panel.source.unwrap().starts_with("# mine\ntitle"));
        assert_eq!(super::panel("# 題\n").source, None);
        assert!(!super::panel("---\n- a\n---\n").readable);
    }

    #[test]
    fn a_change_leaves_everything_else_as_it_was_written() {
        for (change, old, new) in [
            (
                r#"{"type":"set","name":"title","kind":"text","input":"狗: 1","adding":false}"#,
                "title: 貓 # 🐈",
                "title: \"狗: 1\" # 🐈",
            ),
            (
                r#"{"type":"set","name":"done","kind":"checkbox","input":"true","adding":false}"#,
                "done: false",
                "done: true",
            ),
            (
                r#"{"type":"set","name":"tags","kind":"list","input":"","items":["a","b, c","d"],"adding":false}"#,
                "  - a\n  - \"b, c\"\n",
                "  - a\n  - b, c\n  - d\n",
            ),
            (
                r#"{"type":"convert","name":"count","kind":"text"}"#,
                "count: 3",
                "count: \"3\"",
            ),
            (
                r#"{"type":"remove","name":"nested"}"#,
                "nested: {x: [1, 2], y: &a !t z}\n",
                "",
            ),
            (
                r#"{"type":"move","name":"count","by":-1}"#,
                "done: false\ncount: 3\n",
                "count: 3\ndone: false\n",
            ),
            (
                r#"{"type":"set","name":"new","kind":"date","input":"2026-01-02","adding":true}"#,
                "empty:\n",
                "empty:\n\"new\": \"2026-01-02\"\n",
            ),
        ] {
            let changed = apply(NOTE, change).unwrap_or_else(|| panic!("{change}"));
            assert_eq!(changed, NOTE.replacen(old, new, 1), "{change}");
        }
        let renamed = apply(NOTE, r#"{"type":"rename","name":"title","to":"名"}"#).unwrap();
        assert_eq!(panel(&renamed).fields[0].name, "名");
        for refused in [
            r#"{"type":"rename","name":"title","to":"done"}"#,
            r#"{"type":"set","name":"count","kind":"number","input":"x","adding":false}"#,
            r#"{"type":"set","name":"nested","kind":"text","input":"x","adding":false}"#,
            r#"{"type":"set","name":"done","kind":"text","input":"x","adding":true}"#,
            r#"{"type":"convert","name":"title","kind":"number"}"#,
            r#"{"type":"source","source":"a: [1"}"#,
            r#"{"type":"source","source":"a: 1\n---\nb"}"#,
        ] {
            assert_eq!(apply(NOTE, refused), None, "{refused}");
        }
    }

    #[test]
    fn a_header_comes_and_goes_with_its_properties() {
        let add = r#"{"type":"set","name":"a","kind":"text","input":"1","adding":true}"#;
        let with = apply("# 題\n", add).unwrap();
        assert_eq!(with, "---\n\"a\": \"1\"\n---\n\n# 題\n");
        let remove = r#"{"type":"remove","name":"a"}"#;
        assert_eq!(apply(&with, remove).unwrap(), "# 題\n");
        // A comment is not thrown away with the last property.
        let commented = "---\n# keep\na: 1\n---\nx\n";
        assert_eq!(apply(commented, remove).unwrap(), "---\n# keep\n---\nx\n");
        let edited = apply(NOTE, r#"{"type":"source","source":"a: 1\nb: 2\n"}"#).unwrap();
        assert_eq!(edited, "---\na: 1\nb: 2\n---\n\n正文\n");
    }
}
