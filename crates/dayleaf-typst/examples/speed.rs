//! Measures typesetting while a document is edited: `cargo run --release -p dayleaf-typst --example speed`.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use dayleaf_typst::{Engine, Fonts, Place, Spot};

/// A document of about `chapters` pages with `edit` in its middle.
fn text(chapters: usize, edit: &str) -> String {
    let mut out =
        String::from("#set page(numbering: \"1\")\n#set heading(numbering: \"1.1\")\n#outline()\n");
    for c in 0..chapters {
        out.push_str(&format!("= Chapter {c}\n"));
        for p in 0..6 {
            let mark = if c == chapters / 2 && p == 3 {
                edit
            } else {
                ""
            };
            out.push_str(&format!("雨下了整整一個禮拜{mark}，街燈把水窪照成一面一面的小鏡子，黑貓踩過去，碎了又合起來。老闆開了三十年的舊書店，記得每一本書放在哪裡，只在下雨的晚上出現。*第 {p} 段* and some more words.\n\n"));
        }
        out.push_str("$ sum_(k=1)^n k = (n(n+1))/2 $\n#table(columns: 3, [A], [B], [C], [1], [3200], [done])\n");
    }
    out
}

fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../release/windows/fonts");
    let files: Vec<_> = std::fs::read_dir(folder)
        .expect("the folder of the fonts")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e != "txt"))
        .collect();
    let ms = |start: Instant| start.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    let fonts = Arc::new(Fonts::new(&files));
    println!("bundled fonts {:.0} ms", ms(start));
    for chapters in [3, 36] {
        let mut engine = Engine::new(Arc::clone(&fonts), &Place::default());
        let mut times = Vec::new();
        for round in 0..40 {
            let text = text(chapters, &"字".repeat(round));
            let start = Instant::now();
            assert!(engine.typeset(&text).typeset);
            times.push(ms(start));
        }
        let first = times.remove(0);
        times.sort_by(f64::total_cmp);
        let pages = engine.pages().len();
        let start = Instant::now();
        let picture = engine.picture(0, 1190, 1684);
        let drawn = ms(start);
        let start = Instant::now();
        let spot = engine.find(engine.pages().len() * 400);
        let found = ms(start);
        let start = Instant::now();
        let _ = engine.click(spot.unwrap_or(Spot {
            page: 0,
            x: 80.0,
            y: 80.0,
        }));
        let clicked = ms(start);
        let start = Instant::now();
        let pdf = engine.pdf().map_or(0, |pdf| pdf.len());
        println!(
            "{pages} pages: first {first:.0} ms, edit {:.0} ms (slowest {:.0}), picture {drawn:.1} ms, find {found:.2} ms, click {clicked:.2} ms, PDF {:.0} ms ({} KB)",
            times[times.len() / 2],
            times[times.len() - 1],
            ms(start),
            pdf / 1024,
        );
        assert!(picture.is_some());
    }
    let mut engine = Engine::new(Arc::clone(&fonts), &Place::default());
    let start = Instant::now();
    engine.typeset("#set text(font: \"Segoe UI\")\nText");
    println!(
        "fonts of the system {:.0} ms, read: {}",
        ms(start),
        fonts.system_read()
    );
}
