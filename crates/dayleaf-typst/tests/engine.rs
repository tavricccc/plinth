//! Documents as a host uses them.

mod common;

use std::fs;

use common::{Folder, files, fonts};
use dayleaf_typst::{Engine, Fonts, Outcome, Place, Reason, Spot, Target};

/// A small picture.
const PICTURE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#;

fn loose() -> Engine {
    Engine::new(fonts(), &Place::default())
}

#[track_caller]
fn good(outcome: &Outcome) {
    assert!(outcome.typeset, "{:?}", outcome.messages);
    assert_eq!(outcome.messages, []);
}

#[test]
fn typesets_pages_and_draws_them() {
    let mut engine = loose();
    good(&engine.typeset("= 標題\n一段文字。 #pagebreak() Second page"));
    let pages = engine.pages();
    assert_eq!(pages.len(), 2);
    assert!((pages[0].width - 595.28).abs() < 0.1, "A4 by default");
    let picture = engine.picture(0, 595, 842).unwrap();
    assert_eq!(picture.rgba.len(), 595 * 842 * 4);
    assert!(picture.rgba.chunks(4).all(|px| px[3] == 255));
    assert!(picture.rgba.chunks(4).any(|px| px[0] < 60));
    assert_eq!(picture.rgba[..4], [255; 4]);
    assert_eq!(engine.picture(2, 10, 10), None);
    assert_eq!(engine.picture(0, 40_000, 40_000), None);
}

#[test]
fn a_part_of_a_page_is_cut_out_of_its_picture() {
    let mut engine = loose();
    let fill = "gradient.linear(yellow, blue)";
    good(&engine.typeset(&format!("#set page(width: 200pt, height: 100pt, margin: 10pt, fill: {fill})\n標題 Text #circle(fill: red)")));
    let whole = engine.picture(0, 800, 400).unwrap();
    let part = engine.part(0, (40.0, 5.0), 4.0, 200, 120).unwrap();
    assert_eq!((part.width, part.height), (200, 120));
    for y in 0..120 {
        for x in 0..200 {
            let a = (y * 200 + x) * 4;
            let b = ((y + 20) * 800 + x + 160) * 4;
            for c in 0..4 {
                let difference = part.rgba[a + c].abs_diff(whole.rgba[b + c]);
                assert!(difference < 12, "{difference} at {x} {y}");
            }
        }
    }
    // Beside the page there is nothing, and nonsense is refused.
    let edge = engine.part(0, (190.0, 0.0), 1.0, 20, 5).unwrap();
    assert_eq!(edge.rgba[15 * 4..16 * 4], [255; 4]);
    assert_eq!(engine.part(1, (0.0, 0.0), 1.0, 5, 5), None);
    assert_eq!(engine.part(0, (0.0, 0.0), f64::NAN, 5, 5), None);
    assert_eq!(engine.part(0, (0.0, 0.0), 1.0, 50_000, 50_000), None);
}

/// The font of the iPhone app is another file with the same letters.
#[test]
fn pages_look_the_same_with_the_font_of_ios() {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ios/Dayleaf/Resources");
    let mut mobile = files();
    mobile.retain(|file| !file.to_string_lossy().contains("ResourceHanRounded"));
    mobile.extend(
        ["Regular", "Bold"].map(|style| folder.join(format!("DayleafHanRounded-{style}.ttc"))),
    );
    let mobile = Fonts::new(&mobile)
        .without("Dayleaf Han Rounded")
        .with_folders(Vec::new());
    let mut mobile = Engine::new(std::sync::Arc::new(mobile), &Place::default());
    let mut desktop = loose();
    for text in [
        "= 標題 Title\n一段*粗體*與 Latin，「引號」——“quotes”… ①※→ `code 碼` $x \"中\"$",
        "#set text(font: \"Resource Han Rounded TW\")\n= 標題 AB\n*bold 12* ① 中文",
        "#set text(top-edge: \"ascender\", bottom-edge: \"descender\")\n中文\n\n第二行",
    ] {
        good(&desktop.typeset(text));
        good(&mobile.typeset(text));
        assert_eq!(
            desktop.picture(0, 595, 842),
            mobile.picture(0, 595, 842),
            "{text}"
        );
    }
}

#[test]
fn only_changed_pages_get_a_new_print() {
    let mut engine = loose();
    engine.typeset("First #pagebreak() Second");
    let before = engine.pages();
    engine.typeset("First #pagebreak() Second one");
    let after = engine.pages();
    assert_eq!(before[0].print, after[0].print);
    assert_ne!(before[1].print, after[1].print);
}

#[test]
fn an_error_keeps_the_last_pages() {
    let mut engine = loose();
    good(&engine.typeset("Good #pagebreak() text"));
    let before = engine.pages();
    let text = "Good #pagebreak() text #lenght(3)";
    let outcome = engine.typeset(text);
    assert!(!outcome.typeset);
    let message = &outcome.messages[0];
    assert!(message.error);
    assert_eq!(&text[message.range.clone().unwrap()], "lenght");
    assert!(message.text.contains("unknown variable"), "{message:?}");
    assert_eq!(engine.pages(), before);
    assert!(engine.picture(1, 100, 141).is_some());
    good(&engine.typeset("Good again"));
    assert_eq!(engine.pages().len(), 1);
}

#[test]
fn hints_and_warnings_are_told() {
    let mut engine = loose();
    let outcome = engine.typeset("#set text(font: \"No Such Font\")\nHello");
    assert!(outcome.typeset);
    let warning = &outcome.messages[0];
    assert!(!warning.error && warning.text.contains("unknown font family"));
    let outcome = engine.typeset("$ a-variable-name $");
    assert!(
        outcome.messages.iter().any(|m| !m.hints.is_empty()),
        "{outcome:?}"
    );
}

#[test]
fn a_click_finds_the_text_and_the_text_its_page() {
    let mut engine = loose();
    let text = "= Title\n\nFirst words.\n#pagebreak()\nLater 中文 words.\n";
    good(&engine.typeset(text));
    let at = text.find("words.\n#").unwrap();
    let spot = engine.find(at).unwrap();
    assert_eq!(spot.page, 0);
    // The place is on the base line of the text.
    let click = Spot {
        x: spot.x + 1.0,
        y: spot.y - 2.0,
        ..spot
    };
    let Some(Target::Text(found)) = engine.click(click) else {
        panic!("no text at {click:?}");
    };
    assert_eq!(found, text.find("First").unwrap());

    let later = text.find("中文").unwrap();
    assert_eq!(engine.find(later).unwrap().page, 1);
    // An empty line, code and the end lead to the nearest text.
    assert_eq!(
        engine
            .find(text.find("#pagebreak").unwrap() + 4)
            .unwrap()
            .page,
        0
    );
    assert_eq!(engine.find(text.len()).unwrap().page, 1);
    assert_eq!(
        engine.click(Spot {
            page: 0,
            x: 5.0,
            y: 5.0
        }),
        None
    );
    assert_eq!(
        engine.click(Spot {
            page: 9,
            x: 5.0,
            y: 5.0
        }),
        None
    );
}

#[test]
fn places_follow_the_text_while_it_has_an_error() {
    let mut engine = loose();
    good(&engine.typeset("One\n\nTwo"));
    let spot = engine.find(6).unwrap();
    let broken = "One #(\n\nTwo";
    assert!(!engine.typeset(broken).typeset);
    let at = broken.find("Two").unwrap();
    assert_eq!(engine.find(at + 1), Some(spot));
    let click = Spot {
        x: spot.x + 1.0,
        y: spot.y - 2.0,
        ..spot
    };
    assert_eq!(engine.click(click), Some(Target::Text(at)));
}

#[test]
fn links_know_their_box_and_their_goal() {
    let mut engine = loose();
    good(&engine.typeset(
        "#set heading(numbering: \"1.\")\n#link(\"https://typst.app\")[Typst] @end\n#pagebreak()\n= End <end>",
    ));
    let pages = engine.pages();
    let [out, inside] = &pages[0].links[..] else {
        panic!("{:?}", pages[0].links);
    };
    assert_eq!(out.to, Target::Url("https://typst.app".into()));
    let Target::Page(spot) = inside.to else {
        panic!("{inside:?}");
    };
    assert_eq!(spot.page, 1);
    let click = |link: &dayleaf_typst::Link| Spot {
        page: 0,
        x: link.x + link.width / 2.0,
        y: link.y + link.height / 2.0,
    };
    assert_eq!(engine.click(click(out)).as_ref(), Some(&out.to));
    assert_eq!(engine.click(click(inside)).as_ref(), Some(&inside.to));
}

#[test]
fn files_beside_the_document_and_from_the_root() {
    let folder = Folder::new("files");
    folder.write("a.svg", PICTURE);
    folder.write("notes/b.svg", PICTURE);
    let chapter = folder.write("notes/chapter.typ", "Chapter #image(\"b.svg\")");
    folder.write("notes/data.csv", "x,y\n1,2\n");
    folder.write(
        "notes/works.bib",
        "@book{knuth, title={The TeXbook}, author={Donald Knuth}, year={1984}, publisher={AW}}",
    );
    let mut engine = folder.open("notes/main.typ");
    let text = "#image(\"/a.svg\")\n#image(\"../a.svg\")\n#include \"chapter.typ\"\n#csv(\"data.csv\").at(1).at(0) @knuth\n#bibliography(\"works.bib\")";
    good(&engine.typeset(text));
    assert_eq!(engine.files().len(), 5);
    assert!(engine.files().contains(&chapter));

    // A changed file is read again.
    let before = engine.pages()[0].print;
    good(&engine.typeset(text));
    assert_eq!(engine.pages()[0].print, before);
    fs::write(&chapter, "Another chapter").unwrap();
    good(&engine.typeset(text));
    assert_ne!(engine.pages()[0].print, before);

    // A click in it leads there.
    let mut found = None;
    for y in 0..842 {
        let spot = Spot {
            page: 0,
            x: 80.0,
            y: f64::from(y),
        };
        if let Some(Target::File(path, at)) = engine.click(spot) {
            found = Some((path, at));
        }
    }
    assert_eq!(found.map(|(path, _)| path), Some(chapter));
}

#[test]
fn a_missing_file_is_found_once_it_is_there() {
    let folder = Folder::new("missing");
    let mut engine = folder.open("main.typ");
    let text = "#image(\"late.svg\")";
    let outcome = engine.typeset(text);
    assert!(outcome.messages[0].text.contains("file not found"));
    // The message does not tell where the library is.
    assert!(
        !outcome.messages[0]
            .text
            .contains(folder.0.to_str().unwrap())
    );
    assert_eq!(engine.files(), [folder.0.join("late.svg")]);
    folder.write("late.svg", PICTURE);
    good(&engine.typeset(text));
}

#[test]
fn problems_in_another_file_point_to_its_use() {
    let folder = Folder::new("other");
    folder.write("part.typ", "Fine\n\n#oops\n");
    let mut engine = folder.open("main.typ");
    let text = "Text\n#include \"part.typ\"\n";
    let outcome = engine.typeset(text);
    let message = &outcome.messages[0];
    assert_eq!(message.file, Some(("part.typ".into(), 3)));
    assert!(text[message.range.clone().unwrap()].contains("part.typ"));
}

#[test]
fn nothing_outside_the_root_is_read() {
    let folder = Folder::new("outside");
    let secret = folder.write("secret.txt", "secret");
    folder.write("library/inside.txt", "inside");
    let library = folder.0.join("library");
    let place = Place {
        root: Some(library.clone()),
        file: Some(library.join("main.typ")),
    };
    let mut engine = Engine::new(fonts(), &place);
    good(&engine.typeset("#read(\"inside.txt\")"));
    let absolute = secret.to_str().unwrap().replace('\\', "/");
    for path in [
        "../secret.txt",
        "/../secret.txt",
        "/./x/../../secret.txt",
        "..\\\\secret.txt",
        &absolute,
        &format!("/{absolute}"),
        "//localhost/c$/windows/win.ini",
        "CON",
        "NUL",
        "inside.txt:stream",
        "/",
    ] {
        let outcome = engine.typeset(&format!("#read(\"{path}\", encoding: none)"));
        assert!(!outcome.typeset, "{path} was read");
    }
    // Without a root, nothing is read.
    let outcome = loose().typeset("#read(\"secret.txt\")");
    assert!(!outcome.typeset);
}

/// A folder in the library can be a link to another place.
#[cfg(windows)]
#[test]
fn a_junction_does_not_lead_out_of_the_root() {
    let folder = Folder::new("junction");
    folder.write("private/secret.txt", "secret");
    fs::create_dir(folder.0.join("library")).unwrap();
    let link = folder.0.join("library/link");
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link.to_str().unwrap().replace('/', "\\"))
        .arg(folder.0.join("private"))
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    assert!(link.join("secret.txt").is_file());
    let library = folder.0.join("library");
    let place = Place {
        file: Some(library.join("main.typ")),
        root: Some(library),
    };
    let outcome = Engine::new(fonts(), &place).typeset("#read(\"link/secret.txt\")");
    assert!(
        outcome.messages[0].text.contains("access denied"),
        "{outcome:?}"
    );
    fs::remove_dir(link).unwrap();
}

#[test]
fn packages_are_named_as_such() {
    let folder = Folder::new("package");
    let outcome = folder
        .open("main.typ")
        .typeset("#import \"@preview/cetz:0.4.0\": canvas");
    assert!(
        outcome.messages[0].reason == Some(Reason::Package) && outcome.messages[0].range.is_some()
    );
    assert_eq!(outcome.messages.len(), 1);
}

/// Without a stack that grows, Typst's own limits have to be reached before the stack ends, also on the
/// threads it hands work to.
#[test]
fn deep_nesting_ends_in_an_error_not_in_a_crash() {
    let mut engine = loose();
    let depth = 5000;
    for text in [
        "#let f(n) = if n == 0 { [end] } else { block(f(n - 1)) }\n#f(60)".to_owned(),
        "#let f(n) = if n == 0 { [end] } else { block(f(n - 1)) }\n#f(5000)".to_owned(),
        "#let f(n) = f(n + 1)\n#f(0)".to_owned(),
        "#let x = [a]\n#for i in range(3000) { x = block(x) }\n#x".to_owned(),
        "#let x = [a]\n#for i in range(3000) { x = grid(x, x) }\n#x".to_owned(),
        "#show heading: it => heading(it)\n= A".to_owned(),
        format!("#{}1{}", "(".repeat(depth), ")".repeat(depth)),
        format!("{}a{}", "#[".repeat(depth), "]".repeat(depth)),
        format!("$ {}a{} $", "(".repeat(depth), ")".repeat(depth)),
        format!("$ {}a{} $", "sqrt(".repeat(depth), ")".repeat(depth)),
        format!("#{}1", "-".repeat(depth)),
        "#let x = [a]\n#for i in range(3000) { x = block(x) }\n#x\n#set page(width: 9cm)\n#x\n#set page(width: 8cm)\n#x"
            .to_owned(),
        (0..depth).map(|i| format!("{}- a\n", " ".repeat(i % 400))).collect(),
    ] {
        let outcome = engine.typeset(&text);
        assert!(outcome.typeset || !outcome.messages.is_empty());
        let _ = engine.picture(0, 300, 424);
        let _ = engine.find(text.len() / 2);
        let _ = engine.pdf();
    }
    good(&engine.typeset("Still here"));
}

#[test]
fn exports_pdf_png_and_svg() {
    let mut engine = loose();
    assert!(engine.pdf().is_err());
    good(&engine.typeset("#set page(width: 100pt, height: 50pt)\nHello 你好"));
    assert!(engine.pdf().unwrap().starts_with(b"%PDF-"));
    let png = engine.png(0, 2.0).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    assert_eq!(png[16..24], [0, 0, 0, 200, 0, 0, 0, 100]);
    assert!(engine.svg(0).unwrap().starts_with("<svg"));
    assert_eq!((engine.png(1, 2.0), engine.svg(1)), (None, None));
}

#[test]
fn a_page_of_any_size_is_harmless() {
    let mut engine = loose();
    for size in [
        "width: 9000cm, height: 9000cm",
        "width: 1pt, height: 1pt, margin: 0pt",
    ] {
        engine.typeset(&format!("#set page({size})\nx"));
        let _ = engine.picture(0, 100, 100);
        assert!(engine.png(0, 2.0).is_some());
        assert!(engine.pdf().is_ok());
    }
}

#[test]
fn fonts_of_the_system_wait_until_they_are_needed() {
    let system = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fonts");
    let fonts = std::sync::Arc::new(Fonts::new(&files()).with_folders(vec![system]));
    let mut engine = Engine::new(fonts.clone(), &Place::default());
    good(&engine.typeset("Text 中文 `code` $x^2$"));
    assert!(!fonts.system_read());
    good(&engine.typeset("#set text(font: \"Inter\")\nText 中文"));
    assert!(fonts.system_read());
}

#[test]
fn today_is_the_local_day() {
    let mut engine = loose();
    let days = |engine: &Engine| engine.pages()[0].print;
    let text = "#datetime.today().display()";
    good(&engine.typeset(text));
    let here = days(&engine);
    engine.set_utc_offset(60 * 24);
    good(&engine.typeset(text));
    assert_ne!(days(&engine), here);
}
