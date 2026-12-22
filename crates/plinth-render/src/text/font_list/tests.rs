//! `font_list` 的测试：已安装字族的排序与等宽判断、按宽松写法查找，以及读取字体文件的名字表。

use super::*;

#[test]
fn families_are_sorted_and_deduplicated_ignoring_how_names_are_written() {
    let family = |name: &str| FontFamily {
        imported: false,
        name: name.to_owned(),
        localized_name: None,
        aliases: Vec::new(),
        monospace: false,
        serif: false,
        system: false,
        latin: true,
        cjk: false,
        file: FontFile::first("a.ttf"),
    };
    let names: Vec<String> = sorted(vec![
        family("Zed"),
        family("apple"),
        family("Maple Mono"),
        family("MapleMono"),
    ])
    .into_iter()
    .map(|family| family.name)
    .collect();
    assert_eq!(names, ["apple", "Maple Mono", "Zed"]);
}

#[test]
fn font_family_matches_localized_aliases_and_normalized_queries() {
    let family = FontFamily {
        imported: false,
        name: "Source Han Sans SC".to_owned(),
        localized_name: Some("思源黑体".to_owned()),
        aliases: vec!["SourceHanSansSC-Regular".to_owned()],
        monospace: false,
        serif: false,
        system: false,
        latin: true,
        cjk: true,
        file: FontFile::first("SourceHanSansSC.otf"),
    };
    assert!(family.matches_query("source han"));
    assert!(family.matches_query("SourceHanSans"));
    assert!(family.matches_query("思源"));
    assert!(family.matches_query("Regular"));
    assert!(!family.matches_query("MapleMono"));
    assert!(family.matches_name("思源黑体"));
    assert!(family.matches_name("sourcehansanssc"));
}

#[test]
fn prefilters_reject_non_text_and_supplemental_fonts_before_loading() {
    use std::path::Path;

    assert!(is_rejected_catalog_name(".SF NS"));
    assert!(is_rejected_catalog_name("Apple Color Emoji"));
    assert!(is_rejected_catalog_name("Abyssinica SIL"));
    assert!(!is_rejected_catalog_name("PingFang SC"));
    assert!(!is_rejected_catalog_name("JetBrains Mono"));

    assert!(is_rejected_font_path(Path::new(
        "/System/Library/Fonts/Apple Color Emoji.ttc"
    )));
    assert!(is_rejected_font_path(Path::new(
        "/System/Library/Fonts/Supplemental/AbyssinicaSIL.ttf"
    )));
    assert!(is_rejected_font_path(Path::new(
        "/System/Library/Fonts/Supplemental/AbyssinicaSIL-Regular.ttf"
    )));
    assert!(is_rejected_font_path(Path::new(
        "/System/Library/Fonts/LastResort.otf"
    )));
    assert!(!is_rejected_font_path(Path::new(
        "/System/Library/Fonts/Menlo.ttc"
    )));
    assert!(!is_rejected_font_path(Path::new(
        "/System/Library/Fonts/Menlo-Regular.ttf"
    )));
    assert!(!is_rejected_font_path(Path::new(
        "/System/Library/Fonts/PingFangSC-Regular.ttf"
    )));
}
