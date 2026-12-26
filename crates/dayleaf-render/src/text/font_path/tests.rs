//! 字体名解析的测试：路径与名字的检查、CoreText 查询，以及系统保留名的处理。

use super::*;
use crate::text::font_list::{FontError, FontSpec};

#[test]
fn family_file_names_prefer_regular_to_alphabetically_earlier_weights() {
    let files: Vec<_> = [
        "NotoSans-Black",
        "NotoSans-Bold",
        "NotoSans-Italic",
        "NotoSans-Regular",
    ]
    .map(|name| (normalize(name), PathBuf::from(format!("{name}.ttf"))))
    .into();
    for (name, expected) in [
        ("Noto Sans", "NotoSans-Regular.ttf"),
        ("Noto Sans Regular", "NotoSans-Regular.ttf"),
        ("Noto Sans Bold", "NotoSans-Bold.ttf"),
        ("Noto Sans Italic", "NotoSans-Italic.ttf"),
    ] {
        assert_eq!(
            matching_file_name(name, &files),
            Some(&PathBuf::from(expected))
        );
    }
    assert_eq!(matching_file_name("", &files), None);
    assert_eq!(matching_file_name("unknown", &files), None);

    let files = [
        (normalize("NotoSans-Bold"), PathBuf::from("bold.ttf")),
        (
            normalize("NotoSans[wdth,wght]"),
            PathBuf::from("variable.ttf"),
        ),
    ];
    assert_eq!(
        matching_file_name("Noto Sans", &files),
        Some(&PathBuf::from("variable.ttf"))
    );
}

#[test]
fn check_tells_a_missing_font_from_one_that_cannot_be_drawn() {
    use crate::text::font::tests::bare_font;

    let dir = std::env::temp_dir().join(format!("dayleaf-font-check-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let hvgl = dir.join("hvgl.ttf");
    std::fs::write(&hvgl, bare_font(&[b"cmap", b"hmtx", b"hvgl"])).unwrap();
    let glyf = dir.join("glyf.ttf");
    std::fs::write(&glyf, bare_font(&[b"cmap", b"glyf"])).unwrap();

    assert_eq!(FontSpec::Path(glyf).check(), Ok(()));
    assert_eq!(FontSpec::Path(hvgl).check(), Err(FontError::Unsupported));
    assert_eq!(
        FontSpec::Path(dir.join("missing.ttf")).check(),
        Err(FontError::NotFound)
    );
    assert_eq!(
        FontSpec::Name("dayleaf 不存在的字体 42".into()).check(),
        Err(FontError::NotFound)
    );

    let _ = std::fs::remove_dir_all(&dir);
}
