//! 静态 HTML 文件（`.html` / `.htm`）的只读预览转换：将本地静态 HTML 文档转换为结构化
//! Markdown 文本，保留标题、段落、列表、链接、代码块、引用与表格，严格剥离 `<script>`、
//! `<style>` 等非正文元素，且绝不发起任何网络请求。

use std::collections::HashSet;
use std::path::{Component, Path};
use std::sync::Arc;

use crate::convert::previewable_image;
use crate::markdown::from_html::from_html;

/// 能读的静态 HTML 文件大小上限（字节，32 MiB）。
const MAX_FILE: u64 = 32 * 1024 * 1024;

/// 单个本地预览图片资源的大小上限（字节，16 MiB）。
const MAX_MEDIA_FILE: u64 = 16 * 1024 * 1024;

/// 单份 HTML 预览最多附带的本地图片数量。
const MAX_MEDIA_COUNT: usize = 128;

/// 静态 HTML 预览转换结果。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Converted {
    /// 从 `<title>` 中提取的文档标题（若存在且非空）。
    pub title: Option<String>,
    /// 转换得到的结构化 Markdown 文本。
    pub markdown: String,
    /// 从文档所在目录安全收集的本地相对图片资源（Markdown 中引用的相对路径与原始字节）。
    pub media: Vec<(String, Arc<[u8]>)>,
}

/// `path` 是否是静态 HTML 文件（`.html` 或 `.htm`，忽略大小写）。
pub fn is_html(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
}

/// 读取本地静态 HTML 文件 `path` 并转换为 Markdown 预览。
///
/// 严格离线执行：绝不发起网络请求；仅收集位于 `path` 所在目录（及其子目录）内的本地相对图片。
///
/// # Errors
///
/// 文件无法读取、超过大小上限（32 MiB）或无法按 UTF-8 / UTF-16 解码时返回错误信息。
pub fn load(path: &Path) -> Result<Converted, String> {
    let metadata = plinth_backend::fs::metadata(path).map_err(|e| e.to_string())?;
    if metadata.len > MAX_FILE {
        return Err(format!(
            "HTML file exceeds preview size limit ({} MiB)",
            MAX_FILE >> 20
        ));
    }
    let bytes = plinth_backend::fs::read(path).map_err(|e| e.to_string())?;
    let mut converted = convert(&bytes)?;
    if let Some(base_dir) = path.parent() {
        converted.media = collect_local_media(&converted.markdown, base_dir);
    }
    Ok(converted)
}

/// 将内存中的静态 HTML 字节序列 `bytes` 转换为 Markdown 预览（不访问文件系统或网络）。
///
/// # Errors
///
/// 内容不是合法的 UTF-8 或带 BOM 的 UTF-16 文本时返回错误信息。
pub fn convert(bytes: &[u8]) -> Result<Converted, String> {
    let text = decode_html_bytes(bytes)?;
    Ok(convert_str(&text))
}

/// 将静态 HTML 字符串 `html` 转换为 Markdown 预览（不访问文件系统或网络）。
pub fn convert_str(html: &str) -> Converted {
    let title = extract_title(html);
    let sanitized = strip_raw_non_content_elements(html);
    let body = from_html(&sanitized).text;
    let trimmed = body.trim();

    let markdown = match &title {
        Some(t) if !starts_with_h1(trimmed) => {
            if trimmed.is_empty() {
                format!("# {t}\n")
            } else {
                format!("# {t}\n\n{trimmed}\n")
            }
        }
        _ => {
            if trimmed.is_empty() {
                String::new()
            } else {
                format!("{trimmed}\n")
            }
        }
    };

    Converted {
        title,
        markdown,
        media: Vec::new(),
    }
}

/// 按 UTF-8 或带 BOM 的 UTF-16 解码 HTML 字节。
fn decode_html_bytes(bytes: &[u8]) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair));
        return char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .map_err(|_| "invalid UTF-16LE HTML content".to_owned());
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_be_bytes(pair));
        return char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .map_err(|_| "invalid UTF-16BE HTML content".to_owned());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "invalid UTF-8 HTML content".to_owned())?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text).to_owned())
}

/// 提取第一个 `<title>...</title>` 中的纯文本标题（合并空白并解码基本 HTML 实体）。
fn extract_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut offset = 0;
    while let Some(rel) = lower[offset..].find("<title") {
        let start = offset + rel;
        let after_name = &lower[start + 6..];
        let valid_boundary = after_name.is_empty()
            || after_name.starts_with(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/');
        if !valid_boundary {
            offset = start + 6;
            continue;
        }
        let open_end = html[start..].find('>')? + start + 1;
        let close_rel = lower[open_end..].find("</title")?;
        let raw = &html[open_end..open_end + close_rel];
        let decoded = decode_basic_entities(raw);
        let collapsed: String = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
        return (!collapsed.is_empty()).then_some(collapsed);
    }
    None
}

fn starts_with_h1(markdown: &str) -> bool {
    markdown.starts_with("# ")
}

/// 严格剥离 `<script>`、`<style>`、`<noscript>`、`<template>`、`<iframe>`、`<object>`、
/// `<applet>` 及其完整原始文本内容（不因脚本或样式内部包含 `<` 或伪标签而泄漏）。
fn strip_raw_non_content_elements(html: &str) -> String {
    const STRIP_PAIRED: [&str; 7] = [
        "script", "style", "noscript", "template", "iframe", "object", "applet",
    ];
    const STRIP_VOID: [&str; 1] = ["embed"];

    let mut out = String::with_capacity(html.len());
    let bytes = html.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let Some(rel_lt) = html[i..].find('<') else {
            out.push_str(&html[i..]);
            break;
        };
        let lt = i + rel_lt;
        out.push_str(&html[i..lt]);

        // 跳过 HTML 注释，避免注释内的 `<script>` 误触发。
        if html[lt..].starts_with("<!--") {
            match html[lt + 4..].find("-->") {
                Some(end) => {
                    i = lt + 4 + end + 3;
                    continue;
                }
                None => break,
            }
        }

        let after_lt = &html[lt + 1..];
        let name_len = after_lt
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or(after_lt.len());
        let tag_name = after_lt[..name_len].to_ascii_lowercase();

        if STRIP_VOID.contains(&tag_name.as_str()) {
            match find_tag_close(&html[lt + 1..]) {
                Some(end) => {
                    i = lt + 1 + end + 1;
                    continue;
                }
                None => break,
            }
        }

        if STRIP_PAIRED.contains(&tag_name.as_str()) {
            let Some(open_end_rel) = find_tag_close(&html[lt + 1..]) else {
                break;
            };
            let open_tag = &html[lt + 1..lt + 1 + open_end_rel];
            let content_start = lt + 1 + open_end_rel + 1;
            if open_tag.trim_end().ends_with('/') {
                i = content_start;
                continue;
            }
            if let Some(after_close) = find_closing_tag(html, content_start, &tag_name) {
                i = after_close;
            } else {
                // 未闭合的 `<script>` / `<style>` 丢弃至文末，绝不泄漏原文。
                break;
            }
            continue;
        }

        out.push('<');
        i = lt + 1;
    }

    out
}

/// 在标签体 `body`（不含起始 `<`）中找到引号外的第一个 `>`。
fn find_tag_close(body: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (idx, ch) in body.char_indices() {
        match (quote, ch) {
            (None, '"' | '\'') => quote = Some(ch),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(idx),
            _ => {}
        }
    }
    None
}

/// 从 `from` 开始查找大小写不敏感的闭合标签 `</tag_name ...>`，返回其 `>` 之后的字节偏移。
fn find_closing_tag(html: &str, from: usize, tag_name: &str) -> Option<usize> {
    let mut pos = from;
    while let Some(rel) = html[pos..].find("</") {
        let start = pos + rel;
        let after = &html[start + 2..];
        if after.len() >= tag_name.len() && after[..tag_name.len()].eq_ignore_ascii_case(tag_name) {
            let rest = &after[tag_name.len()..];
            if let Some(first) = rest.chars().next()
                && (first == '>' || first.is_ascii_whitespace())
                && let Some(gt) = rest.find('>')
            {
                return Some(start + 2 + tag_name.len() + gt + 1);
            }
        }
        pos = start + 2;
    }
    None
}

/// 解码标题中常见的 HTML 命名与数字实体。
fn decode_basic_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        let Some(semi) = rest.find(';').filter(|&n| n > 0 && n <= 16) else {
            out.push('&');
            continue;
        };
        let entity = &rest[..semi];
        let decoded = if let Some(hex) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        } else if let Some(dec) = entity.strip_prefix('#') {
            dec.parse::<u32>().ok().and_then(char::from_u32)
        } else {
            match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                other => crate::markdown::named_entity(other),
            }
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &rest[semi + 1..];
        } else {
            out.push('&');
        }
    }
    out.push_str(rest);
    out
}

/// 扫描 Markdown 中的图片引用，仅从 `base_dir` 内安全加载本地相对图片资源（绝不访问网络或越出目录）。
fn collect_local_media(markdown: &str, base_dir: &Path) -> Vec<(String, Arc<[u8]>)> {
    let mut media = Vec::new();
    let mut seen = HashSet::new();
    let mut rest = markdown;

    while let Some(pos) = rest.find("![") {
        rest = &rest[pos + 2..];
        let Some(alt_end) = rest.find("](") else {
            continue;
        };
        rest = &rest[alt_end + 2..];
        let Some(url_end) = rest.find(')') else {
            continue;
        };
        let raw_target = rest[..url_end].trim();
        rest = &rest[url_end + 1..];

        let target = raw_target
            .strip_prefix('<')
            .and_then(|s| s.strip_suffix('>'))
            .unwrap_or(raw_target)
            .split_whitespace()
            .next()
            .unwrap_or("");
        if target.is_empty() || !seen.insert(target.to_owned()) {
            continue;
        }
        if media.len() >= MAX_MEDIA_COUNT {
            break;
        }
        let Some(rel_path) = safe_local_image_rel(target) else {
            continue;
        };
        let full = base_dir.join(rel_path);
        let Ok(meta) = plinth_backend::fs::metadata(&full) else {
            continue;
        };
        if meta.len > MAX_MEDIA_FILE {
            continue;
        }
        if let Ok(bytes) = plinth_backend::fs::read(&full) {
            media.push((target.to_owned(), Arc::from(bytes)));
        }
    }

    media
}

fn safe_local_image_rel(target: &str) -> Option<&Path> {
    if target.contains("://")
        || target.starts_with("//")
        || target.starts_with('/')
        || target.starts_with("data:")
        || target.starts_with("javascript:")
    {
        return None;
    }
    let clean = target.split(['?', '#']).next().unwrap_or("");
    let path = Path::new(clean);
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !previewable_image(&ext) {
        return None;
    }
    for comp in path.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(path)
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

    #[test]
    fn strips_scripts_styles_and_extracts_structured_content() {
        let html = r#"<!DOCTYPE html>
<html>
<head>
  <title>Static Preview &amp; Guide</title>
  <style>
    body { color: red; }
    .hidden::before { content: "<p>CSS leak</p>"; }
  </style>
  <script>
    if (1 < 2 && 3 > 1) {
      const fake = "<script>alert('xss')</script><p>JS leak</p>";
      fetch("https://example.com/should-never-run");
    }
  </script>
</head>
<body>
  <p>Intro paragraph with <strong>bold</strong> and <code>inline_code()</code>.</p>
  <h2>Features</h2>
  <ul>
    <li>First item</li>
    <li>Second item with <a href="https://example.com/docs">Docs</a></li>
  </ul>
  <pre><code class="language-rust">fn main() {
    println!("hi");
}</code></pre>
  <table>
    <thead><tr><th>Name</th><th>Value</th></tr></thead>
    <tbody><tr><td>Alpha</td><td>42</td></tr></tbody>
  </table>
  <noscript><p>No script fallback</p></noscript>
  <iframe src="https://evil.example/frame">fallback</iframe>
</body>
</html>"#;

        let converted = convert_str(html);
        assert_eq!(converted.title.as_deref(), Some("Static Preview & Guide"));
        assert!(
            converted
                .markdown
                .starts_with("# Static Preview & Guide\n\n")
        );
        assert!(converted.markdown.contains("**bold**"));
        assert!(converted.markdown.contains("`inline_code()`"));
        assert!(converted.markdown.contains("## Features"));
        assert!(converted.markdown.contains("- First item"));
        assert!(
            converted
                .markdown
                .contains("[Docs](https://example.com/docs)")
        );
        assert!(converted.markdown.contains("```rust\nfn main()"));
        assert!(converted.markdown.contains("| Name | Value |"));
        assert!(converted.markdown.contains("| Alpha | 42 |"));

        // Strictly stripped elements must never leak.
        assert!(!converted.markdown.contains("color: red"));
        assert!(!converted.markdown.contains("CSS leak"));
        assert!(!converted.markdown.contains("JS leak"));
        assert!(!converted.markdown.contains("alert"));
        assert!(!converted.markdown.contains("should-never-run"));
        assert!(!converted.markdown.contains("No script fallback"));
        assert!(!converted.markdown.contains("evil.example"));
    }

    #[test]
    fn does_not_duplicate_title_when_body_starts_with_h1() {
        let html =
            "<html><head><title>Doc</title></head><body><h1>Doc</h1><p>Body</p></body></html>";
        let converted = convert_str(html);
        assert_eq!(converted.title.as_deref(), Some("Doc"));
        assert_eq!(converted.markdown.matches("# Doc").count(), 1);
        assert!(converted.markdown.contains("Body"));
    }

    #[test]
    fn converts_utf16_bom_and_unclosed_script_safely() {
        let html = "<p>Visible</p><script>const secret = 123;";
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in html.encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        let converted = convert(&utf16).unwrap();
        assert!(converted.markdown.contains("Visible"));
        assert!(!converted.markdown.contains("secret"));
    }

    #[test]
    fn loads_local_file_and_only_collects_confined_relative_images() {
        let dir = std::env::temp_dir().join(format!("plinth-html-preview-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("img")).unwrap();
        std::fs::write(dir.join("img/local.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        let file = dir.join("index.html");
        std::fs::write(
            &file,
            r#"<html><body>
                <img src="img/local.png" alt="Local">
                <img src="https://example.com/remote.png" alt="Remote">
                <img src="../outside.png" alt="Escape">
            </body></html>"#,
        )
        .unwrap();

        let converted = load(&file).unwrap();
        assert_eq!(converted.media.len(), 1);
        assert_eq!(converted.media[0].0, "img/local.png");
        assert_eq!(&*converted.media[0].1, b"\x89PNG\r\n\x1a\n");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
