//! Plinth 默认写作快捷键表（跨 macOS、Windows 与 Linux）。
//!
//! 每行是一个命令在一个生效范围内的键，分 macOS 和 Windows/Linux 两列；Linux 上与 Windows
//! 不同的键另列在 [`DEFAULT_LINUX`]。

use super::*;

/// 键位表中的一行：命令 `action` 在 `when` 范围内的键，`mac` 是 macOS 上的，`pc` 是其他系统上的。
pub(super) struct PresetRow {
    action: Action,
    when: When,
    mac: &'static [&'static str],
    pc: &'static [&'static str],
}

/// 返回键位表中的一行（见 [`PresetRow`]）。
const fn row(
    action: Action,
    when: When,
    mac: &'static [&'static str],
    pc: &'static [&'static str],
) -> PresetRow {
    PresetRow {
        action,
        when,
        mac,
        pc,
    }
}

use Action::*;
use When::*;

/// 返回 Plinth 在 `os` 上的默认绑定表，生效范围小的绑定在前（见 [`lookup`]）。
pub fn default_bindings(os: Os) -> Vec<Binding> {
    let mut out = Vec::new();
    for row in DEFAULT {
        let keys = match os {
            Os::Mac => row.mac,
            Os::Linux => DEFAULT_LINUX
                .iter()
                .find(|l| l.action == row.action && l.when == row.when)
                .map_or(row.pc, |l| l.pc),
            Os::Windows => row.pc,
        };
        for key in keys {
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

/// Plinth 默认写作快捷键。
pub(super) const DEFAULT: &[PresetRow] = &[
    // 写作与格式
    row(
        QuickCapture,
        Global,
        &["shift+cmd+space"],
        &["ctrl+shift+space"],
    ),
    row(OpenHome, Global, &["alt+1"], &["alt+1"]),
    row(OpenCalendar, Global, &["alt+2"], &["alt+2"]),
    row(OpenTasks, Global, &["alt+3"], &["alt+3"]),
    row(OpenTodayDiary, Global, &["alt+d"], &["alt+d"]),
    row(PrevDay, Global, &["ctrl+alt+left"], &["ctrl+alt+left"]),
    row(NextDay, Global, &["ctrl+alt+right"], &["ctrl+alt+right"]),
    row(
        ToggleDayPart,
        Global,
        &["ctrl+alt+up", "ctrl+alt+down"],
        &["ctrl+alt+up", "ctrl+alt+down"],
    ),
    row(MarkdownSourceMode, Editor, &["cmd+/"], &["ctrl+/"]),
    row(MarkdownHeading1, Markdown, &["cmd+1"], &["ctrl+1"]),
    row(MarkdownHeading2, Markdown, &["cmd+2"], &["ctrl+2"]),
    row(MarkdownHeading3, Markdown, &["cmd+3"], &["ctrl+3"]),
    row(MarkdownHeading4, Markdown, &["cmd+4"], &["ctrl+4"]),
    row(MarkdownHeading5, Markdown, &["cmd+5"], &["ctrl+5"]),
    row(MarkdownHeading6, Markdown, &["cmd+6"], &["ctrl+6"]),
    row(MarkdownParagraph, Markdown, &["cmd+0"], &["ctrl+0"]),
    row(MarkdownBold, Markdown, &["cmd+b"], &["ctrl+b"]),
    row(MarkdownItalic, Markdown, &["cmd+i"], &["ctrl+i"]),
    row(MarkdownCode, Markdown, &["cmd+e"], &["ctrl+e"]),
    row(
        MarkdownStrikethrough,
        Markdown,
        &["shift+cmd+x"],
        &["ctrl+shift+x"],
    ),
    row(
        MarkdownHighlight,
        Markdown,
        &["shift+cmd+h"],
        &["ctrl+shift+h"],
    ),
    row(MarkdownQuote, Markdown, &["alt+cmd+q"], &["ctrl+shift+q"]),
    row(
        MarkdownOrderedList,
        Markdown,
        &["alt+cmd+o"],
        &["ctrl+alt+o"],
    ),
    row(
        MarkdownBulletList,
        Markdown,
        &["alt+cmd+u"],
        &["ctrl+alt+u"],
    ),
    row(
        MarkdownToggleTask,
        Markdown,
        &["alt+cmd+x"],
        &["ctrl+alt+x"],
    ),
    row(MarkdownCodeBlock, Markdown, &["alt+cmd+c"], &["ctrl+alt+c"]),
    row(MarkdownMathBlock, Markdown, &["alt+cmd+b"], &["ctrl+alt+b"]),
    row(MarkdownTable, Markdown, &["alt+cmd+t"], &["ctrl+alt+t"]),
    row(MarkdownLink, Markdown, &["cmd+k"], &["ctrl+k"]),
    row(MarkdownImage, Markdown, &["ctrl+cmd+i"], &["ctrl+shift+i"]),
    row(MarkdownFocusMode, Markdown, &["f8"], &["f8"]),
    row(MarkdownTypewriterMode, Markdown, &["f9"], &["f9"]),
    row(
        MarkdownPastePlain,
        Markdown,
        &["shift+cmd+v"],
        &["ctrl+shift+v"],
    ),
    row(
        MarkdownCopy,
        Markdown,
        &["alt+shift+cmd+c"],
        &["ctrl+alt+shift+c"],
    ),
    // 编辑
    row(Undo, Editor, &["cmd+z"], &["ctrl+z"]),
    row(Redo, Editor, &["shift+cmd+z"], &["ctrl+y", "ctrl+shift+z"]),
    row(Cut, Editor, &["cmd+x"], &["ctrl+x"]),
    row(Copy, Editor, &["cmd+c"], &["ctrl+c"]),
    row(Copy, Tree, &["cmd+c"], &["ctrl+c"]),
    row(Paste, Global, &["cmd+v"], &["ctrl+v"]),
    row(SelectAll, Editor, &["cmd+a"], &["ctrl+a"]),
    row(DeleteLine, Editor, &["shift+cmd+k"], &["ctrl+shift+k"]),
    row(IndentLines, Editor, &["cmd+]"], &["ctrl+]"]),
    row(OutdentLines, Editor, &["cmd+["], &["ctrl+["]),
    row(MoveLinesUp, Editor, &["alt+up"], &["alt+up"]),
    row(MoveLinesDown, Editor, &["alt+down"], &["alt+down"]),
    row(CopyLinesUp, Editor, &["shift+alt+up"], &["shift+alt+up"]),
    row(
        CopyLinesDown,
        Editor,
        &["shift+alt+down"],
        &["shift+alt+down"],
    ),
    // 多光标与书签（只在显示源码时可用）
    row(AddCursorAbove, Editor, &["alt+cmd+up"], &["ctrl+alt+up"]),
    row(
        AddCursorBelow,
        Editor,
        &["alt+cmd+down"],
        &["ctrl+alt+down"],
    ),
    row(AddNextOccurrence, Editor, &["cmd+d"], &["ctrl+d"]),
    // `Ctrl+K` 是「链接」，不能再当两步组合键的第一步。
    row(
        SkipToNextOccurrence,
        Editor,
        &["shift+cmd+d"],
        &["ctrl+shift+d"],
    ),
    row(
        SelectAllOccurrences,
        Editor,
        &["shift+cmd+l"],
        &["ctrl+shift+l"],
    ),
    row(
        AddCursorsToLineEnds,
        Editor,
        &["shift+alt+i"],
        &["shift+alt+i"],
    ),
    row(RemoveSecondaryCursors, Editor, &["escape"], &["escape"]),
    row(CursorUndo, Editor, &["cmd+u"], &["ctrl+u"]),
    row(CursorRedo, Editor, &["shift+cmd+u"], &["ctrl+shift+u"]),
    row(ToggleBookmark, Editor, &["cmd+f2"], &["ctrl+f2"]),
    row(NextBookmark, Editor, &["f2"], &["f2"]),
    row(PreviousBookmark, Editor, &["shift+f2"], &["shift+f2"]),
    row(
        ClearBookmarks,
        Editor,
        &["shift+cmd+f2"],
        &["ctrl+shift+f2"],
    ),
    // 查找与导航
    row(Find, Global, &["cmd+f"], &["ctrl+f"]),
    row(Replace, Global, &["alt+cmd+f"], &["ctrl+h"]),
    row(FindNext, EditorOrFind, &["cmd+g", "f3"], &["f3"]),
    row(
        FindPrevious,
        EditorOrFind,
        &["shift+cmd+g", "shift+f3"],
        &["shift+f3"],
    ),
    row(
        ReplaceOne,
        EditorOrFind,
        &["shift+cmd+1"],
        &["ctrl+shift+1"],
    ),
    row(
        ReplaceAll,
        EditorOrFind,
        &["alt+cmd+enter"],
        &["ctrl+alt+enter"],
    ),
    row(ReplaceAll, ReplaceInput, &["cmd+enter"], &[]),
    row(ToggleCase, Panel, &["alt+cmd+c"], &["alt+c"]),
    row(ToggleWord, Panel, &["alt+cmd+w"], &["alt+w"]),
    row(ToggleRegex, Panel, &["alt+cmd+r"], &["alt+r"]),
    row(ToggleCase, EditorOrFind, &["alt+cmd+c"], &["alt+c"]),
    row(ToggleWord, EditorOrFind, &["alt+cmd+w"], &["alt+w"]),
    row(ToggleRegex, EditorOrFind, &["alt+cmd+r"], &["alt+r"]),
    row(FindInFiles, Global, &["shift+cmd+f"], &["ctrl+shift+f"]),
    row(
        ReplaceInFiles,
        Global,
        &["alt+shift+cmd+f"],
        &["ctrl+shift+r"],
    ),
    row(
        ReplaceAllInFiles,
        Panel,
        &["alt+cmd+enter"],
        &["ctrl+alt+enter"],
    ),
    row(NextResult, Global, &["f4"], &["f4"]),
    row(PreviousResult, Global, &["shift+f4"], &["shift+f4"]),
    row(QuickOpen, Global, &["cmd+p"], &["ctrl+p"]),
    row(GoToSymbol, Global, &["shift+cmd+o"], &["ctrl+shift+o"]),
    row(GoBack, Global, &["alt+cmd+left"], &["alt+left"]),
    row(GoForward, Global, &["alt+cmd+right"], &["alt+right"]),
    // 文件与工作区
    row(NewFile, Global, &["cmd+n"], &["ctrl+n"]),
    row(NewWindow, Global, &["shift+cmd+n"], &["ctrl+shift+n"]),
    row(OpenFile, Global, &["cmd+o"], &["ctrl+o"]),
    row(Save, Global, &["cmd+s"], &["ctrl+s"]),
    row(SaveAs, Global, &["shift+cmd+s"], &["ctrl+shift+s"]),
    row(SaveAll, Global, &["alt+cmd+s"], &["ctrl+alt+s"]),
    row(CloseTab, Global, &["cmd+w"], &["ctrl+w"]),
    row(SwitchNote, Global, &["ctrl+tab"], &["ctrl+tab"]),
    row(
        SwitchNoteBack,
        Global,
        &["ctrl+shift+tab"],
        &["ctrl+shift+tab"],
    ),
    row(CloseWindow, Global, &["shift+cmd+w"], &["ctrl+shift+w"]),
    row(ReopenClosed, Global, &["shift+cmd+t"], &["ctrl+shift+t"]),
    row(Quit, Global, &["cmd+q"], &[]),
    row(RenameFile, Tree, &["enter"], &["f2"]),
    row(DeleteFile, Tree, &["cmd+backspace", "delete"], &["delete"]),
    row(
        DeleteFilePermanently,
        Tree,
        &["alt+cmd+backspace"],
        &["shift+delete"],
    ),
    row(OpenSelected, Tree, &["cmd+down"], &["enter"]),
    row(PreviewSelected, Tree, &["space"], &["space"]),
    row(FindInFolder, Tree, &["shift+cmd+f"], &["ctrl+shift+f"]),
    // 视图与窗口
    row(Settings, Global, &["cmd+,"], &["ctrl+,"]),
    row(ToggleSidebar, Global, &["cmd+\\"], &["ctrl+\\"]),
    row(ShowFiles, Global, &["shift+cmd+e"], &["ctrl+shift+e"]),
    row(ShowOutline, Global, &["alt+cmd+l"], &["ctrl+alt+l"]),
    row(IncreaseFontSize, Global, &["cmd+="], &["ctrl+="]),
    row(DecreaseFontSize, Global, &["cmd+-"], &["ctrl+-"]),
    row(ResetFontSize, Global, &["alt+cmd+0"], &["ctrl+alt+0"]),
    row(
        ZoomIn,
        Global,
        &["shift+cmd+=", "cmd+numpad_add"],
        &["ctrl+shift+=", "ctrl+numpad_add"],
    ),
    row(
        ZoomOut,
        Global,
        &["shift+cmd+-", "cmd+numpad_subtract"],
        &["ctrl+shift+-", "ctrl+numpad_subtract"],
    ),
    row(
        ResetZoom,
        Global,
        &["shift+cmd+0", "cmd+numpad0"],
        &["ctrl+shift+0", "ctrl+numpad0"],
    ),
    row(SplitRight, Global, &["alt+cmd+\\"], &["ctrl+alt+\\"]),
    row(ToggleWordWrap, Global, &["alt+z"], &["alt+z"]),
    row(RecordKeys, KeysPage, &["alt+cmd+k"], &["alt+k"]),
];

/// Linux 上与 Windows 不同的键。
pub(super) const DEFAULT_LINUX: &[PresetRow] = &[row(Quit, Global, &[], &["ctrl+q"])];
