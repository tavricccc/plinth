import SwiftUI

/// The tasks of all notes by when they are due, and below them those that are done. The tags on top
/// narrow them down.
struct TasksView: View {
    @Environment(Library.self) private var library
    @Environment(Desk.self) private var desk
    @Environment(\.theme) private var theme

    @State private var tag: String?
    /// Counts the taps on a box, for the feedback.
    @State private var ticks = 0
    @AppStorage("showsDoneTasks") private var showsDone = true

    /// Those with a date first, the earliest on top.
    private var open: [Todo] { library.todos.filter { !$0.isDone && isChosen($0) }.byDay }

    /// The latest on top, and those without a date last.
    private var done: [Todo] {
        let done = library.todos.filter { $0.isDone && isChosen($0) }
        return done.filter { $0.day != nil }.byDay.reversed() + done.filter { $0.day == nil }
    }

    private func isChosen(_ todo: Todo) -> Bool { tag.map(todo.tags.contains) ?? true }

    var body: some View {
        let (open, done) = (open, done)
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 4) {
                if !library.tags.isEmpty { tags.padding(.bottom, 10) }
                rows(open)
                if !done.isEmpty {
                    header(done.count).padding(.top, open.isEmpty ? 0 : 12)
                    if showsDone { rows(done) }
                }
            }
            .padding(.horizontal, 10)
            .padding(.bottom, 12)
            .animation(.glide, value: open.map(\.id))
            .column()
        }
        .softTopEdge()
        .background { theme.frameBg.color.ignoresSafeArea() }
        .overlay {
            if open.isEmpty, done.isEmpty, library.isLoaded {
                EmptyMessage("沒有待辦", symbol: "checkmark.square")
            }
        }
        .endsAboveTabs()
        .navigationTitle("待辦")
        .navigationBarTitleDisplayMode(desk.isWide ? .inline : .large)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if !desk.hasSidebar { Button("搜尋", systemImage: "magnifyingglass") { library.search() } }
                if library.notes.contains(where: { $0.id == Todo.inbox }) {
                    Menu("更多", systemImage: "ellipsis") {
                        Button("打開「\(Vault.stem(of: Todo.inbox))」筆記", systemImage: "doc.text") {
                            library.open(Todo.inbox)
                        }
                    }
                }
            }
        }
        .sensoryFeedback(.impact(weight: .light), trigger: ticks)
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

    private func rows(_ todos: [Todo]) -> some View {
        ForEach(todos, id: \.row) { todo in
            TodoRow(todo: todo) {
                ticks += 1
                library.toggle(todo)
            }
            .padding(.trailing, 12)
        }
    }

    private func header(_ count: Int) -> some View {
        Button { withAnimation(.glide) { showsDone.toggle() } } label: {
            HStack(spacing: 0) {
                Image(systemName: "chevron.right").font(.system(size: 11, weight: .semibold))
                    .rotationEffect(.degrees(showsDone ? 90 : 0))
                    .frame(width: 44, height: 44)
                Text("已完成 \(count)").interfaceFont(13, style: .subheadline)
                Spacer(minLength: 0)
            }
            .foregroundStyle(theme.textMuted.color)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityValue(showsDone ? "已展開" : "已收合")
    }
}

private extension Todo {
    /// Another row once it is done: one that moves to the other section keeps an old box.
    var row: String { isDone ? "done \(id)" : id }
}
