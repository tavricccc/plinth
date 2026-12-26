import SwiftUI

/// The open tasks of all notes by when they are due, and below them those that are done. The tags on
/// top narrow them down.
struct TasksView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    @State private var tag: String?
    /// Ticked off here; they stay where they are until one comes back to this screen.
    @State private var ticked: Set<String> = []
    @AppStorage("showsDoneTasks") private var showsDone = false

    private struct DueGroup: Identifiable {
        let title: String
        let todos: [Todo]
        var id: String { title }
    }

    private var chosen: [Todo] { library.todos.filter { todo in tag.map(todo.tags.contains) ?? true } }

    private func groups(of todos: [Todo]) -> [DueGroup] {
        let open = todos.filter { !$0.isDone || ticked.contains($0.id) }.byDay
        let today = Day.start(of: .now)
        return [
            DueGroup(title: "過了日期", todos: open.filter { $0.isLate() }),
            DueGroup(title: "今天", todos: open.filter { $0.day.map { Day.isSame($0, today) } == true }),
            DueGroup(title: "接下來", todos: open.filter { $0.day.map { Day.days(from: today, to: $0) > 0 } == true }),
            DueGroup(title: "沒有日期", todos: open.filter { $0.day == nil }),
        ].filter { !$0.todos.isEmpty }
    }

    /// The latest on top, and those without a date last.
    private func done(of todos: [Todo]) -> [Todo] {
        let done = todos.filter { $0.isDone && !ticked.contains($0.id) }
        return done.filter { $0.day != nil }.byDay.reversed() + done.filter { $0.day == nil }
    }

    var body: some View {
        let chosen = chosen
        let (groups, done) = (groups(of: chosen), done(of: chosen))
        VStack(spacing: 0) {
            head
            if !library.tags.isEmpty { tags }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(groups) { group in
                        PanelLabel(group.title).padding(.top, 8)
                        rows(group.todos, day: group.title == "今天" ? .now : nil)
                    }
                    if groups.isEmpty, library.isLoaded {
                        Text(done.isEmpty ? "沒有待辦" : "都做完了")
                            .interfaceFont(15).foregroundStyle(theme.textDim.color)
                            .padding(.leading, TodoRow.boxEdge)
                            .frame(minHeight: 60)
                    }
                    if !done.isEmpty {
                        header(done.count).padding(.top, 12)
                        if showsDone { rows(done, day: nil) }
                    }
                }
                .padding(.horizontal, 10)
                .padding(.bottom, 16)
                .animation(.glide, value: groups.flatMap(\.todos).map(\.id))
                .column(.leading)
            }
            .scrollDismissesKeyboard(.interactively)
            .safeAreaInset(edge: .bottom, spacing: 0) { EntryDock() }
        }
        .background { theme.editorBg.color.ignoresSafeArea() }
        .sensoryFeedback(.impact(weight: .light), trigger: ticked)
        .onAppear { ticked = [] }
        .onChange(of: library.tags) { if let tag, !library.tags.contains(tag) { self.tag = nil } }
    }

    private var head: some View {
        ScreenHead("待辦") {
            if library.notes.contains(where: { $0.id == Todo.inbox }) {
                Menu {
                    Button("打開「\(Vault.stem(of: Todo.inbox))」筆記", systemImage: "doc.text") { library.open(Todo.inbox) }
                } label: {
                    HeadLabel(symbol: "ellipsis")
                }
                .accessibilityLabel("更多")
            }
        }
    }

    private var tags: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                chip("全部", isOn: tag == nil) { tag = nil }
                ForEach(library.tags, id: \.self) { name in
                    chip("#" + name, isOn: tag == name) { tag = tag == name ? nil : name }
                }
            }
            .padding(.horizontal, PageMetrics.padding)
            .padding(.vertical, 5)
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("tags")
    }

    private func chip(_ title: String, isOn: Bool, choose: @escaping () -> Void) -> some View {
        Button { withAnimation(.quick) { choose() } } label: { Chip(title: title, isOn: isOn) }
            .buttonStyle(PressStyle(scale: 0.94))
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private func rows(_ todos: [Todo], day: Date?) -> some View {
        ForEach(todos) { todo in
            TodoRow(todo: todo, day: day) {
                if todo.isDone { ticked.remove(todo.id) } else { ticked.insert(todo.id) }
                library.toggle(todo)
            }
        }
    }

    private func header(_ count: Int) -> some View {
        Button { withAnimation(.glide) { showsDone.toggle() } } label: {
            HStack(spacing: 8) {
                Image(systemName: "chevron.right").font(.system(size: 11, weight: .semibold))
                    .rotationEffect(.degrees(showsDone ? 90 : 0))
                    .frame(width: 20, height: 44)
                Text("已完成 \(count)").interfaceFont(13, style: .footnote)
                Spacer(minLength: 0)
            }
            .padding(.leading, TodoRow.boxEdge)
            .foregroundStyle(theme.textMuted.color)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityValue(showsDone ? "已展開" : "已收合")
    }
}
