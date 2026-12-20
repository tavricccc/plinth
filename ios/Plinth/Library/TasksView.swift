import SwiftUI

/// Unfinished tasks of all notes on one screen.
struct TasksView: View {
    static let zoomID = "#tasks"

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// Tasks on screen. What was ticked off here stays until the screen is left.
    @State private var shown: [OpenTask] = []
    @State private var done: Set<String> = []
    @State private var draft = ""
    @FocusState private var isWriting: Bool

    private var groups: [(note: String, tasks: [OpenTask])] {
        var order: [String] = []
        for task in shown where !order.contains(task.note) { order.append(task.note) }
        return order.map { note in
            (note, shown.filter { $0.note == note }.sorted { $0.location < $1.location })
        }
    }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 22) {
                ForEach(groups, id: \.note) { group in
                    VStack(alignment: .leading, spacing: 8) {
                        Button { library.open(group.note) } label: {
                            Text(Vault.displayName(of: group.note))
                                .font(.interface(15, bold: true, style: .subheadline))
                                .foregroundStyle(theme.textMuted.color)
                                .lineLimit(1)
                                .frame(minHeight: 32)
                                .contentShape(.rect)
                        }
                        .buttonStyle(PressStyle())
                        .padding(.leading, 6)
                        VStack(spacing: 0) {
                            ForEach(group.tasks) { task in
                                row(task)
                                if task != group.tasks.last { Divider().padding(.leading, 52) }
                            }
                        }
                        .padding(.vertical, 4)
                        .paper(theme)
                    }
                }
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 12)
        }
        .scrollDismissesKeyboard(.interactively)
        .background { theme.frameBg.color.ignoresSafeArea() }
        .overlay {
            if shown.isEmpty { Text("沒有待辦").foregroundStyle(theme.textMuted.color) }
        }
        .safeAreaInset(edge: .bottom) { field }
        .navigationTitle("待辦")
        .navigationBarTitleDisplayMode(.large)
        .sensoryFeedback(.impact(weight: .light), trigger: done)
        .onAppear {
            done = []
            shown = library.tasks
        }
        .onChange(of: library.tasks) { withAnimation(.glide) { update() } }
    }

    private func row(_ task: OpenTask) -> some View {
        let isDone = done.contains(task.id)
        return HStack(alignment: .top, spacing: 0) {
            Button { toggle(task) } label: {
                ZStack {
                    Circle().fill(isDone ? theme.ink : .clear)
                    Circle().strokeBorder(isDone ? theme.ink : theme.textDim.color, lineWidth: 1.5)
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .bold))
                        .foregroundStyle(theme.onInk)
                        .scaleEffect(isDone ? 1 : 0.4)
                        .opacity(isDone ? 1 : 0)
                }
                .frame(width: 23, height: 23)
                .frame(width: 52, height: 48)
                .contentShape(.rect)
            }
            .buttonStyle(PressStyle(scale: 0.86))
            .accessibilityLabel(isDone ? "已完成" : "未完成")
            .accessibilityValue(task.text)
            Button { library.open(task.note, at: task.location) } label: {
                Text(task.text)
                    .font(.interface(17))
                    .foregroundStyle(isDone ? theme.textDim.color : theme.text.color)
                    .strikethrough(isDone)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .padding(.trailing, 16)
        }
        .animation(.quick, value: isDone)
    }

    /// New tasks go into the note of today.
    private var field: some View {
        HStack(spacing: 10) {
            TextField("新增待辦", text: $draft)
                .font(.interface(17))
                .focused($isWriting)
                .submitLabel(.return)
                .onSubmit(add)
                .frame(minHeight: 50)
            if !draft.isEmpty {
                Button(action: add) {
                    Image(systemName: "arrow.up")
                        .font(.system(size: 15, weight: .bold))
                        .foregroundStyle(theme.onInk)
                        .frame(width: 34, height: 34)
                        .background(theme.ink, in: .circle)
                        .contentShape(.circle.inset(by: -6))
                }
                .accessibilityLabel("加入")
                .transition(reduceMotion ? .opacity : .scale.combined(with: .opacity))
            }
        }
        .padding(.leading, 20)
        .padding(.trailing, 8)
        .floating(theme, radius: 25)
        .padding(.horizontal, 16)
        .padding(.bottom, 8)
        .animation(.quick, value: draft.isEmpty)
    }

    private func add() {
        let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        library.addTask(text)
        draft = ""
        isWriting = true
    }

    private func toggle(_ task: OpenTask) {
        if done.remove(task.id) == nil { done.insert(task.id) }
        library.toggle(task)
    }

    private func update() {
        let open = Dictionary(library.tasks.map { ($0.id, $0) }) { first, _ in first }
        let kept = shown.compactMap { open[$0.id] ?? (done.contains($0.id) ? $0 : nil) }
        let known = Set(kept.map(\.id))
        shown = library.tasks.filter { !known.contains($0.id) } + kept
    }
}
