//! 剪贴板 HTML 转换为 Markdown 的测试。

use super::*;
use crate::Block;

fn md(html: &str) -> String {
    from_html(html).text
}

#[test]
fn blocks_and_inline_styles_follow_the_elements() {
    let html = "<meta charset='utf-8'><!--StartFragment--><h2>安装</h2>\
        <p>先运行 <code>cargo build</code>，再看<a href=\"https://github.com/tavricccc/dayleaf/docs\">文档</a>。</p>\
        <p><strong>注意</strong>：<em>不要</em> 用 <del>旧版</del>。<br>第二行</p>\
        <blockquote><p>引用一</p><p>引用二</p></blockquote><hr>\
        <img src=\"https://a.dev/x.png\" alt=\"图\"><!--EndFragment-->";
    let out = from_html(html);
    assert!(out.rich);
    assert_eq!(
        out.text,
        "## 安装\n\n先运行 `cargo build`，再看[文档](https://github.com/tavricccc/dayleaf/docs)。\n\n\
         **注意**：*不要* 用 ~~旧版~~。\\\n第二行\n\n> 引用一\n>\n> 引用二\n\n---\n\n\
         ![图](https://a.dev/x.png)\n"
    );
}

#[test]
fn skipped_elements_and_relative_addresses() {
    // `head` 中的其他标签和脚本文字中的标签不影响后续内容。
    let html = "<head><base href=\"https://a.dev/\"><title>t</title></head>\
        <script>let s = \"<div>\";</script><h2>标题</h2>";
    assert_eq!(md(html), "## 标题\n");
    // 站内根路径 `/guide` 与危险/内嵌协议保留文字；文档相对路径的链接与图片保留目标。
    let html = "<p><a href=\"/guide\">指南</a> <a href=\"mailto:a@b.c\">信</a> \
        <a href=\"./sub/note.md\">笔记</a> <a href=\"javascript:alert(1)\">脚本</a> \
        <img src=\"assets/logo.png\" alt=\"标志\"></p>";
    assert_eq!(
        md(html),
        "指南 [信](mailto:a@b.c) [笔记](./sub/note.md) 脚本 ![标志](assets/logo.png)\n"
    );
}

#[test]
fn html_table_tsv_extracts_structured_tables_and_ignores_single_cell() {
    let html = "<table><tr><th>名称</th><th>说明</th></tr><tr><td><strong>重点</strong></td><td>甲<br>乙</td></tr></table>";
    assert_eq!(
        html_table_tsv(html).as_deref(),
        Some("名称\t说明\n**重点**\t甲<br>乙")
    );
    assert_eq!(
        html_table_tsv("<table><tr><td>唯一</td></tr></table>"),
        None
    );
    assert_eq!(html_table_tsv("<p>普通段落</p>"), None);
}

#[test]
fn pages_are_static_and_their_text_stays_text() {
    let html = "<html><head><title>t</title><style>p{}</style><meta charset=utf-8>\
        <body onload=\"alert(1)\"><h1 onclick=\"alert(2)\">Title</h1>\
        <p>H<sub>2</sub>O x<sup>2</sup> a^b^c ==d== :smile: %%e%% [[note]] ![[note]] $f$</p>\
        <iframe src=\"https://a.dev\"><p>frame</p></iframe>\
        <form action=\"https://a.dev\"><button>Send</button></form>\
        <a href=\"javascript:alert(3)\">script</a> <a href=\"data:text/html,x\">data</a> \
        <a href=\"https://a.dev\">web</a> <img src=\"https://a.dev/x.png\" onerror=\"alert(4)\" alt=\"picture\">\
        <script>document.write('<p>written</p>')</script><noscript>unscripted</noscript>";
    let (_, page) = parse_page(html, |_| false);
    let texts: Vec<_> = page
        .blocks
        .iter()
        .map(|block| match block {
            Block::Heading(_, inline) | Block::Paragraph(inline) => inline.text.clone(),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    let all = texts.join("\n");
    assert_eq!(texts[0], "Title");
    assert_eq!(
        texts[1],
        "H2O x2 a^b^c ==d== :smile: %%e%% [[note]] ![[note]] $f$"
    );
    for gone in ["frame", "alert", "written", "p{}", "unscripted"] {
        assert!(!all.contains(gone), "{gone}: {all}");
    }
    for kept in ["Send", "script", "data", "web", "picture"] {
        assert!(all.contains(kept), "{kept}: {all}");
    }
    let links: Vec<_> = page
        .links_with_ranges()
        .into_iter()
        .map(|(_, url)| url)
        .collect();
    assert_eq!(links, ["https://a.dev"]);
}

#[test]
fn the_title_heads_a_page_without_a_heading() {
    let first = |html: &str| match parse_page(html, |_| false).1.blocks.first() {
        Some(Block::Heading(1, title)) => title.text.clone(),
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(first("<title>A &amp; *B*</title><p>x</p>"), "A & *B*");
    assert_eq!(first("<TITLE lang=en>\n A \n</TITLE><h2>x</h2>"), "A");
    assert_eq!(first("<title>A</title><h1>B</h1>"), "B");
    // A script that never ends hides the rest instead of showing its source.
    let (_, page) = parse_page("<p>seen</p><script>const secret = 1;", |_| false);
    assert_eq!(page.blocks.len(), 1);
    // Title tags inside comments, scripts, styles or frames must not leak into the heading.
    assert_eq!(
        first(
            "<!-- <title>Comment</title> --><script>const t = '<title>Script</title>';</script>\
             <style>/* <title>Style</title> */</style><title>Real</title><p>body</p>"
        ),
        "Real"
    );
    let (_, page) = parse_page(
        "<script>const t = '<title>Leaked</title>';</script><p>body</p>",
        |_| false,
    );
    assert_eq!(page.blocks.len(), 1);
    assert!(matches!(&page.blocks[0], Block::Paragraph(p) if p.text == "body"));
}
