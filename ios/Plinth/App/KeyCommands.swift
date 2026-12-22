import SwiftUI

/// The shortcuts of a hardware keyboard: those of the desktop app with ⌘ for Ctrl and ⌥ for Alt, where
/// iPadOS does not keep them for itself. Holding ⌘ lists them. Those for formatting belong to
/// `MarkdownTextView`. None is ever disabled: the system learns of that too late, and the first press on
/// a new screen would do nothing.
struct KeyCommands: Commands {
    let library: Library
    let capture: Capture
    let desk: Desk
    let history: History
    let appearance: Appearance

    private var writes: Bool { library.document?.isPage == false && desk.sheet == nil }

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button("新增筆記") { HeldKey.once("n") { leave { library.create(in: capture.folder, onItsOwn: true) } } }
                .keyboardShortcut("n")
            Button("快速記下") { if !capture.isOpen { capture.open() } }
                .keyboardShortcut(.space, modifiers: [.command, .shift])
        }
        CommandGroup(replacing: .appSettings) {
            Button("設定") { desk.sheet = .settings }.keyboardShortcut(",")
        }
        CommandGroup(after: .pasteboard) {
            Button("在筆記中尋找") { find(.find) }.keyboardShortcut("f")
            Button("尋找與取代") { find(.replace) }.keyboardShortcut("f", modifiers: [.command, .option])
        }
        // ⌘P would be for printing otherwise.
        CommandGroup(replacing: .printItem) {
            Button("搜尋所有筆記") { leave { library.search() } }.keyboardShortcut("p")
        }
        CommandGroup(replacing: .sidebar) {
            Button("側邊欄") { HeldKey.once("\\") { if desk.isWide { desk.toggleSidebar() } } }.keyboardShortcut("\\")
            Button("大綱") { HeldKey.once("l") { if desk.isWide, writes { desk.toggleOutline() } } }
                .keyboardShortcut("l", modifiers: [.command, .option])
            Divider()
            Button("放大文字") { resize(by: 1) }.keyboardShortcut("=")
            Button("縮小文字") { resize(by: -1) }.keyboardShortcut("-")
        }
        CommandMenu("前往") {
            Button("返回") { leave { history.back() } }.keyboardShortcut("[")
            Button("往前") { leave { history.forward() } }.keyboardShortcut("]")
            Divider()
            ForEach(Array(Library.Tab.allCases.enumerated()), id: \.element) { index, tab in
                Button(tab.title) { leave { library.go(to: tab) } }
                    .keyboardShortcut(KeyEquivalent(Character("\(index + 1)")), modifiers: .option)
            }
            Button("今天的日記") { leave { library.open(day: .now, .diary) } }.keyboardShortcut("d", modifiers: .option)
            Button("前一天") { turn(by: -1) }.keyboardShortcut(.leftArrow, modifiers: [.command, .option])
            Button("後一天") { turn(by: 1) }.keyboardShortcut(.rightArrow, modifiers: [.command, .option])
        }
    }

    private func find(_ action: Desk.NoteAction) {
        if writes { desk.noteAction = action }
    }

    /// The day on screen.
    private var day: Date? { library.document.flatMap { Day.date(of: $0.path) } }

    private func turn(by days: Int) {
        if let day { leave { library.open(day: Day.adding(days, to: day)) } }
    }

    private func resize(by step: Double) {
        let size = appearance.textSize + step
        if Appearance.sizes.contains(size) { appearance.textSize = size }
    }

    /// What stands in front of the screens goes away first.
    private func leave(for action: () -> Void) {
        if capture.isOpen { capture.close() }
        desk.sheet = nil
        action()
    }
}
