//! 排版的测试：折行、标题、表格、任务列表、代码块和链接排出的项。

use super::*;
use plinth_render::Renderer;

/// 正文颜色。
const TEXT: Color = Color::hex(0x202020);
/// 语法标记的颜色：与正文不同，用于确认代码已着色。
const TOKEN: Color = Color::hex(0x0000ff);

/// 以宽 `width`（逻辑像素）、正文字号 16 排版 `markdown`，返回各顶层块排出的内容和高度。
fn lay(markdown: &str, width: f32) -> Vec<(Out, f32)> {
    let parsed = plinth_markdown::parse(markdown);
    let mut laid = Vec::new();
    draw_typeset(&(), 0.0, &plinth_theme::TypesetStyle::BUILTIN, |cx, env| {
        for block in &parsed.blocks {
            let mut out = Out::default();
            let flow = cx.block(block, 0.0, 0.0, width, env, &mut out);
            laid.push((out, flow.height));
        }
    });
    laid
}

#[test]
fn mixed_direction_spans_keep_logical_text_and_use_visual_coordinates() {
    let text = "עברית 09:30 (AB-204) פתוח";
    let out = lay(text, 500.0);
    let spans: Vec<_> = out[0]
        .0
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text {
                x,
                text,
                span: Some(span),
                ..
            } => Some((*x, text, span)),
            _ => None,
        })
        .collect();
    assert_eq!(
        spans
            .iter()
            .map(|(_, text, _)| text.as_ref())
            .collect::<String>(),
        text
    );
    let (first_x, _, first) = spans[0];
    let (latin_x, _, latin) = spans
        .iter()
        .find(|(_, text, _)| text.contains("AB-204"))
        .unwrap();
    assert!(first.rtl && !latin.rtl);
    assert!(first.x_at(0) > first.x_at(first.advances.len()));
    assert!(latin.x_at(0) < latin.x_at(latin.advances.len()));
    assert!(*latin_x < first_x);
}

#[test]
fn narrow_lines_keep_nonbreaking_spaces_and_combining_sequences_together() {
    let out = lay("9 h 30 é!", 15.0);
    let text: Vec<_> = out[0]
        .0
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text {
                text,
                span: Some(_),
                ..
            } => Some(text.as_ref()),
            _ => None,
        })
        .collect();
    assert!(text.first().is_some_and(|text| text.starts_with("9 h 3")));
    assert!(text.iter().any(|text| text.contains("é")));
}

pub(super) fn draw_typeset(
    images: &dyn ImageMetrics,
    letter_spacing: f32,
    style: &plinth_theme::TypesetStyle,
    draw: impl FnOnce(&mut Cx<'_, '_>, Env),
) {
    let mut renderer =
        Renderer::offscreen(800.0, 600.0, 1.0, Color::hex(0xffffff), None, None).unwrap();
    let toggled = HashSet::new();
    let mut memo = Memo::default();
    let image_path = |url: &str| Some(PathBuf::from(url));
    let mut draw = Some(draw);
    renderer.draw(|frame| {
        let accent = Color::hex(0x3574f0);
        let mut cx = Cx {
            style,
            frame,
            base: 16.0,
            line_height: BODY_LINE,
            paragraph_gap: PARAGRAPH_GAP,
            first_line_indent: 0.0,
            text_direction: TextDirection::Auto,
            letter_spacing,
            token: &|_| TOKEN,
            surface: Color::hex(0xffffff),
            accent,
            colors: Colors::new(TEXT, Color::hex(0x808080), accent, false),
            dark: false,
            images,
            image_path: &image_path,
            missing_image: None,
            wanted: Vec::new(),
            memo: &mut memo,
            toggled: &toggled,
            text: String::new(),
            chars: 0,
            raw: None,
            cell: None,
            preedit: false,
            line_numbers: false,
            tall: f32::INFINITY,
            horizontal_scroll: true,
            repeat: 0,
            table_widths: None,
            base_embeds: None,
            toggles: HashMap::new(),
        };
        if let Some(draw) = draw.take() {
            draw(
                &mut cx,
                Env {
                    color: TEXT,
                    depth: 0,
                    strike: false,
                    allow_first_line_indent: true,
                },
            );
        }
    });
}

/// 返回 `out` 中文字项的（基线，字号，颜色，文字）。
fn texts(out: &Out) -> Vec<(f32, f32, Color, String)> {
    out.items
        .iter()
        .filter_map(|item| match item {
            Item::Text {
                baseline,
                size,
                color,
                text,
                ..
            } => Some((*baseline, *size, *color, text.to_string())),
            _ => None,
        })
        .collect()
}

#[test]
fn emoji_sequences_are_laid_out_as_one_piece() {
    let spans = |out: &Out| -> Vec<(String, Vec<f32>)> {
        out.items
            .iter()
            .filter_map(|item| match item {
                Item::Text { text, span, .. } => {
                    Some((text.to_string(), span.as_ref()?.advances.to_vec()))
                }
                _ => None,
            })
            .collect()
    };
    let family = "👨\u{200d}👩\u{200d}👧";
    for (markdown, unit) in [
        (format!("a {family} b"), family),
        ("a 👍\u{1f3fd} b".to_owned(), "👍\u{1f3fd}"),
        ("a ⚠\u{fe0f} b".to_owned(), "⚠\u{fe0f}"),
        (format!("```\na {family} b\n```"), family),
    ] {
        let laid = lay(&markdown, 600.0);
        let found = spans(&laid[0].0);
        let (text, advances) = found.iter().find(|(text, _)| text.contains(unit)).unwrap();
        assert_eq!(advances.len(), text.chars().count(), "{markdown:?}");
        // 序列的宽度记在第一个字符上，其余字符为 0；没有 emoji 字体时各字符仍有自己的宽度，
        // 不做比较。
        let at = text[..text.find(unit).unwrap()].chars().count();
        let members = &advances[at + 1..at + unit.chars().count()];
        if members.iter().all(|&w| w == 0.0) {
            assert!(advances[at] > 0.0, "{markdown:?}");
        }
    }
    // 很窄时在序列前后折行，序列中间不折：每一行的文字要么含整个序列，要么不含其中的字符。
    let laid = lay(&format!("word {family} word {family} word"), 40.0);
    for (_, _, _, text) in texts(&laid[0].0) {
        let inside = text.chars().filter(|c| family.contains(*c)).count();
        assert!(inside % family.chars().count() == 0, "{text:?}");
    }
}

fn ready_image(width: u32, height: u32) -> ImageStatus {
    ImageStatus::Ready {
        width,
        height,
        density: 1,
    }
}

#[test]
fn large_image_table_can_patch_an_edited_text_cell() {
    let mut markdown =
        "| Note | Image |\n|---|---|\n| A much wider note | ![icon](icon.png) |\n".to_owned();
    markdown.push_str(&"| old | |\n".repeat(100));
    let parsed = plinth_markdown::parse(&markdown);
    let block = &parsed.blocks[0];
    let images = HashMap::from([(PathBuf::from("icon.png"), ready_image(32, 32))]);
    let word_start = markdown.find("| old |").unwrap() + 2;
    let original_len = markdown.len();
    let original = Raw::new(
        Arc::from(markdown.as_str()),
        0..original_len,
        original_len,
        word_start + 2,
        false,
        None,
    );
    markdown.replace_range(word_start..word_start + 3, "new");
    let reparsed = plinth_markdown::parse(&markdown);
    let changed_image = markdown.replacen("icon.png", "mark.png", 1);
    let reparsed_image = plinth_markdown::parse(&changed_image);
    let edited = Raw::new(
        markdown.into(),
        0..original_len,
        original_len,
        word_start + 2,
        false,
        None,
    );
    draw_typeset(
        &images,
        0.0,
        &plinth_theme::TypesetStyle::BUILTIN,
        |cx, env| {
            let mut laid = cx.layout_block(block, 340.0, env, Some(&original));
            assert!(cx.patch_block(&mut laid, block, true, 340.0, env, Some(&edited)));
            assert!(laid.text.contains("new"));
            assert!(cx.patch_block(
                &mut laid,
                &reparsed.blocks[0],
                false,
                340.0,
                env,
                Some(&edited),
            ));
            let changed_image = Raw::new(
                changed_image.into(),
                0..original_len,
                original_len,
                word_start + 2,
                false,
                None,
            );
            assert!(!cx.patch_block(
                &mut laid,
                &reparsed_image.blocks[0],
                false,
                340.0,
                env,
                Some(&changed_image),
            ));
        },
    );
}

#[test]
fn yaml_frontmatter_does_not_panic_across_font_sizes_and_widths() {
    let markdown = concat!(
        "---\n",
        "title: Note\n",
        "meta:\n",
        "  author: Alice\n",
        "  draft: true\n",
        "items:\n",
        "  - name: a\n",
        "    count: 1\n",
        "---\n\n",
        "Body paragraph.\n",
    );
    let parsed = plinth_markdown::parse(markdown);
    for base in [10.0_f32, 12.0, 14.0, 16.0, 24.0, 36.0] {
        let style = plinth_theme::TypesetStyle {
            font_size: Some(base),
            ..Default::default()
        };
        for width in [260.0_f32, 640.0, 1280.0] {
            let mut total_h = 0.0_f32;
            draw_typeset(&(), 0.0, &style, |cx, env| {
                for block in &parsed.blocks {
                    let mut out = Out::default();
                    let flow = cx.block(block, 0.0, total_h, width, env, &mut out);
                    total_h += flow.height;
                }
            });
            assert!(
                total_h > 0.0,
                "expected positive height for base={base}, width={width}"
            );
        }
    }
}

#[test]
fn heading_top_margins_graduate_by_level_and_respect_theme_override() {
    let base = 16.0;
    let gap = 0.75;
    let defaults = [
        (1, 2.0_f32),
        (2, 1.75),
        (3, 1.5),
        (4, 1.25),
        (5, 1.25),
        (6, 1.25),
    ];
    for (level, mult) in defaults {
        let block = Block::Heading(level, Inline::default());
        let (top, bottom) = margins_with(&block, base, gap, false);
        assert!((top - base * mult).abs() < 0.01, "level={level}");
        assert!((bottom - base * gap).abs() < 0.01, "level={level}");
    }

    let mut custom = plinth_theme::TypesetStyle::BUILTIN;
    custom.headings[0].margin_top = Some(2.6);
    let h1 = Block::Heading(1, Inline::default());
    let (top, _) = themed_margins(&h1, base, gap, false, &custom);
    assert!((top - base * 2.6).abs() < 0.01);
}

#[test]
fn first_line_indent_applies_only_to_top_level_prose_paragraphs() {
    let markdown = concat!(
        "# 标题文本\n\n",
        "第一行正文内容应当缩进两个字符宽度并在折行后回到左边界。\n\n",
        "> 引用段落不应当首行缩进。\n\n",
        "- 列表段落不应当首行缩进。\n\n",
        "| 列一 | 列二 |\n| --- | --- |\n| 单元格 | 内容 |\n\n",
        "```rust\nlet code = 1;\n```\n\n",
        "$$\na + b\n$$\n\n",
        "![图片](pic.png)\n\n",
        "脚注正文引用[^1]\n\n",
        "[^1]: 脚注说明段落不应当缩进。\n",
    );
    let parsed = plinth_markdown::parse(markdown);
    let mut images = HashMap::new();
    images.insert(
        PathBuf::from("pic.png"),
        ImageStatus::Ready {
            width: 120,
            height: 60,
            density: 1,
        },
    );
    let mut para_text_xs = Vec::new();
    let mut non_para_xs = Vec::new();
    draw_typeset(
        &images,
        0.0,
        &plinth_theme::TypesetStyle::BUILTIN,
        |cx, env| {
            cx.first_line_indent = 2.0;
            let base_indent = cx.base * 2.0;
            for (idx, block) in parsed.blocks.iter().enumerate() {
                let mut out = Out::default();
                let _ = cx.block(block, 0.0, 0.0, 220.0, env, &mut out);
                let xs: Vec<f32> = out
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Text { x, text, .. } if !text.is_empty() => Some(*x),
                        _ => None,
                    })
                    .collect();
                match block {
                    Block::Paragraph(inline) if !inline.text.contains('\u{FFFC}') => {
                        para_text_xs.push((idx, xs));
                    }
                    _ => non_para_xs.push((idx, xs)),
                }
            }
            let live_line = "实时编辑正文段落首行也应当保持缩进并在折行后对齐左边。";
            let live_doc = plinth_markdown::parse(live_line);
            let live_raw = Raw::new(
                Arc::from(live_line),
                0..live_line.len(),
                live_line.len(),
                0,
                true,
                None,
            );
            let laid_live = cx.layout_block(&live_doc.blocks[0], 220.0, env, Some(&live_raw));
            let live_xs: Vec<f32> = laid_live
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::Text { x, text, .. } if !text.is_empty() => Some(*x),
                    _ => None,
                })
                .collect();
            assert!(live_xs.len() >= 2, "{live_xs:?}");
            assert!((live_xs[0] - base_indent).abs() < 0.01, "{live_xs:?}");
            assert!(live_xs[1].abs() < 0.01, "{live_xs:?}");
        },
    );

    assert_eq!(para_text_xs.len(), 2, "{para_text_xs:?}");
    let first_para_xs = &para_text_xs[0].1;
    assert!(first_para_xs.len() >= 2, "{first_para_xs:?}");
    assert!((first_para_xs[0] - 32.0).abs() < 0.01, "{first_para_xs:?}");
    assert!(first_para_xs[1].abs() < 0.01, "{first_para_xs:?}");
    assert!((para_text_xs[1].1[0] - 32.0).abs() < 0.01);

    for (idx, xs) in non_para_xs {
        if let Some(&min_x) = xs.first() {
            assert!(
                (min_x - 32.0).abs() > 1.0,
                "block {idx} unexpectedly indented to 32px: {xs:?}"
            );
        }
    }
}

#[test]
fn text_direction_rtl_and_ltr_control_alignment_indent_and_block_mirroring() {
    let md = concat!(
        "# Heading\n\n",
        "Latin text inside RTL document.\n\n",
        "> Quoted text.\n\n",
        "- Bullet item\n\n",
        "Separator paragraph.\n\n",
        "- [x] Task item\n",
    );
    let parsed = plinth_markdown::parse(md);
    let images = HashMap::new();
    let width = 480.0_f32;
    draw_typeset(
        &images,
        0.0,
        &plinth_theme::TypesetStyle::BUILTIN,
        |cx, env| {
            cx.text_direction = TextDirection::Rtl;
            cx.first_line_indent = 0.0;

            let first_text_x = |out: &Out| {
                out.items
                    .iter()
                    .find_map(|i| match i {
                        Item::Text { x, text, .. } if text.contains("Latin") => Some(*x),
                        _ => None,
                    })
                    .unwrap()
            };

            let mut p_plain = Out::default();
            let _ = cx.block(&parsed.blocks[1], 0.0, 0.0, width, env, &mut p_plain);
            let p_x_plain = first_text_x(&p_plain);

            cx.first_line_indent = 2.0;
            let mut p_out = Out::default();
            let _ = cx.block(&parsed.blocks[1], 0.0, 0.0, width, env, &mut p_out);
            let p_x_indented = first_text_x(&p_out);

            assert!(
                p_x_plain > 100.0,
                "RTL paragraph should align near right edge: p_x_plain={p_x_plain}"
            );
            assert!(
                ((p_x_plain - p_x_indented) - cx.base * 2.0).abs() < 1.0,
                "RTL first-line indent should shift 2em left from right edge: plain={p_x_plain}, indented={p_x_indented}, base={}",
                cx.base
            );
            assert!(
                p_x_indented > 0.0 && p_x_indented < width - cx.base * 2.0,
                "RTL indented paragraph should stay in bounds: p_x_indented={p_x_indented}"
            );

            let mut q_out = Out::default();
            let _ = cx.block(&parsed.blocks[2], 0.0, 0.0, width, env, &mut q_out);
            let q_bar_x = q_out
                .items
                .iter()
                .find_map(|i| match i {
                    Item::Fill { rect, .. } if rect.w <= 10.0 => Some(rect.x + rect.w),
                    _ => None,
                })
                .unwrap();
            assert!(
                (q_bar_x - width).abs() < 0.5,
                "RTL quote bar should sit on right edge: q_bar_x={q_bar_x}"
            );

            let mut l_out = Out::default();
            let _ = cx.block(&parsed.blocks[3], 0.0, 0.0, width, env, &mut l_out);
            let bullet_x = l_out
                .items
                .iter()
                .find_map(|i| match i {
                    Item::Fill { rect, .. } => Some(rect.x),
                    _ => None,
                })
                .unwrap();
            assert!(
                bullet_x > width - cx.base * 2.0,
                "RTL list bullet should mirror into right gutter: bullet_x={bullet_x}"
            );

            let mut t_out = Out::default();
            let _ = cx.block(&parsed.blocks[5], 0.0, 0.0, width, env, &mut t_out);
            let check_x = t_out
                .items
                .iter()
                .find_map(|i| match i {
                    Item::Check { rect, .. } => Some(rect.x),
                    _ => None,
                })
                .unwrap();
            assert!(
                check_x > width - cx.base * 2.0,
                "RTL task checkbox should mirror into right gutter: check_x={check_x}"
            );

            // Forced LTR overrides Arabic-leading paragraph to align on the left edge.
            cx.text_direction = TextDirection::Ltr;
            cx.first_line_indent = 0.0;
            let arabic = plinth_markdown::parse("مرحبا بالعالم");
            let mut ar_out = Out::default();
            let _ = cx.block(&arabic.blocks[0], 0.0, 0.0, width, env, &mut ar_out);
            let ar_x = ar_out
                .items
                .iter()
                .find_map(|i| match i {
                    Item::Text { x, text, .. } if !text.is_empty() => Some(*x),
                    _ => None,
                })
                .unwrap();
            assert!(
                ar_x < 1.0,
                "LTR override should keep Arabic-leading text left-aligned: ar_x={ar_x}"
            );
        },
    );
}

#[test]
fn superscript_and_subscript_render_smaller_with_shifted_baselines() {
    let out = lay("x^2^ and H~2~O", 400.0);
    let runs: Vec<(String, f32, f32)> = out[0]
        .0
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text {
                text,
                size,
                baseline,
                ..
            } => Some((text.to_string(), *size, *baseline)),
            _ => None,
        })
        .collect();
    let (_, body_size, body_base) = runs.iter().find(|(t, _, _)| t == "x").unwrap();
    let (_, sup_size, sup_base) = runs
        .iter()
        .find(|(t, _, b)| t == "2" && *b < *body_base)
        .expect("expected raised superscript run");
    let (_, sub_size, sub_base) = runs
        .iter()
        .find(|(t, _, b)| t == "2" && *b > *body_base)
        .expect("expected lowered subscript run");
    assert!(*sup_size < *body_size);
    assert!(*sub_size < *body_size);
    assert!(*sup_base < *body_base);
    assert!(*sub_base > *body_base);
}

#[test]
fn cjk_closing_punctuation_after_inline_code_never_starts_wrapped_line() {
    for punct in ["。", "，", "、", "」", "』", "）", "！", "？"] {
        let md = format!("这是一段用于测试折行禁则的中文前缀`inline_code`{punct}后续文本");
        for width in (90..=260).step_by(5) {
            let out = lay(&md, width as f32);
            let mut lines: Vec<(f32, String)> = Vec::new();
            for item in &out[0].0.items {
                if let Item::Text { baseline, text, .. } = item {
                    if let Some(last) = lines.last_mut()
                        && (last.0 - *baseline).abs() < 1.0
                    {
                        last.1.push_str(text);
                    } else {
                        lines.push((*baseline, text.to_string()));
                    }
                }
            }
            for (idx, (_, line)) in lines.iter().enumerate().skip(1) {
                assert!(
                    !line.starts_with(punct),
                    "punct {punct} stranded at start of line {idx} (width={width}): {lines:?}"
                );
            }
        }
    }
}

#[test]
fn mermaid_preview_matrix_renders_all_examples() {
    let mut n = 0;
    for text in [
        include_str!("../../../testdata/markdown/mermaid-all-diagrams.md"),
        include_str!("../../../testdata/markdown/mermaid-variants.md"),
    ] {
        // A Windows checkout may have CRLF line endings.
        let text = text.replace("\r\n", "\n");
        for block in text.split("```mermaid\n").skip(1) {
            let src = block.split_once("```").unwrap().0;
            let laid = lay(&format!("```mermaid\n{src}```\n"), 720.);
            let (out, h) = &laid[0];
            assert!(
                h.is_finite()
                    && *h > 0.
                    && out
                        .items
                        .iter()
                        .any(|item| matches!(item, Item::Code { diagram: true, .. })),
                "{src}"
            );
            n += 1;
        }
    }
    assert_eq!(n, 51);
}

#[test]
fn mermaid_edges_to_subgraphs_never_produce_duplicate_nodes() {
    let source = "```mermaid\nflowchart LR\nStart --> Cache\nsubgraph Cache[缓存]\ndirection TB\nA --> B\nend\nB --> End\n```\n";
    let laid = lay(source, 800.);
    let labels = laid[0]
        .0
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text {
                text, x, baseline, ..
            } => Some((text.as_ref(), (*x, *baseline))),
            _ => None,
        })
        .collect::<std::collections::HashMap<_, _>>();
    assert!(!labels.contains_key("Cache"));
    assert!(
        labels["Start"].0 < labels["A"].0
            && labels["A"].1 < labels["B"].1
            && labels["B"].0 < labels["End"].0
    );
}

#[test]
fn unsupported_mermaid_preserves_the_editable_and_copyable_source() {
    for code in [
        "C4Context\nPerson(p, \"作者\")\nRel(p, missing, \"保存\")",
        "C4Container\nContainer(app, \"App\")",
        "journey\n  title Example",
    ] {
        let source = format!("```mermaid\n{code}\n```");
        let parsed = plinth_markdown::parse(&source);
        let leaf = parsed.leaves.iter().find(|l| !l.prose).unwrap();
        let raw = Raw::new(
            source.clone().into(),
            leaf.range.clone(),
            leaf.range.end,
            source.find(code).unwrap(),
            false,
            None,
        );
        draw_typeset(&(), 0., &plinth_theme::TypesetStyle::BUILTIN, |cx, env| {
            for active in [None, Some(&raw)] {
                let laid = cx.layout_block_with_options(
                    &parsed.blocks[0],
                    640.,
                    env,
                    active,
                    BlockLayoutOptions::default(),
                );
                if active.is_some() {
                    assert_eq!(laid.text().trim_end_matches('\n'), code);
                } else {
                    let copy = laid.items.iter().find_map(|item| match item {
                        Item::Code {
                            text,
                            diagram: false,
                            ..
                        } => Some(text.as_ref()),
                        _ => None,
                    });
                    assert_eq!(copy, Some(code));
                    assert_eq!(laid.text().trim_end_matches('\n'), code);
                }
            }
        });
    }
}
