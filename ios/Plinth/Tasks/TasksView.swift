import SwiftUI

/// The tasks of all notes by when they are due. The tags on top narrow them down.
struct TasksView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    @State private var tag: String?
    /// Ticked off here; they stay until the screen is left.
    @State private var ticked: Set<String> = []

    private var sections: [(title: String, todos: [Todo])] {
        let shown = library.todos.filter { todo in
            (!todo.isDone || ticked.contains(todo.id)) && tag.map(todo.tags.contains) ?? true
        }
        let tomorrow = Day.adding(1, to: .now)
        let all = [
            ("今天", shown.filter { $0.day.map { $0 < tomorrow } ?? false }.byDay),
            ("接下來", shown.filter { $0.day.map { $0 >= tomorrow } ?? false }.byDay),
            ("沒有日期", shown.filter { $0.day == nil }),
        ]
        return all.filter { !$0.1.isEmpty }
    }

    var body: some View {
        let sections = sections
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 18, pinnedViews: []) {
                if !library.tags.isEmpty { tags }
                ForEach(sections, id: \.title) { section in
                    VStack(alignment: .leading, spacing: 0) {
                        Text(section.title)
                            .font(.interface(14, bold: true, style: .subheadline))
                            .foregroundStyle(theme.textMuted.color)
                            .padding(.leading, 12)
                            .padding(.bottom, 2)
                            .accessibilityAddTraits(.isHeader)
                        ForEach(section.todos) { todo in
                            TodoRow(todo: todo) { toggle(todo) }.padding(.trailing, 12)
                        }
                    }
                }
            }
            .padding(.horizontal, 10)
            .padding(.bottom, 12)
            .animation(.glide, value: sections.map { $0.todos.map(\.id) })
        }
        .background { theme.frameBg.color.ignoresSafeArea() }
        .overlay {
            if sections.isEmpty, library.isLoaded {
                Text("沒有待辦").foregroundStyle(theme.textMuted.color)
            }
        }
        .endsAboveTabs()
        .navigationTitle("待辦")
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button("搜尋", systemImage: "magnifyingglass") { library.isSearching = true }
                if library.notes.contains(where: { $0.id == Todo.inbox }) {
                    Menu("更多", systemImage: "ellipsis") {
                        Button("打開「\(Vault.stem(of: Todo.inbox))」筆記", systemImage: "doc.text") {
                            library.open(Todo.inbox)
                        }
                    }
                }
            }
        }
        .sensoryFeedback(.impact(weight: .light), trigger: ticked)
        .onDisappear { ticked = [] }
        .onChange(of: library.tags) { if let tag, !library.tags.contains(tag) { self.tag = nil } }
    }

    private var tags: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                chip("全部", isOn: tag == nil) { tag = nil }
                ForEach(library.tags, id: \.self) { name in
                    chip(name, isOn: tag == name) { tag = tag == name ? nil : name }
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 4)
        }
        .scrollClipDisabled()
    }

    private func chip(_ title: String, isOn: Bool, choose: @escaping () -> Void) -> some View {
        Button { withAnimation(.quick) { choose() } } label: { Chip(title: title, isOn: isOn) }
            .buttonStyle(PressStyle(scale: 0.94))
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private func toggle(_ todo: Todo) {
        if todo.isDone { ticked.remove(todo.id) } else { ticked.insert(todo.id) }
        library.toggle(todo)
    }
}

/// Something small that can be on or off.
struct Chip: View {
    let title: String
    var symbol: String?
    let isOn: Bool
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 6) {
            if let symbol { Image(systemName: symbol).font(.system(size: 14, weight: .medium)) }
            Text(title).font(.interface(15, bold: isOn, style: .subheadline))
        }
        .lineLimit(1)
        .foregroundStyle(isOn ? theme.accent.text.color : theme.text.color)
        .padding(.horizontal, 14)
        .frame(minHeight: 36)
        .background(isOn ? theme.accent.soft.color : theme.popupBg.color, in: .rect(cornerRadius: 12))
        .overlay {
            RoundedRectangle(cornerRadius: 12).strokeBorder(isOn ? .clear : theme.border.color, lineWidth: 0.75)
        }
        .contentShape(.rect.inset(by: -4))
    }
}
