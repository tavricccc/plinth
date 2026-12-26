//! Cards of notes that are written into another note as `![[name]]`.
use super::*;
use dayleaf_preview::note_links::WIKI_TARGET;
use dayleaf_typeset::NOTE_EMBED_OPEN;

fn center(r: Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// Waits until the library was read again, and draws.
fn indexed(app: &mut App) {
    for _ in 0..500 {
        app.poll_note_links();
        settle(app);
        if app.note_links.index.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    settle(app);
}

/// Middle and target of every card that can be clicked.
fn cards(app: &App) -> Vec<((f32, f32), String)> {
    (app.hits.markdown_links.iter())
        .filter_map(|(r, url)| Some((center(*r), url.strip_prefix(NOTE_EMBED_OPEN)?.to_owned())))
        .collect()
}

#[test]
fn embedded_notes_are_cards_that_open_and_links_stay_links() {
    let dir = dayleaf_editor::canonical_path(&sample_folder("md-embedded-notes"));
    std::fs::create_dir_all(dir.join("專案")).unwrap();
    let target = dir.join("專案/會議紀錄.md");
    std::fs::write(&target, "# 決議\n\n![[首頁]]\n").unwrap();
    for file in ["同名.md", "專案/同名.md"] {
        std::fs::write(dir.join(file), "# 同名").unwrap();
    }
    let text = "[[會議紀錄]] 與 [一般連結](專案/會議紀錄.md)\n\n![[會議紀錄]]\n\n\
        句中 ![[專案/會議紀錄.md#決議|別名]] 繼續。\n\n![[同名]]\n\n![[不存在]]\n\n![[圖.png]]\n";
    let path = dir.join("首頁.md");
    std::fs::write(&path, text).unwrap();
    for dark in [false, true] {
        let mut app = app_with(&dir, dark);
        app.open_path(&path);
        paint(&mut app);
        app.set_preview_mode(PreviewMode::Preview);
        indexed(&mut app);

        let found = cards(&app);
        let targets: Vec<_> = found.iter().map(|(_, target)| target.as_str()).collect();
        assert_eq!(targets, ["會議紀錄", "專案/會議紀錄.md#決議", "同名"]);
        let links = &app.hits.markdown_links;
        assert!(links.iter().any(|(_, url)| url.starts_with(WIKI_TARGET)));
        assert!(app.hits.markdown_images.is_empty());
        let shown = app.preview.markdown.full_text().unwrap();
        assert!(shown.contains("圖.png"), "{shown:?}");
        shoot(
            &mut app,
            if dark {
                "note-embeds-dark"
            } else {
                "note-embeds"
            },
        );

        // Of several notes with the name, one is picked.
        super::click(&mut app, found[2].0);
        assert!(app.overlays.picker.open);
        assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&path));
        app.overlays.picker.open = false;
        settle(&mut app);
        super::click(&mut app, found[0].0);
        settle(&mut app);
        assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&target));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
