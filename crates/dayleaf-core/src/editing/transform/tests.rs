//! `transform` 模块的测试：大小写、排序、合并行、行尾空白、缩进与换行的转换，以及括号跳转与
//! 选区扩大。

use ropey::Rope;

use super::*;
use crate::editing::edit::History;

/// 执行一次操作并撤销，返回操作后的文本和选区。
///
/// 撤销后必须还原为原文，否则断言失败，因此每个用例同时验证撤销。
fn run(
    text: &str,
    selection: Selection,
    f: impl Fn(&Rope, Selection) -> Option<Transaction>,
) -> Option<(String, Selection)> {
    let mut rope = Rope::from_str(text);
    let transaction = f(&rope, selection)?;
    transaction.apply(&mut rope);
    let after = rope.to_string();
    let mut history = History::default();
    history.push(transaction.clone());
    history.undo(&mut rope).unwrap();
    assert_eq!(rope.to_string(), text, "撤销后应恢复原文");
    Some((after, transaction.after))
}

#[test]
fn case_changes_the_selection_or_the_word_at_the_caret() {
    let upper = |t: &Rope, s| change_case(t, s, Case::Upper);
    assert_eq!(
        run("let foo_bar = 1;", Selection::point(6), upper),
        Some(("let FOO_BAR = 1;".into(), Selection::point(6)))
    );
    assert_eq!(
        run("abc def", Selection::new(7, 4), |t, s| change_case(
            t,
            s,
            Case::Upper
        )),
        Some(("abc DEF".into(), Selection::new(7, 4)))
    );
    // `ß` 转换为大写后变成 `SS`（两个字符），选区终点随之增加 1。
    assert_eq!(
        run("straße", Selection::new(0, 6), upper),
        Some(("STRASSE".into(), Selection::new(0, 7)))
    );
    // 光标在空白上、或文本已经是大写时没有内容需要改变，返回 `None`。
    assert!(run("a  b", Selection::point(2), upper).is_none());
    assert!(run("ABC", Selection::point(1), upper).is_none());

    assert_eq!(Case::Lower.apply("HeLLo 世界"), "hello 世界");
    assert_eq!(
        Case::Title.apply("hello WORLD, don't 'quote' x-ray 2nd"),
        "Hello World, Don't 'Quote' X-Ray 2nd"
    );
}

#[test]
fn sorting_sorts_the_selected_lines_or_the_whole_file() {
    let sort = |t: &Rope, s| sort_lines(t, s, false);
    // 选区在一行之内：排整个文件，末尾的空行不动；比较时忽略大小写，相同时小写在前。
    let (out, sel) = run("pear\nBanana\napple\nbanana\n", Selection::point(1), sort).unwrap();
    assert_eq!(out, "apple\nbanana\nBanana\npear\n");
    assert_eq!(sel, Selection::point(1));
    // 只排选中的行；选区结束在下一行行首时该行不计入，换行符留在原处。
    let (out, _) = run("z\r\nc\r\nb\r\na\r\n", Selection::new(3, 9), sort).unwrap();
    assert_eq!(out, "z\r\nb\r\nc\r\na\r\n");
    let (out, _) = run("b\na\nc", Selection::point(0), |t, s| {
        sort_lines(t, s, true)
    })
    .unwrap();
    assert_eq!(out, "c\nb\na");
    // 已经有序、只有一行：不产生事务。
    assert!(run("a\nb\n", Selection::point(0), sort).is_none());
    assert!(run("only", Selection::point(0), sort).is_none());
    assert!(sorts_whole_file(
        &Rope::from_str("a\nb"),
        Selection::point(0)
    ));
    // 各行长短变了：光标留在原来的行和列上，不落进 CRLF 的两个字符之间。
    let (out, sel) = run("b\r\naa\r\n", Selection::point(3), sort).unwrap();
    assert_eq!(out, "aa\r\nb\r\n");
    assert_eq!(sel, Selection::point(4));
    let (_, sel) = run("bbb\na\n", Selection::point(3), sort).unwrap();
    assert_eq!(sel, Selection::point(1), "列超过新行的长度时停在行尾");
}

#[test]
fn line_endings_change_everywhere() {
    let crlf = |t: &Rope, s| change_line_endings(t, s, "\r\n");
    let (out, sel) = run("a\nb\r\nc\rd\n", Selection::point(6), crlf).unwrap();
    assert_eq!(out, "a\r\nb\r\nc\r\nd\r\n");
    // 光标在 `c` 的行尾；其之前第一个 `\n` 变成 `\r\n`，多了 1 个字符。
    assert_eq!(sel, Selection::point(7));
    let (out, _) = run("a\r\nb", Selection::point(0), |t, s| {
        change_line_endings(t, s, "\n")
    })
    .unwrap();
    assert_eq!(out, "a\nb");
    assert!(run("a\r\nb", Selection::point(0), crlf).is_none());
    // 目标换行符都是一个字符时，仍需分清 LF 和 CR。
    let cr = |t: &Rope, s| change_line_endings(t, s, "\r");
    let (out, _) = run("a\nb\rc\r\n", Selection::point(0), cr).unwrap();
    assert_eq!(out, "a\rb\rc\r");
    assert!(run("a\rb\r", Selection::point(0), cr).is_none());
}
