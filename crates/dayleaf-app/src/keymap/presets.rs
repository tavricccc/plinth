//! Dayleaf 默认写作快捷键表。
//!
//! 每行是一个命令在一个生效范围内的键。

use super::*;

/// 键位表中的一行：命令 `action` 在 `when` 范围内的键。
pub(super) struct PresetRow {
    action: Action,
    when: When,
    keys: &'static [&'static str],
}

/// 返回键位表中的一行（见 [`PresetRow`]）。
const fn row(action: Action, when: When, keys: &'static [&'static str]) -> PresetRow {
    PresetRow { action, when, keys }
}

use Action::*;
use When::*;

/// 返回 Dayleaf 的默认绑定表，生效范围小的绑定在前（见 [`lookup`]）。
pub fn default_bindings() -> Vec<Binding> {
    let mut out = Vec::new();
    for row in DEFAULT {
        for key in row.keys {
            let parsed = parse_spec(key);
            debug_assert!(parsed.is_some(), "{key}");
            if let Some((first, second)) = parsed {
                out.push(Binding {
                    action: row.action,
                    first,
                    second,
                    when: row.when,
                });
            }
        }
    }
    out.sort_by_key(|b| b.when.breadth());
    out
}

/// Dayleaf 默认写作快捷键。
pub(super) const DEFAULT: &[PresetRow] = &[
    // 写作与格式
    row(QuickCapture, Global, &["ctrl+shift+space"]),
    row(OpenHome, Global, &["alt+1"]),
    row(OpenCalendar, Global, &["alt+2"]),
    row(OpenTasks, Global, &["alt+3"]),
    row(OpenNotes, Global, &["alt+4"]),
    row(OpenTodayDiary, Global, &["alt+d"]),
    row(PrevDay, Global, &["ctrl+alt+left"]),
    row(NextDay, Global, &["ctrl+alt+right"]),
    row(ToggleDayPart, Global, &["ctrl+alt+up", "ctrl+alt+down"]),
    row(MarkdownSourceMode, Editor, &["ctrl+/"]),
    row(MarkdownHeading1, Markdown, &["ctrl+1"]),
    row(MarkdownHeading2, Markdown, &["ctrl+2"]),
    row(MarkdownHeading3, Markdown, &["ctrl+3"]),
    row(MarkdownHeading4, Markdown, &["ctrl+4"]),
    row(MarkdownHeading5, Markdown, &["ctrl+5"]),
    row(MarkdownHeading6, Markdown, &["ctrl+6"]),
    row(MarkdownParagraph, Markdown, &["ctrl+0"]),
    row(MarkdownBold, Markdown, &["ctrl+b"]),
    row(MarkdownItalic, Markdown, &["ctrl+i"]),
    row(MarkdownCode, Markdown, &["ctrl+e"]),
    row(MarkdownStrikethrough, Markdown, &["ctrl+shift+x"]),
    row(MarkdownHighlight, Markdown, &["ctrl+shift+h"]),
    row(MarkdownQuote, Markdown, &["ctrl+shift+q"]),
    row(MarkdownOrderedList, Markdown, &["ctrl+alt+o"]),
    row(MarkdownBulletList, Markdown, &["ctrl+alt+u"]),
    row(MarkdownToggleTask, Markdown, &["ctrl+alt+x"]),
    row(MarkdownCodeBlock, Markdown, &["ctrl+alt+c"]),
    row(MarkdownMathBlock, Markdown, &["ctrl+alt+b"]),
    row(MarkdownTable, Markdown, &["ctrl+alt+t"]),
    row(MarkdownLink, Markdown, &["ctrl+k"]),
    row(MarkdownImage, Markdown, &["ctrl+shift+i"]),
    row(MarkdownFocusMode, Markdown, &["f8"]),
    row(MarkdownTypewriterMode, Markdown, &["f9"]),
    row(MarkdownPastePlain, Markdown, &["ctrl+shift+v"]),
    row(MarkdownCopy, Markdown, &["ctrl+alt+shift+c"]),
    // 编辑
    row(Undo, Editor, &["ctrl+z"]),
    row(Redo, Editor, &["ctrl+y", "ctrl+shift+z"]),
    row(Cut, Editor, &["ctrl+x"]),
    row(Copy, Editor, &["ctrl+c"]),
    row(Copy, Tree, &["ctrl+c"]),
    row(Paste, Global, &["ctrl+v"]),
    row(SelectAll, Editor, &["ctrl+a"]),
    row(DeleteLine, Editor, &["ctrl+shift+k"]),
    row(IndentLines, Editor, &["ctrl+]"]),
    row(OutdentLines, Editor, &["ctrl+["]),
    row(MoveLinesUp, Editor, &["alt+up"]),
    row(MoveLinesDown, Editor, &["alt+down"]),
    row(CopyLinesUp, Editor, &["shift+alt+up"]),
    row(CopyLinesDown, Editor, &["shift+alt+down"]),
    // 多光标与书签（只在显示源码时可用）
    row(AddCursorAbove, Editor, &["ctrl+alt+up"]),
    row(AddCursorBelow, Editor, &["ctrl+alt+down"]),
    row(AddNextOccurrence, Editor, &["ctrl+d"]),
    // `Ctrl+K` 是「链接」，不能再当两步组合键的第一步。
    row(SkipToNextOccurrence, Editor, &["ctrl+shift+d"]),
    row(SelectAllOccurrences, Editor, &["ctrl+shift+l"]),
    row(AddCursorsToLineEnds, Editor, &["shift+alt+i"]),
    row(RemoveSecondaryCursors, Editor, &["escape"]),
    row(CursorUndo, Editor, &["ctrl+u"]),
    row(CursorRedo, Editor, &["ctrl+shift+u"]),
    row(ToggleBookmark, Editor, &["ctrl+f2"]),
    row(NextBookmark, Editor, &["f2"]),
    row(PreviousBookmark, Editor, &["shift+f2"]),
    row(ClearBookmarks, Editor, &["ctrl+shift+f2"]),
    // 查找与导航
    row(Find, Global, &["ctrl+f"]),
    row(Replace, Global, &["ctrl+h"]),
    row(FindNext, EditorOrFind, &["f3"]),
    row(FindPrevious, EditorOrFind, &["shift+f3"]),
    row(ReplaceOne, EditorOrFind, &["ctrl+shift+1"]),
    row(ReplaceAll, EditorOrFind, &["ctrl+alt+enter"]),
    row(ToggleCase, Panel, &["alt+c"]),
    row(ToggleWord, Panel, &["alt+w"]),
    row(ToggleRegex, Panel, &["alt+r"]),
    row(ToggleCase, EditorOrFind, &["alt+c"]),
    row(ToggleWord, EditorOrFind, &["alt+w"]),
    row(ToggleRegex, EditorOrFind, &["alt+r"]),
    row(FindInFiles, Global, &["ctrl+shift+f"]),
    row(ReplaceInFiles, Global, &["ctrl+shift+r"]),
    row(ReplaceAllInFiles, Panel, &["ctrl+alt+enter"]),
    row(NextResult, Global, &["f4"]),
    row(PreviousResult, Global, &["shift+f4"]),
    row(QuickOpen, Global, &["ctrl+p"]),
    row(GoToSymbol, Global, &["ctrl+shift+o"]),
    row(GoBack, Global, &["alt+left"]),
    row(GoForward, Global, &["alt+right"]),
    // 文件与工作区
    row(NewFile, Global, &["ctrl+n"]),
    row(NewWindow, Global, &["ctrl+shift+n"]),
    row(OpenFile, Global, &["ctrl+o"]),
    row(Save, Global, &["ctrl+s"]),
    row(SaveAs, Global, &["ctrl+shift+s"]),
    row(SaveAll, Global, &["ctrl+alt+s"]),
    row(CloseTab, Global, &["ctrl+w"]),
    row(SwitchNote, Global, &["ctrl+tab"]),
    row(SwitchNoteBack, Global, &["ctrl+shift+tab"]),
    row(CloseWindow, Global, &["ctrl+shift+w"]),
    row(ReopenClosed, Global, &["ctrl+shift+t"]),
    row(RenameFile, Tree, &["f2"]),
    row(DeleteFile, Tree, &["delete"]),
    row(DeleteFilePermanently, Tree, &["shift+delete"]),
    row(OpenSelected, Tree, &["enter"]),
    row(PreviewSelected, Tree, &["space"]),
    row(FindInFolder, Tree, &["ctrl+shift+f"]),
    // 视图与窗口
    row(Settings, Global, &["ctrl+,"]),
    row(ToggleSidebar, Global, &["ctrl+\\"]),
    row(ShowFiles, Global, &["ctrl+shift+e"]),
    row(ShowOutline, Global, &["ctrl+alt+l"]),
    row(IncreaseFontSize, Global, &["ctrl+="]),
    row(DecreaseFontSize, Global, &["ctrl+-"]),
    row(ResetFontSize, Global, &["ctrl+alt+0"]),
    row(ZoomIn, Global, &["ctrl+shift+=", "ctrl+numpad_add"]),
    row(ZoomOut, Global, &["ctrl+shift+-", "ctrl+numpad_subtract"]),
    row(ResetZoom, Global, &["ctrl+shift+0", "ctrl+numpad0"]),
    row(SplitRight, Global, &["ctrl+alt+\\"]),
    row(ToggleWordWrap, Global, &["alt+z"]),
    row(RecordKeys, KeysPage, &["alt+k"]),
];
