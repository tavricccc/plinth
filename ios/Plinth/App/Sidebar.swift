import SwiftUI

/// The way around the app beside everything else in a wide window, in the order of the desktop app.
struct Sidebar: View {
    @Environment(Library.self) private var library
    @Environment(Desk.self) private var desk
    @Environment(\.theme) private var theme
    @State private var dialogs = ItemDialogs()

    /// The folder on screen, or that of the open note.
    private var folder: String? {
        if let document = library.document, !document.isLocal { return Vault.folder(of: document.path) }
        return library.tab == .home && !library.isSearching ? library.folder : nil
    }

    var body: some View {
        let pinned = library.notes.filter { library.pinned.contains($0.id) }
        NavigationStack {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 1) {
                    SidebarRow(title: "搜尋", symbol: "magnifyingglass", isOn: library.isSearching && library.document == nil) {
                        jump { library.search() }
                    }
                    ForEach(Library.Tab.allCases, id: \.self, content: place)
                    if !pinned.isEmpty {
                        SidebarHeading(title: "釘選")
                        ForEach(pinned, content: noteRow)
                    }
                    SidebarHeading(title: "資料夾", symbol: "plus", action: "新增資料夾") { dialogs.naming = "" }
                    FolderTree(current: folder, isOnScreen: library.document == nil, dialogs: $dialogs, jump: jump)
                }
                .padding(.horizontal, 10)
                .padding(.bottom, 12)
                .animation(.glide, value: pinned.map(\.id))
            }
            .softTopEdge()
            .background { theme.frameBg.color.ignoresSafeArea() }
            .safeAreaInset(edge: .bottom, spacing: 0) { footer }
            .ignoresSafeArea(.keyboard)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) { SidebarButton() }
            }
        }
        .frame(width: desk.sidebar)
        .overlay(alignment: .trailing) {
            Rectangle().fill(theme.border.color).frame(width: 0.75).ignoresSafeArea()
        }
        .ignoresSafeArea(.keyboard)
        .itemDialogs($dialogs)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("sidebar")
    }

    private var footer: some View {
        VStack(spacing: 1) {
            SidebarRow(title: "最近刪除", symbol: "trash") { desk.sheet = .trash }
            SidebarRow(title: "設定", symbol: "gearshape") { desk.sheet = .settings }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .background { theme.frameBg.color.ignoresSafeArea() }
        .overlay(alignment: .top) { Rectangle().fill(theme.border.color).frame(height: 0.75) }
    }

    private func place(_ tab: Library.Tab) -> some View {
        let isOn = library.tab == tab && library.document == nil && !library.isSearching
            && (tab != .home || library.folder == nil)
        return SidebarRow(title: tab.title, symbol: isOn ? tab.chosenSymbol : tab.symbol, isOn: isOn) {
            jump { if tab == .home, !isOn { library.open(folder: nil) } else { library.go(to: tab) } }
        }
    }

    private func noteRow(_ note: Note) -> some View {
        SidebarRow(title: note.name, symbol: note.isPage ? "doc.richtext" : "doc.text", isOn: library.document?.path == note.id) {
            jump { library.open(note.id) }
        }
        .contextMenu {
            NoteActions(path: note.id, rename: { dialogs.renaming = note.id }, move: { dialogs.moving = [note.id] })
            Section { ShareMenu(path: note.id) { Vault.text(of: note.id) } }
        }
        .draggable(note.id)
    }

    /// What was chosen here is simply there, instead of coming in from one side.
    private func jump(_ action: () -> Void) {
        var transaction = Transaction()
        transaction.disablesAnimations = true
        withTransaction(transaction, action)
    }
}

/// Shows the sidebar or puts it away.
struct SidebarButton: View {
    @Environment(Desk.self) private var desk

    var body: some View {
        Button(desk.showsSidebar ? "隱藏側邊欄" : "顯示側邊欄", systemImage: "sidebar.leading") { desk.toggleSidebar() }
    }
}

extension View {
    /// Brings the sidebar back from any screen.
    func leadsToSidebar() -> some View { modifier(LeadsToSidebar()) }
}

private struct LeadsToSidebar: ViewModifier {
    @Environment(Desk.self) private var desk

    func body(content: Content) -> some View {
        content.toolbar {
            if desk.isWide, !desk.showsSidebar {
                ToolbarItem(placement: .topBarLeading) { SidebarButton() }
            }
        }
    }
}
