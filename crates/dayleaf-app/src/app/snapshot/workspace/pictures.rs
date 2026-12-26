//! 图片文件的预览：后台解码、磁盘上替换后重新解码、损坏时说明原因。

use super::*;

#[test]
fn images_open_as_previews_decoded_in_the_background() {
    let dir = sample_folder("image-preview");
    let path = dir.join("red.jpg");
    std::fs::write(
        &path,
        include_bytes!("../../../../../dayleaf-preview/testdata/red-8x8.jpg"),
    )
    .unwrap();
    let mut app = app_with(&path, false);
    // 文档先打开，图片在后台解码（小图在返回前可能已完成解码）。
    assert!(matches!(
        app.editor.active().unwrap().picture,
        Some(dayleaf_editor::PictureState::Loading | dayleaf_editor::PictureState::Ready(_))
    ));
    app.wait_for_images();
    paint(&mut app);

    let doc = app.editor.active().unwrap();
    let picture = doc.picture().expect("打开成图片预览");
    assert_eq!((picture.width, picture.height), (8, 8));
    // 图片没有文本，不能编辑，也不能查找。
    assert!(doc.readonly);
    app.run_action(crate::keymap::Action::Find);
    assert!(!app.bars.find.open);
    // 小图按原大小显示，占 8 个逻辑像素；显示大小不小于解码后的像素，直接绘制，不另存位图。
    let (picture, area) = app.shown_picture().unwrap();
    let rect = app.preview.picture_view.rect(picture, area).unwrap();
    assert_eq!((rect.w, rect.h), (8.0, 8.0));
    assert!(app.preview.picture_cache.is_none());

    // 其他程序替换了图片文件：重新解码。
    std::fs::write(&path, image_bytes_16()).unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(later)
        .unwrap();
    let root = app.editor.root().unwrap().to_path_buf();
    app.apply_changes(dayleaf_editor::Changes {
        paths: vec![root.join("red.jpg")],
        rescan: false,
    });
    app.wait_for_images();
    let picture = app.editor.active().unwrap().picture().unwrap();
    assert_eq!((picture.width, picture.height), (16, 4));

    // 损坏的图片：显示原因，可以重试。
    std::fs::write(dir.join("broken.png"), b"\x89PNG\r\n\x1a\nbroken").unwrap();
    app.open_path(&dir.join("broken.png"));
    app.wait_for_images();
    let doc = app.editor.active().unwrap();
    assert!(doc.picture.is_none());
    assert!(matches!(
        &doc.unsupported,
        Some(dayleaf_editor::Unsupported::Unreadable(r)) if r.contains("无法解码")
    ));

    // 切换到其他文档：缩放后的缓存图不保留。
    app.new_file();
    paint(&mut app);
    assert!(app.preview.picture_cache.is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

/// 返回一张 16×4 像素的全白 PNG 的字节。
fn image_bytes_16() -> Vec<u8> {
    // 手写最小的 PNG：IHDR、一个 IDAT 块（deflate 存储块，不压缩）、IEND。
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let crc = crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }
    let (w, h) = (16u32, 4u32);
    let mut raw = Vec::new();
    for _ in 0..h {
        raw.push(0);
        raw.extend(std::iter::repeat_n(255u8, (w * 3) as usize));
    }
    let mut z = vec![0x78, 0x01, 0x01];
    z.extend_from_slice(&(raw.len() as u16).to_le_bytes());
    z.extend_from_slice(&(!(raw.len() as u16)).to_le_bytes());
    z.extend_from_slice(&raw);
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    // IHDR 的后五个字节：位深 8、颜色类型 2（RGB）、压缩方法 0、滤波方法 0、不隔行扫描（0）。
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
