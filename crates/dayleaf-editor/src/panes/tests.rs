//! `panes` 的测试：拆分、切换和合并窗格，各窗格显示的文档与视图状态，以及后台文档的次序和释放。

use super::*;
use crate::{Command, Document, DocumentId, Editor};
use dayleaf_core::Selection;

/// 开着三个未命名文档，内容各是十行；当前是最后一个。
fn editor() -> Editor {
    let mut editor = Editor::default();
    for _ in 0..3 {
        let index = editor.new_untitled();
        let text = (0..10).map(|i| format!("line {i}\n")).collect::<String>();
        editor.documents[index].execute(Command::Insert(text), 10, 4);
    }
    editor
}

fn shown(editor: &Editor) -> Option<u64> {
    editor.active().map(|d| d.id.0)
}

fn caret(doc: &Document) -> usize {
    doc.selection.head
}

fn recent(editor: &Editor) -> Vec<u64> {
    editor.recent().iter().map(|id| id.0).collect()
}

#[test]
fn splitting_shows_the_document_in_a_new_pane_with_its_own_view() {
    let mut editor = editor();
    editor.activate(1);
    editor.documents[1].selection = Selection::point(12);
    editor.documents[1].scroll_line = 2.0;
    let first = editor.panes.focused;

    let second = editor.split(Axis::Row).unwrap();
    assert_eq!(editor.panes.focused, second);
    assert_eq!(editor.panes.tree.panes(), [first, second]);
    // 新窗格从同一处开始，之后各走各的。
    assert_eq!(caret(editor.active().unwrap()), 12);
    editor.documents[1].selection = Selection::point(30);

    assert!(editor.focus_pane(first));
    assert_eq!(shown(&editor), Some(2));
    assert_eq!(caret(editor.active().unwrap()), 12);
    assert_eq!(editor.active().unwrap().scroll_line, 2.0);

    editor.focus_pane(second);
    assert_eq!(caret(editor.active().unwrap()), 30);
    assert_eq!(editor.documents.len(), 3);
}

#[test]
fn a_document_comes_back_where_it_was_left_in_any_pane() {
    let mut editor = editor();
    let first = editor.panes.focused;
    editor.activate(0);
    let second = editor.split(Axis::Row).unwrap();
    editor.activate(1);
    editor.documents[1].selection = Selection::point(25);
    editor.documents[1].scroll_line = 3.0;
    editor.activate(2);

    editor.focus_pane(first);
    editor.activate(1);
    assert_eq!(caret(editor.active().unwrap()), 25);
    assert_eq!(editor.active().unwrap().scroll_line, 3.0);
    editor.documents[1].selection = Selection::point(7);
    editor.activate(0);

    editor.focus_pane(second);
    editor.activate(1);
    assert_eq!(caret(editor.active().unwrap()), 7);
}

#[test]
fn closing_a_pane_keeps_its_document_and_closing_a_document_takes_its_panes() {
    let mut editor = editor();
    editor.activate(0);
    let first = editor.panes.focused;
    let second = editor.split(Axis::Row).unwrap();
    editor.activate(1);

    assert!(editor.close_pane(second));
    assert_eq!(editor.panes.focused, first);
    assert_eq!(shown(&editor), Some(1));
    assert_eq!(editor.documents.len(), 3);
    assert!(!editor.close_pane(first), "最后一个窗格留着");

    // 两个窗格显示同一个文档：关掉它以后只剩一个窗格，停在主页。
    editor.split(Axis::Row).unwrap();
    assert!(editor.close(0).is_some());
    assert!(!editor.panes.is_split());
    assert_eq!(shown(&editor), None);
    assert_eq!(editor.documents.len(), 2);

    // 关掉后台的文档不影响正在看的。
    editor.activate(1);
    assert!(editor.close(0).is_some());
    assert_eq!(shown(&editor), Some(3));
}

#[test]
fn recent_documents_follow_use_and_releasing_never_drops_unsaved_text() {
    let dir = crate::test_util::scratch("release");
    let mut editor = editor();
    let dirty = recent(&editor);
    assert_eq!(dirty, [3, 2, 1]);
    for name in ["a.md", "b.md", "c.md", "d.md"] {
        std::fs::write(dir.join(name), "text").unwrap();
        editor.open(&dir.join(name));
    }
    let blank = editor.new_untitled();
    let blank = editor.documents[blank].id;
    editor.activate(0);
    assert_eq!(recent(&editor), [1, 8, 7, 6, 5, 4, 3, 2]);

    // 修改过的文件、磁盘上删掉的文件都留着；没写过字的草稿总是放掉。
    let edited = editor.index_of(DocumentId(4)).unwrap();
    editor.documents[edited].execute(Command::Insert("x".into()), 10, 4);
    std::fs::remove_file(dir.join("b.md")).unwrap();
    let released = editor.release_old(1, |_| false);
    let released: Vec<_> = released.iter().map(|d| d.id).collect();
    assert_eq!(released, [blank, DocumentId(6)]);
    assert_eq!(recent(&editor), [1, 7, 5, 4, 3, 2]);
    assert_eq!(shown(&editor), Some(1));

    assert!(editor.release_old(0, |d| d.id.0 == 7).is_empty());
    assert_eq!(editor.release_old(0, |_| false).len(), 1);
    assert_eq!(recent(&editor), [1, 5, 4, 3, 2]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn restoring_drops_panes_whose_document_is_gone() {
    let mut editor = editor();
    let tree = Node::Split {
        axis: Axis::Row,
        share: 0.3,
        first: Box::new(Node::Pane(PaneId(4))),
        second: Box::new(Node::Split {
            axis: Axis::Column,
            share: 0.5,
            first: Box::new(Node::Pane(PaneId(5))),
            second: Box::new(Node::Pane(PaneId(6))),
        }),
    };
    let pane = |id, doc| Pane {
        id: PaneId(id),
        doc: Some(DocumentId(doc)),
    };
    editor.restore_panes(tree, vec![pane(4, 2), pane(5, 9), pane(6, 3)]);
    assert_eq!(editor.panes.focused, PaneId(4));
    assert_eq!(shown(&editor), Some(2));
    assert_eq!(editor.panes.tree.panes(), [PaneId(4), PaneId(6)]);
    assert_eq!(editor.panes.allocate(), PaneId(7));
}
