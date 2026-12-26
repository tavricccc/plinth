//! 单文件与独立资源目录 HTML 导出器：忠实承接当前主题配色与印刷排版规则。

use std::collections::HashSet;
use std::fmt::Write as _;
use std::ops::Range;
use std::path::{Path, PathBuf};

use pulldown_cmark::{BlockQuoteKind, Event, LinkType, Parser, Tag, TagEnd, html};

use super::{
    escape_html_attr, escape_html_text, resolve_local_asset, sanitize_css_color,
    sanitize_css_font_stack, sanitize_css_page_size, sanitize_link_url, split_front_matter,
};

use crate::markdown::syntax::{MarkDelimiterKind, inspect_inline_syntax};
use crate::markdown::{ParseOptions, parse_with_options};

/// 提示块的图标，与界面中绘制的相同；次序同 [`HtmlExportOptions::alert_names`]。
const ALERT_ICONS: [&str; 5] = [
    r#"<circle cx="12" cy="12" r="9.5"/><path d="M12 11.5v5M12 7.7v0"/>"#,
    r#"<path d="M9.2 17.6 7.3 14.7a7 7 0 1 1 9.4 0l-1.9 2.9zM10.2 21.5h3.6"/>"#,
    r#"<circle cx="12" cy="12" r="9.5"/><path d="M12 7.2v5.4M12 16.4v0"/>"#,
    r#"<path d="M12 3l10 17.5H2zM12 9.5v4.1M12 17v0"/>"#,
    r#"<path d="M8 2.5h8l5.5 5.5v8L16 21.5H8L2.5 16V8zM12 7.2v5.4M12 16.4v0"/>"#,
];

/// 笔记卡片的图标。
const NOTE_ICON: &str = r#"<path d="M6 3h8l4 4v14H6zM9 12h6M9 16h6"/>"#;

/// HTML 导出沿用的主题配色与排版指标。
#[derive(Debug, Clone)]
pub struct HtmlTheme<'a> {
    /// 页面背景色（CSS 十六进制，如 `#ffffff`）。
    pub bg: &'a str,
    /// 正文文字色。
    pub fg: &'a str,
    /// 次要说明文字色。
    pub muted: &'a str,
    /// 强调色（勾选的待办）。
    pub accent: &'a str,
    /// 分隔线与表格边框色。
    pub border: &'a str,
    /// 代码块与行内代码底色。
    pub code_bg: &'a str,
    /// 高亮文字底色。
    pub highlight: &'a str,
    /// 正文字体族栈。
    pub body_font: &'a str,
    /// 等宽代码字体族栈。
    pub code_font: &'a str,
    /// 正文字号（逻辑像素）。
    pub base_size: f32,
    /// 行高倍数。
    pub line_height: f32,
    /// 字间距（em）。
    pub letter_spacing: f32,
    /// 顶层纯文本段落首行缩进（字符 / `em`，`0` 为关闭）。
    pub first_line_indent: u8,
    /// 双向文本基准方向（`"auto"` / `"ltr"` / `"rtl"`）。
    pub text_direction: &'a str,
    /// 正文栏宽（像素）。
    pub content_width: f32,
    /// 打印 `@page` 纸张规格（如 `"A4"`、`"Letter"`、`"A5"`）。
    pub page_size_css: &'a str,
}

/// HTML 导出选项。
#[derive(Debug, Clone)]
pub struct HtmlExportOptions<'a> {
    /// 文档默认标题（YAML 中含 `title` 字段时优先使用后者）。
    pub title: &'a str,
    /// 源 Markdown 所在目录，用于解析相对图片路径。
    pub source_dir: Option<&'a Path>,
    /// 为 `true` 时将本地图片转为 Base64 `data:` URI 内联进单个 HTML 文件；为 `false` 时
    /// 收集到 `assets` 并改写为相对路径。
    pub inline_assets: bool,
    /// Render ordinary single newlines as visible `<br>` line breaks.
    pub preserve_line_breaks: bool,
    /// Markdown syntax parsing options.
    pub parse_options: ParseOptions,
    /// 提示块的名称：备注、提示、重要、警告、注意。
    pub alert_names: [&'a str; 5],
    /// 主题外观配置。
    pub theme: HtmlTheme<'a>,
}

/// HTML 导出生成结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlExportOutput {
    /// 完整的 HTML5 文档内容。
    pub html: String,
    /// 当 `inline_assets == false` 时需要随页面一同复制的资源 `(相对目标路径, 源路径)`。
    pub assets: Vec<(String, PathBuf)>,
    /// 内联进 HTML 的本地图片数量。
    pub inlined_images: usize,
}

/// 将 Markdown 文本渲染为带完整样式与打印分节保护的 HTML5 文档。
pub fn render_html(
    source: &str,
    out_stem: &str,
    options: &HtmlExportOptions<'_>,
) -> HtmlExportOutput {
    let source = &plain_marks(source, options.parse_options);
    let (yaml_title, body) = split_front_matter(source);
    let title = yaml_title.as_deref().unwrap_or(options.title);
    let files_dir = format!("{}_files", sanitize_stem(out_stem));
    let mut used_names = HashSet::new();
    let mut assets = Vec::new();
    let mut inlined_images = 0usize;

    let effective_opts = options.parse_options.effective();
    let preserve_line_breaks = options.preserve_line_breaks || effective_opts.preserve_line_breaks;
    let parser = Parser::new_ext(body, options.parse_options.cmark_options());
    let events = parser.map(|mut event| {
        match &mut event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                if !sanitize_link_url(dest_url) {
                    *dest_url = "#".into();
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                if let Some(asset_path) = resolve_local_asset(options.source_dir, dest_url) {
                    if options.inline_assets {
                        if let Some(data_uri) = inline_data_uri(&asset_path) {
                            *dest_url = data_uri.into();
                            inlined_images += 1;
                        }
                    } else {
                        let name = unique_asset_name(&asset_path, &mut used_names);
                        let rel = format!("{files_dir}/{name}");
                        assets.push((rel.clone(), asset_path));
                        *dest_url = format!("./{rel}").into();
                    }
                }
            }
            Event::SoftBreak if preserve_line_breaks => {
                event = Event::HardBreak;
            }
            _ => {}
        }
        event
    });

    let mut body_html = String::new();
    html::push_html(
        &mut body_html,
        like_the_app(events.collect(), &options.alert_names).into_iter(),
    );

    let theme = &options.theme;
    let page_size = sanitize_css_page_size(theme.page_size_css);
    let bg = sanitize_css_color(theme.bg, "#ffffff");
    let fg = sanitize_css_color(theme.fg, "#1f2328");
    let muted = sanitize_css_color(theme.muted, "#656d76");
    let accent = sanitize_css_color(theme.accent, "#0969da");
    let border = sanitize_css_color(theme.border, "#d0d7de");
    let code_bg = sanitize_css_color(theme.code_bg, "#f6f8fa");
    let highlight = sanitize_css_color(theme.highlight, "#fff3a3");
    let body_font = sanitize_css_font_stack(theme.body_font, "sans-serif");
    let code_font = sanitize_css_font_stack(theme.code_font, "monospace");
    let base_size = if theme.base_size.is_finite() {
        theme.base_size
    } else {
        16.0
    };
    let line_height = if theme.line_height.is_finite() {
        theme.line_height
    } else {
        1.5
    };
    let letter_spacing = if theme.letter_spacing.is_finite() {
        theme.letter_spacing
    } else {
        0.0
    };
    let content_width = if theme.content_width.is_finite() {
        theme.content_width
    } else {
        720.0
    };
    let letter_spacing_css = if letter_spacing.abs() > f32::EPSILON {
        format!("\n  letter-spacing: {letter_spacing}em;")
    } else {
        String::new()
    };
    let first_line_indent = theme.first_line_indent.min(8);
    let first_line_indent_css = if first_line_indent > 0 {
        format!(
            "\nmain > p {{ text-indent: {}em; }}\nmain > p:has(> img:only-child) {{ text-indent: 0; }}",
            first_line_indent
        )
    } else {
        String::new()
    };
    let css = format!(
        r#"@page {{ size: {page_size}; margin: 18mm; }}
:root {{
  --bg: {bg};
  --fg: {fg};
  --muted: {muted};
  --accent: {accent};
  --border: {border};
  --code-bg: {code_bg};
  --highlight: {highlight};
  --body-font: {body_font};
  --code-font: {code_font};
  --base-size: {base_size:.1}px;
}}
html {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; }}
* {{ box-sizing: border-box; }}
body {{
  margin: 0;
  padding: 40px 24px 64px;
  background: var(--bg);
  color: var(--fg);
  font-family: var(--body-font);
  font-size: {base_size:.1}px;
  line-height: {line_height:.2};{letter_spacing_css}
  -webkit-font-smoothing: antialiased;
}}
main {{
  max-width: {content_width:.0}px;
  margin: 0 auto;
}}
h1, h2, h3, h4, h5, h6 {{
  line-height: 1.3;
  margin: calc(var(--base-size) * 1.25) 0 0.6em;
  break-after: avoid;
}}
h1 {{ font-size: 2em; margin-top: calc(var(--base-size) * 2); }}
h2 {{ font-size: 1.5em; margin-top: calc(var(--base-size) * 1.75); }}
h3 {{ margin-top: calc(var(--base-size) * 1.5); }}
p, ul, ol, blockquote, table, pre {{ margin: 0.9em 0; }}{first_line_indent_css}
main > :first-child {{ margin-top: 0; }}
a {{ color: inherit; text-underline-offset: 0.2em; }}
mark {{ background: var(--highlight); color: inherit; border-radius: 3px; padding: 0 0.15em; }}
.math {{ font-family: var(--code-font); }}
ul, ol {{ padding-inline-start: 1.5em; }}
li > ul, li > ol {{ margin: 0; }}
li:has(> input), li:has(> p > input) {{ list-style: none; }}
input[type=checkbox] {{
  appearance: none;
  -webkit-appearance: none;
  font-size: inherit;
  width: 1.05em;
  height: 1.05em;
  margin: 0 0.45em 0 -1.5em;
  vertical-align: -0.15em;
  border: 1.5px solid var(--muted);
  border-radius: 0.28em;
}}
input[type=checkbox]:checked {{
  border-color: var(--accent);
  background: var(--accent);
}}
input[type=checkbox]:checked::before {{
  content: "";
  display: block;
  width: 32%;
  height: 62%;
  margin: 4% auto 0;
  border: solid #ffffff;
  border-width: 0 2px 2px 0;
  transform: rotate(45deg);
}}
.done {{ color: var(--muted); }}
.icon {{ width: 1.2em; height: 1.2em; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }}
.note {{ font-weight: 600; }}
.card {{
  display: flex;
  align-items: center;
  gap: 0.7em;
  margin: 0.5em 0;
  padding: 0.75em 1em;
  border: 1px solid var(--border);
  border-radius: 12px;
  text-indent: 0;
  break-inside: avoid;
}}
code {{
  font-family: var(--code-font);
  font-size: 0.9em;
  background: var(--code-bg);
  padding: 0.15em 0.35em;
  border-radius: 4px;
}}
pre {{
  background: var(--code-bg);
  padding: 14px 16px;
  border-radius: 8px;
  overflow-x: auto;
  break-inside: avoid;
}}
pre code {{ background: transparent; padding: 0; font-size: 0.88em; }}
blockquote {{
  margin: 0.9em 0;
  padding: 0 1em;
  border-inline-start: 3px solid var(--fg);
  break-inside: avoid;
}}
blockquote > :first-child {{ margin-top: 0; }}
blockquote > :last-child {{ margin-bottom: 0; }}
blockquote[class^=markdown-alert] {{ position: relative; padding-inline-start: 2.6em; }}
blockquote > .icon {{ position: absolute; inset-inline-start: 0.85em; top: 0.22em; }}
blockquote > .icon + * {{ margin-top: 0; }}
table {{
  border-collapse: separate;
  border-spacing: 0;
  width: 100%;
  border: 1px solid var(--border);
  border-radius: 10px;
  overflow: hidden;
  break-inside: avoid;
}}
th, td {{
  border: 0 solid var(--border);
  border-inline-end-width: 1px;
  border-bottom-width: 1px;
  padding: 8px 12px;
  text-align: start;
}}
:is(th, td):last-child {{ border-inline-end-width: 0; }}
tbody tr:last-child > td {{ border-bottom-width: 0; }}
th {{ background: var(--code-bg); font-weight: 600; }}
hr {{ border: none; border-top: 1px solid var(--border); margin: 1.8em 0; }}
img {{ max-width: 100%; height: auto; border-radius: 6px; break-inside: avoid; }}
@media print {{
  body {{ padding: 0; background: #ffffff; }}
  main {{ max-width: none; }}
}}"#,
    );

    let dir = match theme.text_direction {
        "ltr" => "ltr",
        "rtl" => "rtl",
        _ => "auto",
    };
    let mut html = String::with_capacity(css.len() + body_html.len() + 256);
    let _ = write!(
        html,
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>\n{css}\n</style>\n</head>\n<body>\n<main dir=\"{dir}\">\n{body_html}\n</main>\n</body>\n</html>\n",
        escape_html_attr(title)
    );

    HtmlExportOutput {
        html,
        assets,
        inlined_images,
    }
}

/// 把标准 HTML 输出中与界面不同的部分换成界面的样子：待办、提示块的图标、嵌入的笔记。
fn like_the_app<'a>(events: Vec<Event<'a>>, alert_names: &[&str; 5]) -> Vec<Event<'a>> {
    let html = |text: String| Event::InlineHtml(text.into());
    let mut out: Vec<Event<'a>> = Vec::with_capacity(events.len());
    let mut done = false;
    let mut events = events.into_iter().peekable();
    while let Some(event) = events.next() {
        if done && ends_line_of_item(&event) {
            out.push(html("</s>".to_owned()));
            done = false;
        }
        match event {
            Event::TaskListMarker(checked) => {
                let state = if checked { " checked" } else { "" };
                out.push(html(format!("<input type=\"checkbox\" disabled{state}>")));
                if checked {
                    out.push(html("<s class=\"done\">".to_owned()));
                    done = true;
                }
            }
            Event::Start(Tag::BlockQuote(Some(kind))) => {
                let index = match kind {
                    BlockQuoteKind::Note => 0,
                    BlockQuoteKind::Tip => 1,
                    BlockQuoteKind::Important => 2,
                    BlockQuoteKind::Warning => 3,
                    BlockQuoteKind::Caution => 4,
                };
                let name = escape_html_attr(alert_names[index]);
                out.push(Event::Start(Tag::BlockQuote(Some(kind))));
                out.push(html(icon(
                    ALERT_ICONS[index],
                    &format!("role=\"img\" aria-label=\"{name}\""),
                )));
            }
            // 图片文件已经换成可以读取的地址，剩下的是笔记。
            Event::Start(Tag::Image {
                link_type: LinkType::WikiLink { .. },
                dest_url,
                ..
            }) if !is_picture(&dest_url) => {
                let mut name = String::new();
                for inner in events.by_ref() {
                    match inner {
                        Event::End(TagEnd::Image) => break,
                        Event::Text(text) => name.push_str(&text),
                        _ => {}
                    }
                }
                let name = escape_html_text(name.rsplit('/').next().unwrap_or(&name));
                let line_starts = matches!(
                    out.last(),
                    None | Some(Event::Start(Tag::Paragraph) | Event::HardBreak | Event::SoftBreak)
                ) || out.last().is_some_and(is_card);
                let line_ends = matches!(
                    events.peek(),
                    None | Some(
                        Event::End(TagEnd::Paragraph) | Event::HardBreak | Event::SoftBreak
                    )
                );
                if line_starts && line_ends {
                    // 卡片自成一行，前后不再换行。
                    out.pop_if(|last| matches!(last, Event::HardBreak | Event::SoftBreak));
                    events.next_if(|next| matches!(next, Event::HardBreak | Event::SoftBreak));
                    let icon = icon(NOTE_ICON, "aria-hidden=\"true\"");
                    out.push(html(format!("{CARD}{icon}{name}</span>")));
                } else {
                    out.push(html(format!("<span class=\"note\">{name}</span>")));
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// 独占一行的笔记卡片的开头。
const CARD: &str = "<span class=\"note card\">";

fn is_card(event: &Event<'_>) -> bool {
    matches!(event, Event::InlineHtml(text) if text.starts_with(CARD))
}

fn icon(shape: &str, attributes: &str) -> String {
    format!("<svg class=\"icon\" {attributes} viewBox=\"0 0 24 24\">{shape}</svg>")
}

fn is_picture(url: &str) -> bool {
    url.starts_with("data:") || url.starts_with("./") || url.contains("://")
}

/// 待办这一行的文字是否到此为止：后面是下一层清单、另一段或项目的结尾。
fn ends_line_of_item(event: &Event<'_>) -> bool {
    match event {
        Event::End(TagEnd::Paragraph | TagEnd::Item) => true,
        Event::Start(tag) => !matches!(
            tag,
            Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Superscript
                | Tag::Subscript
                | Tag::Link { .. }
                | Tag::Image { .. }
        ),
        _ => false,
    }
}

/// Writes marks as HTML and leaves comments out: the page is made with a parser that knows neither
/// highlights nor bold text that touches Chinese punctuation, and would show comments.
fn plain_marks(text: &str, options: ParseOptions) -> String {
    let mut edits: Vec<(Range<usize>, &str)> = Vec::new();
    let mut inline = |range: Range<usize>| {
        let syntax = inspect_inline_syntax(&text[range.clone()], options);
        let moved = |r: &Range<usize>| range.start + r.start..range.start + r.end;
        let comments = &syntax.comments;
        for mark in &syntax.marks {
            let (open, close) = match mark.kind {
                MarkDelimiterKind::Bold => ("<strong>", "</strong>"),
                MarkDelimiterKind::Italic => ("<em>", "</em>"),
                MarkDelimiterKind::Strike => ("<del>", "</del>"),
                MarkDelimiterKind::Highlight => ("<mark>", "</mark>"),
                MarkDelimiterKind::Code => continue,
            };
            for (at, tag) in [(&mark.open, open), (&mark.close, close)] {
                if !comments.iter().any(|c| c.contains(&at.start)) {
                    edits.push((moved(at), tag));
                }
            }
        }
        edits.extend(comments.iter().map(|c| (moved(c), "")));
    };
    for leaf in parse_with_options(text, options).leaves {
        if leaf.prose {
            inline(leaf.range);
        } else if leaf.table {
            let mut at = leaf.range.start;
            for cell in text[leaf.range].split_inclusive(['|', '\n']) {
                inline(at..at + cell.len());
                at += cell.len();
            }
        }
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (range, tag) in edits {
        if range.start >= done {
            out.push_str(&text[done..range.start]);
            out.push_str(tag);
            done = range.end;
        }
    }
    out.push_str(&text[done..]);
    out
}

/// 将 Markdown 导出为 HTML 文件；若关闭内联则在同目录下写入 `<stem>_files/` 资源目录。
///
/// # Errors
///
/// 创建目标目录、读取引用图片或写入输出文件失败时返回 `std::io::Error`。
pub fn write_html_export(
    source: &str,
    out_path: &Path,
    options: &HtmlExportOptions<'_>,
) -> std::io::Result<usize> {
    let stem = out_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("export");
    let rendered = render_html(source, stem, options);
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        dayleaf_backend::fs::create_dir_all(parent)?;
    }
    dayleaf_backend::fs::write(out_path, rendered.html.as_bytes())?;
    let parent = out_path.parent().unwrap_or_else(|| Path::new(""));
    for (rel, src) in &rendered.assets {
        let dest = parent.join(rel);
        if let Some(dir) = dest.parent() {
            dayleaf_backend::fs::create_dir_all(dir)?;
        }
        let bytes = dayleaf_backend::fs::read(src)?;
        dayleaf_backend::fs::write(&dest, &bytes)?;
    }
    Ok(rendered.inlined_images + rendered.assets.len())
}

fn sanitize_stem(stem: &str) -> String {
    let clean: String = stem
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | ' ') {
                '-'
            } else {
                c
            }
        })
        .collect();
    if clean.is_empty() {
        "export".to_owned()
    } else {
        clean
    }
}

fn unique_asset_name(path: &Path, used: &mut HashSet<String>) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("image");
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty());
    let mut n = 1usize;
    loop {
        let candidate = match (n, ext) {
            (1, Some(ext)) => format!("{stem}.{ext}"),
            (1, None) => stem.to_owned(),
            (k, Some(ext)) => format!("{stem}-{k}.{ext}"),
            (k, None) => format!("{stem}-{k}"),
        };
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

fn inline_data_uri(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        _ => return None,
    };
    let bytes = dayleaf_backend::fs::read(path).ok()?;
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(source: &str) -> String {
        let options = HtmlExportOptions {
            title: "t",
            source_dir: None,
            inline_assets: true,
            preserve_line_breaks: true,
            parse_options: ParseOptions::default(),
            alert_names: ["note", "tip", "important", "warning", "caution"],
            theme: HtmlTheme {
                bg: "",
                fg: "",
                muted: "",
                accent: "",
                border: "",
                code_bg: "",
                highlight: "",
                body_font: "",
                code_font: "",
                base_size: 16.0,
                line_height: 1.5,
                letter_spacing: 0.0,
                first_line_indent: 0,
                text_direction: "auto",
                content_width: 720.0,
                page_size_css: "A4",
            },
        };
        let html = render_html(source, "t", &options).html;
        let (_, main) = html.split_once("<main dir=\"auto\">").unwrap();
        main.split_once("</main>").unwrap().0.trim().to_owned()
    }

    #[test]
    fn notes_become_cards_on_their_own_line_and_names_in_a_sentence() {
        let cards = body("![[a/<b>]]\n![[c|d]]");
        assert_eq!(cards.matches(CARD).count(), 2, "{cards}");
        assert!(cards.contains("&lt;b&gt;</span>"), "{cards}");
        assert!(cards.contains("d</span></p>"), "{cards}");
        assert!(!cards.contains("<br") && !cards.contains("<img"), "{cards}");

        let sentence = body("see ![[c]] and more");
        assert_eq!(
            sentence,
            "<p>see <span class=\"note\">c</span> and more</p>"
        );
        assert!(body("![x](https://a.b/c.png)").contains("<img src=\"https://a.b/c.png\""));
    }

    #[test]
    fn only_the_line_of_a_finished_task_is_struck_through() {
        let tasks = body("- [x] a **b**\n  - [ ] c\n- [x] d");
        assert!(
            tasks.contains("checked><s class=\"done\">a <strong>b</strong></s>"),
            "{tasks}"
        );
        assert!(tasks.contains("disabled>c"), "{tasks}");
        assert!(tasks.contains("<s class=\"done\">d</s>"), "{tasks}");
    }
    #[test]
    fn marks_become_tags_and_comments_stay_private() {
        let plain_marks = |text| plain_marks(text, ParseOptions::default());
        assert_eq!(
            plain_marks(
                "他說**「好」**了 ==a *b*== %%my **secret**%%`==c==`\n\n```\n==d== %%e%%\n```\n"
            ),
            "他說<strong>「好」</strong>了 <mark>a <em>b</em></mark> `==c==`\n\n```\n==d== %%e%%\n```\n"
        );
        assert_eq!(
            plain_marks("| a | b |\n| - | - |\n| ==x== | %%y%% ~~z~~ |"),
            "| a | b |\n| - | - |\n| <mark>x</mark> |  <del>z</del> |"
        );
    }
}
