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

    /// Keys that go somewhere with ⌥, which would type a character like "∂" where there is a caret.
    static let jumpKeys = placeKeys + [diaryKey]
    private static let placeKeys = Library.Tab.allCases.indices.map { Character("\($0 + 1)") }
    private static let diaryKey: Character = "d"

    private var writes: Bool { library.current?.isPage == false && desk.sheet == nil }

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
            ForEach(Array(zip(Self.placeKeys, Library.Tab.allCases)), id: \.1) { key, tab in
                Button(tab.title) { jump(key) }.keyboardShortcut(KeyEquivalent(key), modifiers: .option)
            }
            Button("今天的日記") { jump(Self.diaryKey) }
                .keyboardShortcut(KeyEquivalent(Self.diaryKey), modifiers: .option)
            Button("前一天") { turn(by: -1) }.keyboardShortcut(.leftArrow, modifiers: [.command, .option])
            Button("後一天") { turn(by: 1) }.keyboardShortcut(.rightArrow, modifiers: [.command, .option])
        }
    }

    func jump(_ key: Character) {
        if key == Self.diaryKey {
            leave { library.open(day: .now) }
        } else if let index = Self.placeKeys.firstIndex(of: key) {
            leave { library.go(to: Library.Tab.allCases[index]) }
        }
    }

    private func find(_ action: Desk.NoteAction) {
        if writes { desk.noteAction = action }
    }

    /// Goes to another day while one is on screen.
    private func turn(by days: Int) {
        if let day = library.place.day, library.document == nil, !library.isSearching {
            leave { library.open(day: Day.adding(days, to: day)) }
        }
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
