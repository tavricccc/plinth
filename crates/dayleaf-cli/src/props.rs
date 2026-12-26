//! Markdown 笔记 YAML frontmatter 属性解析与安全编辑（`get` / `list` / `set` / `remove`）。

use dayleaf_config::Json;

/// 从 YAML frontmatter 中解析出的单个属性值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropValue {
    /// 标量字符串值（已去除外层成对引号）。
    Scalar(String),
    /// 字符串列表（行内 `[a, b]` 或缩进 `- item` 列表）。
    List(Vec<String>),
}

impl PropValue {
    /// 转为供 JSON 输出的值。
    pub fn to_json(&self) -> Json {
        match self {
            PropValue::Scalar(s) => Json::String(s.clone()),
            PropValue::List(items) => {
                Json::Array(items.iter().cloned().map(Json::String).collect())
            }
        }
    }

    /// 转为适合纯文本 CLI 输出的单行表示。
    pub fn display_text(&self) -> String {
        match self {
            PropValue::Scalar(s) => s.clone(),
            PropValue::List(items) => format!("[{}]", items.join(", ")),
        }
    }
}

/// 解析出的单个属性条目（保留 frontmatter 中的出现顺序）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropEntry {
    pub key: String,
    pub value: PropValue,
}

/// 解析出的 frontmatter 摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frontmatter {
    pub has_frontmatter: bool,
    pub entries: Vec<PropEntry>,
}

impl Frontmatter {
    /// 按键名查找属性。
    pub fn get(&self, key: &str) -> Option<&PropValue> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| &entry.value)
    }
}

/// 校验属性键名是否合法（非空、不含换行与冒号、首尾无空白）。
pub fn validate_key(key: &str) -> Result<(), String> {
    if key.is_empty() {
        return Err("属性键名不能为空".to_owned());
    }
    if key.trim() != key {
        return Err(format!("属性键名首尾不能包含空白：{key:?}"));
    }
    if key.contains(['\n', '\r', ':']) {
        return Err(format!("属性键名不能包含换行或冒号：{key:?}"));
    }
    Ok(())
}

/// 定位 YAML frontmatter 的行区间：返回 `(opening_line_end_byte, body_start_byte, closing_line_start_byte, closing_line_end_byte)`。
///
/// 仅当文档首行（允许跳过 UTF-8 BOM）为 `---` 且后续存在闭合 `---` 或 `...` 行时返回 `Some`。
fn find_frontmatter_bounds(text: &str) -> Option<(usize, usize, usize, usize)> {
    let bom_len = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let mut offset = bom_len;
    let mut first_line = true;
    let mut open_end = 0usize;

    for segment in text[bom_len..].split_inclusive('\n') {
        let line_start = offset;
        let line_end = offset + segment.len();
        let trimmed = segment.trim_end_matches(['\r', '\n']).trim();
        if first_line {
            if trimmed != "---" {
                return None;
            }
            first_line = false;
            open_end = line_end;
        } else if trimmed == "---" || trimmed == "..." {
            return Some((open_end, open_end, line_start, line_end));
        }
        offset = line_end;
    }

    None
}

/// 解析 Markdown 文本顶部的 YAML frontmatter 属性列表。
pub fn parse_frontmatter(text: &str) -> Frontmatter {
    let Some((_, body_start, body_end, _)) = find_frontmatter_bounds(text) else {
        return Frontmatter {
            has_frontmatter: false,
            entries: Vec::new(),
        };
    };
    let block = &text[body_start..body_end];
    let lines: Vec<&str> = block.lines().map(|l| l.trim_end_matches('\r')).collect();

    let mut entries: Vec<PropEntry> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || line.starts_with([' ', '\t']) {
            i += 1;
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once(':') else {
            i += 1;
            continue;
        };
        let key = raw_key.trim();
        if key.is_empty() {
            i += 1;
            continue;
        }
        let val_trimmed = raw_val.trim();
        let mut next_i = i + 1;

        let value = if val_trimmed.is_empty() {
            let mut list_items = Vec::new();
            let mut scalar_lines = Vec::new();
            while next_i < lines.len() {
                let sub = lines[next_i];
                if sub.trim().is_empty() {
                    next_i += 1;
                    continue;
                }
                if !sub.starts_with([' ', '\t']) {
                    break;
                }
                let sub_trimmed = sub.trim();
                if let Some(item) = sub_trimmed.strip_prefix("- ") {
                    list_items.push(unquote_yaml_scalar(item.trim()));
                } else if sub_trimmed == "-" {
                    list_items.push(String::new());
                } else {
                    scalar_lines.push(sub_trimmed.to_owned());
                }
                next_i += 1;
            }
            if !list_items.is_empty() {
                PropValue::List(list_items)
            } else {
                PropValue::Scalar(scalar_lines.join("\n"))
            }
        } else if val_trimmed.starts_with('[') && val_trimmed.ends_with(']') {
            let inner = val_trimmed[1..val_trimmed.len() - 1].trim();
            let items = if inner.is_empty() {
                Vec::new()
            } else {
                split_inline_list(inner)
                    .into_iter()
                    .map(|s| unquote_yaml_scalar(&s))
                    .collect()
            };
            PropValue::List(items)
        } else {
            PropValue::Scalar(unquote_yaml_scalar(val_trimmed))
        };

        if let Some(existing) = entries.iter_mut().find(|e| e.key == key) {
            existing.value = value;
        } else {
            entries.push(PropEntry {
                key: key.to_owned(),
                value,
            });
        }
        i = next_i;
    }

    Frontmatter {
        has_frontmatter: true,
        entries,
    }
}

/// 在 Markdown 文档的 YAML frontmatter 中设置或更新属性 `key`，返回修改后的完整文档文本。
pub fn set_property(text: &str, key: &str, value: &str) -> String {
    let formatted_line = format!("{key}: {}\n", format_yaml_scalar(value));
    let Some((_, body_start, body_end, _)) = find_frontmatter_bounds(text) else {
        let (bom, rest) = match text.strip_prefix('\u{feff}') {
            Some(r) => ("\u{feff}", r),
            None => ("", text),
        };
        if rest.is_empty() {
            return format!("{bom}---\n{formatted_line}---\n");
        }
        let sep = if rest.starts_with('\n') || rest.starts_with("\r\n") {
            ""
        } else {
            "\n"
        };
        return format!("{bom}---\n{formatted_line}---\n{sep}{rest}");
    };

    let block = &text[body_start..body_end];
    let mut new_block = String::with_capacity(block.len() + formatted_line.len());
    let mut replaced = false;
    let segments: Vec<&str> = block.split_inclusive('\n').collect();
    let mut i = 0;

    while i < segments.len() {
        let seg = segments[i];
        if is_top_level_key_line(seg, key) {
            if !replaced {
                new_block.push_str(&formatted_line);
                replaced = true;
            }
            i += 1;
            // 跳过属于该键的缩进续行（例如多行列表）。
            while i < segments.len() && is_indented_continuation(segments[i]) {
                i += 1;
            }
            continue;
        }
        new_block.push_str(seg);
        i += 1;
    }

    if !replaced {
        if !new_block.is_empty() && !new_block.ends_with('\n') {
            new_block.push('\n');
        }
        new_block.push_str(&formatted_line);
    }

    let mut out = String::with_capacity(text.len() + formatted_line.len());
    out.push_str(&text[..body_start]);
    out.push_str(&new_block);
    out.push_str(&text[body_end..]);
    out
}

/// 从 Markdown 文档的 YAML frontmatter 中移除属性 `key`。
///
/// 返回 `(更新后的文本, 是否确实移除了该键)`。若移除后 frontmatter 块已无任何有效内容，
/// 一并移除空的 `---` 块。
pub fn remove_property(text: &str, key: &str) -> (String, bool) {
    let Some((_, body_start, body_end, close_end)) = find_frontmatter_bounds(text) else {
        return (text.to_owned(), false);
    };

    let block = &text[body_start..body_end];
    let segments: Vec<&str> = block.split_inclusive('\n').collect();
    let mut new_block = String::with_capacity(block.len());
    let mut removed = false;
    let mut i = 0;

    while i < segments.len() {
        let seg = segments[i];
        if is_top_level_key_line(seg, key) {
            removed = true;
            i += 1;
            while i < segments.len() && is_indented_continuation(segments[i]) {
                i += 1;
            }
            continue;
        }
        new_block.push_str(seg);
        i += 1;
    }

    if !removed {
        return (text.to_owned(), false);
    }

    if new_block.trim().is_empty() {
        let bom = if text.starts_with('\u{feff}') {
            "\u{feff}"
        } else {
            ""
        };
        let rest = &text[close_end..];
        let trimmed_rest = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\n'))
            .unwrap_or(rest);
        return (format!("{bom}{trimmed_rest}"), true);
    }

    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..body_start]);
    out.push_str(&new_block);
    out.push_str(&text[body_end..]);
    (out, true)
}

fn is_top_level_key_line(segment: &str, key: &str) -> bool {
    if segment.starts_with([' ', '\t', '#']) {
        return false;
    }
    let line = segment.trim_end_matches(['\r', '\n']);
    let Some((raw_key, _)) = line.split_once(':') else {
        return false;
    };
    raw_key.trim() == key
}

fn is_indented_continuation(segment: &str) -> bool {
    segment.starts_with([' ', '\t'])
}

fn unquote_yaml_scalar(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\'
                && let Some(next) = chars.next()
            {
                match next {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                }
            } else {
                out.push(ch);
            }
        }
        return out;
    }
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        return s[1..s.len() - 1].replace("''", "'");
    }
    s.to_owned()
}

fn split_inline_list(inner: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escape = false;

    for ch in inner.chars() {
        if escape {
            current.push(ch);
            escape = false;
            continue;
        }
        match (quote, ch) {
            (Some('"'), '\\') => {
                current.push(ch);
                escape = true;
            }
            (Some(q), c) if c == q => {
                current.push(c);
                quote = None;
            }
            (None, '"' | '\'') => {
                current.push(ch);
                quote = Some(ch);
            }
            (None, ',') => {
                items.push(current.trim().to_owned());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        items.push(current.trim().to_owned());
    }
    items
}

fn format_yaml_scalar(value: &str) -> String {
    let needs_quote = value.is_empty()
        || value.trim() != value
        || value.contains(['\n', '\r', '#', '"', '\''])
        || value.contains(": ")
        || value.ends_with(':')
        || value.starts_with([
            '-', '?', '[', ']', '{', '}', '&', '*', '!', '|', '>', '%', '@', '`',
        ]);

    if !needs_quote {
        return value.to_owned();
    }

    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scalars_lists_and_preserves_order() {
        let doc = "\
---
title: \"Hello: World\"
status: draft
tags:
  - rust
  - dayleaf
aliases: [alpha, \"beta, gamma\"]
---

# Body
";
        let fm = parse_frontmatter(doc);
        assert!(fm.has_frontmatter);
        assert_eq!(
            fm.get("title"),
            Some(&PropValue::Scalar("Hello: World".to_owned()))
        );
        assert_eq!(
            fm.get("status"),
            Some(&PropValue::Scalar("draft".to_owned()))
        );
        assert_eq!(
            fm.get("tags"),
            Some(&PropValue::List(vec![
                "rust".to_owned(),
                "dayleaf".to_owned()
            ]))
        );
        assert_eq!(
            fm.get("aliases"),
            Some(&PropValue::List(vec![
                "alpha".to_owned(),
                "beta, gamma".to_owned()
            ]))
        );
    }

    #[test]
    fn set_creates_frontmatter_and_updates_existing_keys() {
        let body = "# Heading\n\nBody text.\n";
        let with_title = set_property(body, "title", "My Note");
        assert!(with_title.starts_with("---\ntitle: My Note\n---\n\n# Heading"));

        let updated = set_property(&with_title, "title", "Updated: Note");
        let fm = parse_frontmatter(&updated);
        assert_eq!(
            fm.get("title"),
            Some(&PropValue::Scalar("Updated: Note".to_owned()))
        );

        let with_status = set_property(&updated, "status", "done");
        let fm2 = parse_frontmatter(&with_status);
        assert_eq!(fm2.entries.len(), 2);
        assert_eq!(
            fm2.get("status"),
            Some(&PropValue::Scalar("done".to_owned()))
        );
    }

    #[test]
    fn remove_deletes_multiline_property_and_cleans_empty_block() {
        let doc = "\
---
tags:
  - one
  - two
status: draft
---

# Body
";
        let (after_tags, removed) = remove_property(doc, "tags");
        assert!(removed);
        let fm = parse_frontmatter(&after_tags);
        assert!(fm.has_frontmatter);
        assert_eq!(fm.get("tags"), None);
        assert_eq!(
            fm.get("status"),
            Some(&PropValue::Scalar("draft".to_owned()))
        );

        let (after_all, removed2) = remove_property(&after_tags, "status");
        assert!(removed2);
        assert_eq!(after_all, "# Body\n");
    }
}
