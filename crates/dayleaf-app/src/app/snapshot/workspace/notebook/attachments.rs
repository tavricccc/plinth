//! 工作区图片拖放与附件路径。

use super::*;

#[test]
fn dropped_images_go_to_the_library_assets_and_preserve_sources() {
    let dir = sample_folder("ws-image-drop");
    let root = dir.join("note-root");
    let sub = root.join("notes");
    std::fs::create_dir_all(&sub).unwrap();
    let note = sub.join("post.md");
    std::fs::write(&note, "# Post\n\n").unwrap();
    let internal_img = root.join("local.png");
    let external_dir = dir.join("outside");
    std::fs::create_dir_all(&external_dir).unwrap();
    let external_img = external_dir.join("cover.png");
    let png = include_bytes!("../../../../../../dayleaf-preview/testdata/red-8x8.jpg");
    std::fs::write(&internal_img, png).unwrap();
    std::fs::write(&external_img, png).unwrap();

    let mut app = blank_app(false);
    App::apply_preview_state(&mut app.editor, &app.state);
    app.open_path(&root);
    app.open_path(&note);
    paint(&mut app);

    // 设置页写明存放位置和写进笔记的链接。
    assert_eq!(
        app.image_storage_preview(),
        (
            "assets/image.webp".to_owned(),
            "![image](../assets/image.webp)".to_owned()
        )
    );

    let editor = app.layout.editor;
    let center = (editor.x + editor.w / 2.0, editor.y + editor.h / 2.0);
    app.on_mouse_move(center.0, center.1);

    // Hovering & dropping an external image embeds it into the library assets folder without deleting original.
    app.hover_file(&external_img);
    assert_eq!(app.file_hover(), Some(&crate::app::DropZone::EmbedImage));
    app.drop_file_at(&external_img, center.0, center.1);
    assert!(external_img.exists());
    assert!(root.join("assets/cover.webp").exists());
    assert!(
        app.editor
            .active()
            .unwrap()
            .text()
            .rope()
            .unwrap()
            .to_string()
            .contains("![cover](../assets/cover.webp)")
    );
    assert_eq!(app.editor.documents.len(), 1);

    // Dropping an internal workspace image references it in place without copying.
    app.run(Command::Insert("\n".into()));
    app.drop_file_at(&internal_img, center.0, center.1);
    assert!(internal_img.exists());
    assert!(!root.join("assets/local.png").exists());
    assert!(
        app.editor
            .active()
            .unwrap()
            .text()
            .rope()
            .unwrap()
            .to_string()
            .contains("![local](../local.png)")
    );
    assert_eq!(app.editor.documents.len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

/// 库外图片经确认后复制进库：已打开、没有打开的笔记都改写，原图和代码块不动，未确认的不处理。
#[test]
fn outside_images_are_copied_into_the_library_and_relinked() {
    use crate::app::workspace::local_history::list_snapshots;
    use crate::app::workspace::outside_images::scan_outside_images;
    let dir = sample_folder("ws-outside-images");
    let (root, outside) = (dir.join("vault"), dir.join("pictures"));
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("a b.png"), b"one").unwrap();
    std::fs::write(outside.join("late.png"), b"late").unwrap();
    std::fs::write(root.join("in.png"), b"in").unwrap();
    let absolute = outside.join("a b.png").to_string_lossy().replace('\\', "/");
    let closed = root.join("sub/closed.md");
    let closed_text = format!(
        "![x](<{absolute}>) ![y](../in.png) ![z](../../pictures/gone.png)\n\n```\n![x](<{absolute}>)\n```\n"
    );
    std::fs::write(&closed, &closed_text).unwrap();
    let opened = root.join("opened.md");
    std::fs::write(
        &opened,
        "<img src=\"../pictures/a%20b.png\" width=\"40\">\n",
    )
    .unwrap();

    let mut app = blank_app(false);
    app.history.local_history_root = Some(dir.join("history"));
    app.open_path(&root);
    app.open_path(&opened);
    paint(&mut app);

    let found = scan_outside_images(&root, &Default::default());
    assert_eq!(found.notes.len(), 2, "{found:?}");
    let images: std::collections::BTreeSet<_> =
        found.notes.iter().flat_map(|n| n.images.clone()).collect();
    assert_eq!(images.len(), 1);

    // 确认之后才加进来的图片不在这次处理之内。
    std::fs::write(root.join("later.md"), "![l](../pictures/late.png)\n").unwrap();
    app.copy_outside_images(images);
    paint(&mut app);

    assert_eq!(std::fs::read(root.join("assets/a b.png")).unwrap(), b"one");
    assert!(outside.join("a b.png").is_file());
    assert!(!root.join("assets/late.png").exists());
    assert_eq!(
        std::fs::read_to_string(&closed).unwrap(),
        closed_text.replacen(&absolute, "../assets/a%20b.png", 1)
    );
    assert_eq!(
        std::fs::read_to_string(&opened).unwrap(),
        "<img src=\"assets/a b.png\" width=\"40\">\n"
    );
    let kept = list_snapshots(&dir.join("history"), &closed);
    assert_eq!(std::fs::read_to_string(&kept[0].path).unwrap(), closed_text);
    let left = scan_outside_images(&root, &Default::default());
    assert_eq!(left.notes.len(), 1, "{left:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clean_unused_images_scans_markdown_html_wiki_and_unsaved_buffers_then_trashes() {
    let dir = sample_folder("ws-unused-images");
    let root = dir.join("vault");
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();

    let note = root.join("note.md");
    let open_unsaved = root.join("draft.md");
    let used_md = assets.join("used md.png");
    let used_html = assets.join("used-html.png");
    let used_wiki = assets.join("used-wiki.png");
    let used_unsaved = assets.join("used-unsaved.png");
    let used_typst = assets.join("used-typst.png");
    let unused_a = assets.join("orphan-1.png");
    let unused_b = root.join("orphan-2.jpg");

    let img_bytes = include_bytes!("../../../../../../dayleaf-preview/testdata/red-8x8.jpg");
    for p in [
        &used_md,
        &used_html,
        &used_wiki,
        &used_unsaved,
        &used_typst,
        &unused_a,
        &unused_b,
    ] {
        std::fs::write(p, img_bytes).unwrap();
    }
    std::fs::write(
        &note,
        "![md](assets/used%20md.png)\n<img src=\"assets/used-html.png\" alt=\"h\">\n![[used-wiki.png]]\n",
    )
    .unwrap();
    std::fs::write(root.join("paper.typ"), "#image(\"/assets/used-typst.png\")").unwrap();
    // On disk draft.md does NOT reference used-unsaved.png yet; only the unsaved buffer in App does.
    std::fs::write(&open_unsaved, "# Draft\n").unwrap();

    let mut app = blank_app(false);
    let trashed: std::sync::Arc<std::sync::Mutex<Vec<PathBuf>>> = Default::default();
    let _guard = TRASH_CAPTURE.lock().unwrap();
    *TRASH_CAPTURE_LOG.lock().unwrap() = Some(trashed.clone());
    app.trash = |path| {
        if let Some(log) = TRASH_CAPTURE_LOG.lock().unwrap().as_ref() {
            log.lock().unwrap().push(path.to_path_buf());
        }
        Ok(())
    };

    app.open_path(&root);
    app.open_path(&open_unsaved);
    app.run(Command::Insert(
        "![unsaved](assets/used-unsaved.png)\n".into(),
    ));

    let (_, found) = app.find_unused_images().unwrap();
    assert_eq!(found.len(), 2, "{found:?}");

    assert!(app.run_action(crate::keymap::Action::CleanUnusedImages));
    let deleted = trashed.lock().unwrap();
    assert_eq!(deleted.len(), 2, "{deleted:?}");
    let canon_deleted: std::collections::HashSet<PathBuf> = deleted
        .iter()
        .map(|p| dayleaf_config::files::canonicalize(p).unwrap_or_else(|_| p.clone()))
        .collect();
    assert!(canon_deleted.contains(&dayleaf_config::files::canonicalize(&unused_a).unwrap()));
    assert!(canon_deleted.contains(&dayleaf_config::files::canonicalize(&unused_b).unwrap()));

    *TRASH_CAPTURE_LOG.lock().unwrap() = None;
    let _ = std::fs::remove_dir_all(&dir);
}

static TRASH_CAPTURE: std::sync::Mutex<()> = std::sync::Mutex::new(());
static TRASH_CAPTURE_LOG: std::sync::Mutex<Option<std::sync::Arc<std::sync::Mutex<Vec<PathBuf>>>>> =
    std::sync::Mutex::new(None);
