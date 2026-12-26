//! Typst documents: the text beside its pages, messages, and the ways between both.

use super::*;
use crate::app::Hover;

/// A small document with what most documents have.
const SAMPLE: &str = r#"#set page(paper: "a5")
#set text(lang: "zh", region: "TW")
#set heading(numbering: "1.")

= 山上的一天 <day>

清晨出發，沿著溪谷往上走。*陽光*照進樹林，空氣裡有 _泥土_ 的味道。詳情見 #link("https://typst.app")[官方網站]。

== 路線

- 登山口到瀑布：2.4 km
- 瀑布到山頂：3.1 km

平均速度為 $ v = (Delta s) / (Delta t) = 5.5 / 2.5 = 2.2 "km/h". $

#figure(
  table(columns: 3, [地點], [高度], [時間], [登山口], [420 m], [06:30], [山頂], [1280 m], [09:00]),
  caption: [行程],
)

== 筆記

```rust
fn main() { println!("到了"); }
```

回到 @day 的開頭。
"#;

fn open(name: &str, text: &str, dark: bool) -> (App, PathBuf) {
    let dir = sample_folder(name);
    let path = dir.join("旅行.typ");
    std::fs::write(&path, text).unwrap();
    let mut app = open_file(&path, dark);
    settle(&mut app);
    (app, path)
}

/// Opens `path` in its folder, with the views a user finds after the first start.
fn open_file(path: &Path, dark: bool) -> App {
    let mut app = app_with(path.parent().unwrap(), dark);
    App::apply_preview_state(&mut app.editor, &app.state);
    app.panels.sidebar.legacy_chrome = false;
    app.config.ui_animations = Some(false);
    app.open_path(path);
    app
}

/// Draws until the thread has nothing left to do.
fn settle(app: &mut App) {
    for _ in 0..6 {
        paint(app);
        app.wait_for_pdf();
    }
    paint(app);
}

fn pages(app: &App) -> usize {
    match &app.preview.pdf.pages {
        Some(Ok(pages)) => pages.len(),
        _ => 0,
    }
}

fn caret_to(app: &mut App, needle: &str) {
    let text = app
        .editor
        .active()
        .unwrap()
        .text()
        .rope()
        .unwrap()
        .to_string();
    let byte = text.find(needle).unwrap();
    let at = text[..byte].chars().count();
    app.select(at, at);
}

/// The pages stand beside the text and follow it; the choice of the view is remembered.
#[test]
fn a_typst_document_opens_with_its_pages_beside_it() {
    let (mut app, path) = open("typst-split", SAMPLE, false);
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.preview_mode(), PreviewMode::Split);
    assert!(!doc.readonly);
    assert_eq!(app.preview.pdf.area, app.layout.split);
    assert_eq!(pages(&app), 1);
    assert_eq!(app.preview.pdf.rendered.len(), 1);
    assert!(app.typst_marks().is_empty(), "{:?}", app.typst_marks());
    shoot(&mut app, "typst-split-light");

    caret_to(&mut app, "== 筆記");
    app.run(dayleaf_editor::Command::Insert("#pagebreak()\n".to_owned()));
    settle(&mut app);
    assert_eq!(pages(&app), 2);

    app.toggle_preview();
    settle(&mut app);
    assert_eq!(app.preview.pdf.area, app.layout.editor);
    assert!(app.editor.active().unwrap().readonly);
    shoot(&mut app, "typst-pages-light");
    let saved = |app: &App| app.state.preview_modes.get("typst").cloned();
    assert_eq!(saved(&app).as_deref(), Some("preview"));
    app.toggle_preview();
    assert_eq!(
        app.editor.active().unwrap().preview_mode(),
        PreviewMode::Split
    );
    app.choose_preview_mode(PreviewMode::Source);
    assert_eq!(saved(&app).as_deref(), Some("source"));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn an_error_keeps_the_pages_and_is_explained_in_the_text() {
    let (mut app, path) = open("typst-error", SAMPLE, true);
    shoot(&mut app, "typst-split-dark");
    let before = app.preview.pdf.rendered[&0].rgba.clone();
    caret_to(&mut app, "平均速度");
    app.run(dayleaf_editor::Command::Insert(
        "#colr(red)[文字] ".to_owned(),
    ));
    settle(&mut app);
    // Nothing is said while the user is still typing.
    assert!(app.typst_marks().is_empty());
    let later = std::time::Instant::now() + std::time::Duration::from_secs(1);
    assert!(app.typst_tick(later).is_none());
    settle(&mut app);
    let marks = app.typst_marks();
    assert_eq!(marks.len(), 1);
    assert!(marks[0].error && marks[0].text.contains("colr"));
    let range = marks[0].range.clone().unwrap();
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.text().rope().unwrap().slice(range), "colr");
    assert_eq!(pages(&app), 1);
    assert_eq!(app.preview.pdf.rendered[&0].rgba, before);
    assert!(app.layout.message.h > 0.0);
    assert_eq!(app.layout.message.y, app.layout.editor.bottom());

    // The mouse on the marked text shows the message.
    let (rect, _) = app.hits.typst_marks[0];
    app.pointer.mouse = (rect.x + 2.0, rect.y + 4.0);
    paint(&mut app);
    assert_eq!(app.pointer.hover, Hover::TypstMark(0));
    app.overlays.tooltip.since =
        Some(std::time::Instant::now() - std::time::Duration::from_secs(5));
    shoot(&mut app, "typst-error-dark");

    // The error is gone as soon as it is repaired.
    app.pointer.mouse = (0.0, 0.0);
    app.run(dayleaf_editor::Command::Undo);
    settle(&mut app);
    assert!(app.typst_marks().is_empty());
    assert_eq!(app.layout.message.h, 0.0);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_click_in_the_page_and_the_caret_find_each_other() {
    let mut text = String::from("#set page(paper: \"a5\")\n");
    for chapter in 1..=12 {
        text += &format!("= Chapter {chapter}\n\nWord{chapter} here.\n\n#pagebreak(weak: true)\n");
    }
    let (mut app, path) = open("typst-jump", &text, false);
    assert_eq!(pages(&app), 12);
    assert_eq!(app.preview.pdf.scroll, 0.0);

    caret_to(&mut app, "Word9 ");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    // The page of the caret comes into view.
    while app.preview.pdf.page.unwrap().0 != 8 {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.wait_for_pdf();
        app.poll_pdf();
        paint(&mut app);
    }

    // A place that is visible already does not scroll.
    let scroll = app.preview.pdf.scroll;
    caret_to(&mut app, "9 here");
    settle(&mut app);
    assert_eq!(app.preview.pdf.scroll, scroll);

    // Typing leaves the view where it is.
    app.run(dayleaf_editor::Command::Insert("x".to_owned()));
    settle(&mut app);
    assert_eq!(app.preview.pdf.scroll, scroll);

    // And back: a click on the paragraph of page 1.
    app.preview.pdf.scroll = 0.0;
    paint(&mut app);
    let caret = |app: &App| app.editor.active().unwrap().selection.head;
    let before = caret(&app);
    let area = app.preview.pdf.area;
    let mut found = false;
    for y in 0..60 {
        app.click_typst(area.x + area.w * 0.25, area.y + 60.0 + y as f32 * 4.0);
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            app.poll_pdf();
        }
        let line = app.editor.active().unwrap();
        let text = line.text().rope().unwrap();
        if caret(&app) != before && text.line(text.char_to_line(caret(&app))) == "Word1 here.\n" {
            found = true;
            break;
        }
    }
    assert!(found, "no click led to the first paragraph");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn files_of_the_document_are_read_again_when_they_change() {
    let dir = sample_folder("typst-files");
    std::fs::write(dir.join("teil.typ"), "Eins").unwrap();
    let path = dir.join("haupt.typ");
    std::fs::write(&path, "#include \"teil.typ\"").unwrap();
    let mut app = open_file(&path, false);
    settle(&mut app);
    assert_eq!(pages(&app), 1);
    std::fs::write(dir.join("teil.typ"), "Eins\n#pagebreak()\nZwei").unwrap();
    app.apply_changes(dayleaf_editor::Changes {
        paths: vec![dir.join("teil.typ")],
        ..Default::default()
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while pages(&app) != 2 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_pdf();
    }
    assert_eq!(pages(&app), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_narrow_window_shows_the_text_only() {
    let (mut app, path) = open("typst-narrow", SAMPLE, false);
    app.frame.renderer = Some(dayleaf_render::Renderer::offscreen_with_glyphs(
        470.0,
        700.0,
        1.0,
        app.palette.frame_bg,
        shared_default_glyphs(),
    ));
    settle(&mut app);
    assert_eq!(app.layout.split.w, 0.0);
    shoot(&mut app, "typst-narrow-light");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

fn text_of(app: &App) -> String {
    let doc = app.editor.active().unwrap();
    doc.text().rope().unwrap().to_string()
}

#[test]
fn writing_keys_write_typst() {
    use crate::keymap::{Action, Context};
    let (mut app, path) = open("typst-keys", "Ein Tag\nzwei", false);
    app.focus = crate::app::Focus::Editor;
    assert_eq!(app.key_context(), Context::Markdown);
    app.select(4, 7);
    app.run_action(Action::MarkdownBold);
    assert_eq!(text_of(&app), "Ein *Tag*\nzwei");
    app.run_action(Action::MarkdownBold);
    assert_eq!(text_of(&app), "Ein Tag\nzwei");
    app.run_action(Action::MarkdownHeading2);
    assert_eq!(text_of(&app), "== Ein Tag\nzwei");
    app.run_action(Action::Undo);
    assert_eq!(text_of(&app), "Ein Tag\nzwei", "one step back");
    app.select(9, 9);
    app.run_action(Action::MarkdownBulletList);
    app.run_action(Action::MarkdownInlineMath);
    assert_eq!(text_of(&app), "Ein Tag\n- z$$wei");
    // What Typst does not have is not offered.
    assert!(!app.action_available(Action::MarkdownTable));
    assert!(!app.action_available(Action::ExportHtml));
    assert!(app.action_available(Action::ExportSvg));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn exports_the_text_on_screen() {
    use crate::app::export::ExportFormat;
    let (mut app, path) = open("typst-export", "Eins\n#pagebreak()\nZwei", false);
    let dir = path.parent().unwrap().to_path_buf();
    let id = app.editor.active().unwrap().id;
    app.select(0, 0);
    app.run(dayleaf_editor::Command::Insert("Neu ".to_owned()));
    let mut export = |format: ExportFormat, name: &str| {
        app.finish_export(format, id, dir.join(name));
    };
    export(ExportFormat::Pdf, "a.pdf");
    export(ExportFormat::Png, "a.png");
    export(ExportFormat::Svg, "a.svg");
    let start = |name: &str| std::fs::read(dir.join(name)).unwrap()[..4].to_vec();
    assert_eq!(start("a.pdf"), b"%PDF");
    assert_eq!(start("a-1.png"), b"\x89PNG");
    assert_eq!(start("a-2.png"), b"\x89PNG");
    assert_eq!(start("a-2.svg"), b"<svg");

    app.run(dayleaf_editor::Command::Insert("#nope ".to_owned()));
    app.finish_export(ExportFormat::Pdf, id, dir.join("b.pdf"));
    assert!(
        !dir.join("b.pdf").exists(),
        "a broken document is not written"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_long_document_draws_only_what_is_visible() {
    let mut text = String::from("#set page(numbering: \"1\")\n#set text(lang: \"zh\")\n");
    for chapter in 1..=30 {
        text += &format!(
            "= 第 {chapter} 章\n\n{}\n\n",
            "沿著溪谷往上走，陽光照進樹林。".repeat(60)
        );
    }
    let (mut app, path) = open("typst-long", &text, false);
    assert!(pages(&app) >= 15, "{}", pages(&app));
    assert!(app.preview.pdf.rendered.len() <= 6);
    caret_to(&mut app, "= 第 20 章");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app.preview.pdf.page.unwrap().0 < 5 {
        assert!(std::time::Instant::now() < deadline);
        app.wait_for_pdf();
        app.poll_pdf();
        paint(&mut app);
    }
    settle(&mut app);
    assert!(app.preview.pdf.rendered.len() <= 6);
    // The pages become smaller; what was read stays in view.
    let page = app.preview.pdf.page.unwrap().0;
    let width = app.preview.pdf.area.w;
    app.run_action(crate::keymap::Action::ShowOutline);
    settle(&mut app);
    assert!(app.preview.pdf.area.w < width);
    assert!(app.preview.pdf.page.unwrap().0.abs_diff(page) <= 1);
    shoot(&mut app, "typst-long-light");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
