import SwiftUI

/// The way around the app beside everything else in a wide window, on the ground.
struct Sidebar: View {
    @Environment(Library.self) private var library
    @Environment(Desk.self) private var desk
    @Environment(\.theme) private var theme
    @State private var dialogs = ItemDialogs()

    private static let recentCount = 5

    /// Days and the inbox have places of their own.
    private var recent: [Note] {
        library.notes.filter { $0.isOwn && !library.pinned.contains($0.id) }.prefix(Self.recentCount).map { $0 }
    }

    private var pinned: [Note] { library.notes.filter { library.pinned.contains($0.id) } }

    var body: some View {
        let (pinned, recent) = (pinned, recent)
        VStack(spacing: 0) {
            HStack(spacing: 6) {
                search
                HeadButton("隱藏側邊欄", "sidebar.leading") { desk.toggleSidebar() }
            }
            .padding(.top, 8)
            .padding(.bottom, 12)
            ScrollView {
                VStack(alignment: .leading, spacing: 1) {
                    ForEach(Library.Tab.allCases, id: \.self, content: place)
                    if !pinned.isEmpty {
                        SidebarHeading(title: "釘選")
                        ForEach(pinned, content: noteRow)
                    }
                    if !recent.isEmpty {
                        SidebarHeading(title: "最近的筆記")
                        ForEach(recent, content: noteRow)
                    }
                }
                .padding(.bottom, 12)
                .animation(.glide, value: (pinned + recent).map(\.id))
            }
            .scrollBounceBehavior(.basedOnSize)
            HeadButton("設定", "slider.horizontal.3") { desk.sheet = .settings }
                .frame(maxWidth: .infinity, alignment: .trailing)
                .padding(.vertical, 4)
        }
        .padding(.horizontal, 12)
        .frame(width: desk.sidebar)
        .ignoresSafeArea(.keyboard)
        .itemDialogs($dialogs)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("sidebar")
    }

    private var search: some View {
        let isOn = library.isSearching && library.document == nil
        return Button { jump { library.search() } } label: {
            HStack(spacing: 11) {
                Image(systemName: "magnifyingglass").font(.system(size: 15, weight: .regular)).frame(width: 22)
                Text("搜尋").interfaceFont(15, style: .subheadline)
                Spacer(minLength: 0)
            }
            .foregroundStyle(isOn ? theme.accent.text.color : theme.textMuted.color)
            .padding(.horizontal, 12)
            .frame(minHeight: 44)
            .background(theme.wash, in: Leaf.row)
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.98))
        .contentShape(.hoverEffect, Leaf.row)
        .hoverEffect(.highlight)
        .accessibilityLabel("搜尋")
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private func place(_ tab: Library.Tab) -> some View {
        SidebarRow(
            title: tab.title, symbol: tab.symbol,
            count: tab == .tasks ? library.todos.due(on: .now).count(where: { !$0.isDone }) : 0,
            isOn: library.tab == tab && !library.isSearching
        ) { jump { library.go(to: tab) } }
    }

    private func noteRow(_ note: Note) -> some View {
        SidebarRow(title: note.name) { jump { library.open(note.id) } }
            .accessibilityAddTraits(library.document?.path == note.id ? .isSelected : [])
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
