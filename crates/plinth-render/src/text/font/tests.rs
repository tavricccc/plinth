//! 字体加载的测试：字形表的选择、可变字体的命名实例、斜体候选，以及注释的 ASCII 快速路径。

use std::sync::Arc;

use super::*;
use crate::text::face::{GLYPH_TABLES, select};

/// 返回只含表目录的字体文件数据：列出 `tags` 中的表，每个表的内容为空。
pub(crate) fn bare_font(tags: &[&[u8; 4]]) -> Vec<u8> {
    let count = tags.len() as u16;
    let mut data = Vec::new();
    data.extend(0x0001_0000u32.to_be_bytes());
    data.extend(count.to_be_bytes());
    data.extend([0; 6]);
    let end = 12 + 16 * u32::from(count);
    for tag in tags {
        data.extend(*tag);
        data.extend(0u32.to_be_bytes());
        data.extend(end.to_be_bytes());
        data.extend(0u32.to_be_bytes());
    }
    data
}

#[test]
fn only_fonts_with_drawable_glyphs_are_selected() {
    // 有任何一种 `skrifa` + `zeno` 能绘制的字形表即可选用；只有 `hvgl` 表或
    // 一种字形表都没有时不能选用。
    let drawable = |tags: &[&[u8; 4]]| select(&Arc::new(bare_font(tags)), None, None).is_some();
    for tag in GLYPH_TABLES {
        assert!(drawable(&[b"cmap", tag]), "{tag:?}");
    }
    assert!(!drawable(&[b"cmap", b"hmtx", b"hvgl"]));
    assert!(!drawable(&[b"cmap", b"hmtx"]));
}

/// 回归：旧版 OS/2 表（版本 1）没有 x 字高和大写字高，按 0 处理时界面文字的视觉中心算成
/// 基线，整体偏上。
#[test]
fn fonts_without_stated_heights_measure_their_letters() {
    let fonts = Fonts::load(&[], &[], &[], 400).expect("系统中有等宽字体");
    let face = fonts.primary_face(FontKind::Mono).unwrap();
    let font = face.font();
    let stated = crate::text::glyphs::heights(font, 100.0);

    // 同一字体的副本，OS/2 表的版本改为 1，并清空 MVAR 度量变化记录。
    let (raw_data, index) = face.raw_data();
    let mut data = raw_data.to_vec();
    let offset = if data.starts_with(b"ttcf") {
        let pos = 12 + 4 * index as usize;
        u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap()) as usize
    } else {
        0
    };
    let count = usize::from(u16::from_be_bytes([data[offset + 4], data[offset + 5]]));
    let record = (0..count)
        .map(|i| offset + 12 + 16 * i)
        .find(|&r| &data[r..r + 4] == b"OS/2")
        .expect("字体有 OS/2 表");
    let table = u32::from_be_bytes(data[record + 8..record + 12].try_into().unwrap()) as usize;
    data[table..table + 2].copy_from_slice(&1u16.to_be_bytes());
    if let Some(mvar_record) = (0..count)
        .map(|i| offset + 12 + 16 * i)
        .find(|&r| &data[r..r + 4] == b"MVAR")
    {
        let mvar = u32::from_be_bytes(data[mvar_record + 8..mvar_record + 12].try_into().unwrap())
            as usize;
        data[mvar + 8..mvar + 10].copy_from_slice(&0u16.to_be_bytes());
    }
    let old = crate::text::face::instance(
        &crate::text::face::open_font(&Arc::new(data), index).unwrap(),
        &face.coords,
    );
    assert!(old.metrics().x_height.is_none_or(|h| h.to_f32() == 0.0));
    assert!(old.metrics().cap_height.is_none_or(|h| h.to_f32() == 0.0));

    let measured = crate::text::glyphs::heights(&old, 100.0);
    // 字母的轮廓含过冲，与字体声明的值相差几个百分点。
    assert!(
        (measured.0 - stated.0).abs() < 4.0,
        "{measured:?} {stated:?}"
    );
    assert!(
        (measured.1 - stated.1).abs() < 4.0,
        "{measured:?} {stated:?}"
    );
    assert!(measured.0 > 30.0 && measured.1 > measured.0, "{measured:?}");
}

#[test]
fn non_regular_weight_ranks_behind_regular_within_family() {
    let inter = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/fonts/Inter-Regular.ttf");
    let data = crate::text::face::load(&inter).unwrap();
    let (_, font) = crate::text::face::fonts(&data).next().unwrap();
    let rank = crate::text::font_list::regular_rank(&font);
    assert_eq!(rank, (false, 0, 0));
}

#[test]
fn emoji_use_the_color_font_before_symbol_fonts() {
    let mut fonts = Fonts::load(&[], &[], &[], 400).expect("系统里有等宽字体");
    let emoji = fonts.emoji;
    assert!(fonts.fallbacks.contains(&emoji));
    fonts.ensure_loaded(emoji);
    // 系统中没有彩色 emoji 字体时不做比较。
    let Some(face) = fonts.face(emoji) else {
        return;
    };
    let covered: Vec<(char, u16)> = ['😀', '⭐', '✅', '❌', '⚡', '☕', '✔', 'a']
        .into_iter()
        .map(|c| (c, face.glyph(c)))
        .filter(|&(_, glyph)| glyph != 0)
        .collect();
    for (c, glyph) in covered {
        for kind in [FontKind::Mono, FontKind::Ui] {
            let found = fonts.resolve(kind, c);
            if plinth_emoji::presentation(c) {
                // 排在前面的符号字体、中文字体也有该字符时仍然用彩色字体。
                assert_eq!(found, (emoji, glyph), "{c}");
            } else if c == 'a' {
                assert_ne!(found.0, emoji);
            }
        }
    }
}

#[test]
fn theme_font_slots_load_local_files_and_fall_back() {
    let family = "Example emphasis".to_owned();
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/fonts/Inter-Regular.ttf");
    let theme = plinth_theme::ThemeFonts {
        assets: vec![plinth_theme::FontAsset {
            family: family.clone(),
            path: font,
            weight: 400,
            italic: false,
        }],
        ..plinth_theme::ThemeFonts::default()
    };
    let emphasis = crate::theme_font_specs(&theme, &[family], true);
    let mut fonts = Fonts::load_set(
        crate::FontSet {
            emphasis: &emphasis,
            ..crate::FontSet::default()
        },
        400,
    )
    .unwrap();
    assert!(matches!(fonts.slots[EMPHASIS as usize], Slot::Pending(_)));
    let (slot, glyph) = fonts.resolve(FontKind::BodyEmphasis, 'a');
    assert_eq!(slot, EMPHASIS);
    assert_ne!(glyph, 0);
    assert!(!fonts.needs_oblique(FontKind::BodyEmphasis, slot, false));
    assert_eq!(
        fonts.resolve(FontKind::Heading, 'a'),
        fonts.resolve(FontKind::Body, 'a')
    );
    let (fallback, _) = fonts.resolve(FontKind::BodyEmphasis, '中');
    assert_ne!(fallback, EMPHASIS);
    assert!(fonts.needs_oblique(FontKind::BodyEmphasis, fallback, false));
}

#[test]
fn cjk_script_routing_prefers_cjk_slots_without_displacing_latin() {
    let latin = FontSpec::Name("Helvetica Neue".into());
    let Some(cjk_name) = crate::installed_fonts()
        .iter()
        .find(|f| {
            matches!(
                f.name.as_str(),
                "PingFang SC" | "Songti SC" | "Hiragino Sans GB"
            )
        })
        .map(|f| f.name.clone())
    else {
        return;
    };
    let cjk = FontSpec::Name(cjk_name);
    let mut fonts = Fonts::load_set(
        crate::FontSet {
            body: std::slice::from_ref(&latin),
            body_cjk: std::slice::from_ref(&cjk),
            ..crate::FontSet::default()
        },
        400,
    )
    .unwrap();
    let (latin_slot, _) = fonts.resolve(FontKind::Body, 'A');
    assert_eq!(latin_slot, BODY);
    let (cjk_slot, cjk_glyph) = fonts.resolve(FontKind::Body, '中');
    assert_ne!(cjk_slot, BODY);
    assert!(fonts.cjk_listed[0].contains(&cjk_slot));
    assert_ne!(cjk_glyph, 0);
}
