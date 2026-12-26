use super::*;

fn job(revision: u64, text: &str) -> Job {
    Job::Text {
        revision,
        text: Rope::from_str(text),
        caret: 0,
    }
}

/// An engine without fonts: the pages are empty, and everything else works.
fn engine() -> Engine {
    Engine::new(Arc::new(Fonts::new(&[])), &Place::default())
}

#[test]
fn only_the_newest_text_is_typeset() {
    let (jobs, queue) = mpsc::channel();
    for revision in 0..20 {
        jobs.send(job(revision, "Text")).unwrap();
    }
    drop(jobs);
    let runs = Mutex::new(Vec::new());
    work(engine(), &queue, &Mutex::default(), |sent| {
        if let Sent::Answer(Answer::Typeset(run)) = sent {
            runs.lock().unwrap().push(run.revision);
        }
        true
    });
    assert_eq!(*runs.lock().unwrap(), [19]);
}

#[test]
fn a_text_that_arrives_during_a_run_comes_before_the_pages() {
    let (jobs, queue) = mpsc::channel();
    let page = |page| {
        Job::Page(Request {
            page,
            width: 60,
            height: 85,
            thumb: false,
        })
    };
    let wanted = Mutex::new(Wanted::from([((0, 60), 1), ((1, 60), 0)]));
    jobs.send(job(1, "#pagebreak()")).unwrap();
    for i in [0, 1, 7] {
        jobs.send(page(i)).unwrap();
    }
    let seen = Mutex::new(Vec::new());
    let more = Mutex::new(Some(jobs));
    work(engine(), &queue, &wanted, |sent| {
        let mut seen = seen.lock().unwrap();
        match sent {
            Sent::Answer(Answer::Typeset(run)) => {
                seen.push(format!("text {}", run.revision));
                // Typed while the first run was under way.
                if let Some(jobs) = more.lock().unwrap().take() {
                    jobs.send(job(2, "#pagebreak()\n")).unwrap();
                }
            }
            Sent::Page(request, picture) => {
                seen.push(format!("page {} {}", request.page, picture.is_some()));
            }
            Sent::Answer(_) => {}
        }
        true
    });
    // The view wants the second page first, and page 7 not at all.
    let expected = ["text 1", "text 2", "page 1 true", "page 0 true"];
    assert_eq!(*seen.lock().unwrap(), expected);
}

fn mark(range: Range<usize>, text: &str) -> Mark {
    Mark {
        range: Some(range),
        error: true,
        text: text.to_owned(),
        hints: Vec::new(),
    }
}

#[test]
fn new_messages_wait_for_a_pause_and_leave_at_once() {
    let mut typst = Typst::new(mpsc::channel().0);
    let now = Instant::now();
    // Nothing was typed yet: a document with an error shows it at once.
    typst.take_marks(vec![mark(0..1, "a")], now);
    assert_eq!(typst.marks.len(), 1);
    typst.edited = Some(now);
    typst.take_marks(vec![mark(1..2, "a"), mark(5..6, "b")], now);
    assert_eq!(typst.marks, [mark(1..2, "a")]);
    assert!(typst.waiting.is_some());
    typst.take_marks(Vec::new(), now);
    assert!(typst.marks.is_empty() && typst.waiting.is_none());
}

#[test]
fn messages_move_with_the_text() {
    let mut typst = Typst::new(mpsc::channel().0);
    typst.text = Rope::from_str("甲 #x 乙 #y");
    typst.marks = vec![mark(2..4, "x"), mark(7..9, "y")];
    typst.carry_marks(&Rope::from_str("甲 #x 乙丙丁 #y"), 1);
    assert_eq!(typst.marks, [mark(2..4, "x"), mark(9..11, "y")]);
    typst.carry_marks(&Rope::from_str("丁 #y"), 2);
    assert_eq!(typst.marks[1], mark(2..4, "y"));
}

#[test]
fn only_changed_pages_are_drawn_again() {
    let page = |print| Page {
        width: 1.0,
        height: 1.0,
        print,
        links: Vec::new(),
    };
    let mut typst = Typst::new(mpsc::channel().0);
    typst.take_pages(Arc::from([page(1), page(2)]));
    for i in 0..2 {
        typst.drawn(i, false);
        typst.drawn(i, true);
    }
    typst.take_pages(Arc::from([page(1), page(3), page(4)]));
    let current: Vec<bool> = (0..3).map(|i| typst.current(i, false)).collect();
    assert_eq!(current, [true, false, false]);
}

#[test]
fn the_library_is_the_root_only_for_its_own_files() {
    let root = |library: Option<&str>, file: Option<&str>| {
        place(library.map(Path::new), file.map(Path::new)).root
    };
    assert_eq!(root(Some("lib"), Some("lib/a/b.typ")), Some("lib".into()));
    assert_eq!(root(Some("lib"), Some("other/b.typ")), Some("other".into()));
    assert_eq!(root(None, Some("other/b.typ")), Some("other".into()));
    assert_eq!(root(Some("lib"), None), Some("lib".into()));
    assert_eq!(root(None, None), None);
}
