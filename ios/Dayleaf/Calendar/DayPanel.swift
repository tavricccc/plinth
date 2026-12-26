import SwiftUI

/// What there is to do on a day, and what was jotted down.
struct DayPanel: View {
    let day: Date
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        let thoughts = library.thoughts(on: day)
        VStack(alignment: .leading, spacing: 0) {
            PanelLabel("待辦")
            DayTodos(day: day, isBesideDiary: true)
            if !thoughts.isEmpty {
                PanelLabel("隨手記").padding(.top, 10)
                ForEach(thoughts) { ThoughtRow(thought: $0, day: day).transition(.opacity) }
            }
        }
        .animation(.glide, value: thoughts.map(\.id))
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("dayPanel")
    }
}

/// The same beside the diary, with the entry line at its end.
struct DaySide: View {
    let day: Date
    @Environment(Bars.self) private var bars
    @Environment(\.theme) private var theme

    var body: some View {
        ScrollView { DayPanel(day: day).padding(8) }
            .scrollBounceBehavior(.basedOnSize)
            .safeAreaInset(edge: .bottom, spacing: 0) {
                EntryLine(day: day).padding(10).measured(as: .entry, in: bars)
            }
            .background(theme.panel, in: Leaf.panel)
            .clipShape(Leaf.panel)
            .padding(.trailing, 14)
            .padding(.top, 4)
            .padding(.bottom, 8)
    }
}

/// What the rows below have in common.
struct PanelLabel: View {
    let title: String
    @Environment(\.theme) private var theme

    init(_ title: String) { self.title = title }

    var body: some View {
        Text(title).interfaceFont(13, style: .footnote).foregroundStyle(theme.textMuted.color)
            .padding(.leading, TodoRow.boxEdge)
            .frame(minHeight: 32)
            .accessibilityAddTraits(.isHeader)
    }
}

/// The tasks of a day.
struct DayTodos: View {
    let day: Date
    /// Those in the diary itself are left out where it is on screen.
    var isBesideDiary = false
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    /// Ticked off here; they stay where they are until another day is shown.
    @State private var ticked: Set<String> = []

    var body: some View {
        let path = Day.path(for: day)
        let todos = library.todos.due(on: day, keeping: ticked).filter { !isBesideDiary || $0.note != path }
        VStack(alignment: .leading, spacing: 0) {
            ForEach(todos) { todo in
                TodoRow(todo: todo, day: day) {
                    if todo.isDone { ticked.remove(todo.id) } else { ticked.insert(todo.id) }
                    library.toggle(todo)
                }
            }
            if todos.isEmpty, library.isLoaded {
                Text(Day.isSame(day, .now) ? "沒有要做的事" : "這天沒有待辦")
                    .interfaceFont(15).foregroundStyle(theme.textDim.color)
                    .padding(.leading, TodoRow.boxEdge)
                    .frame(minHeight: 44)
            }
        }
        .animation(.glide, value: todos.map(\.id))
        .sensoryFeedback(.impact(weight: .light), trigger: ticked)
        .onChange(of: day) { ticked = [] }
    }
}

/// Something that was jotted down, with its time. It is sorted out from here.
private struct ThoughtRow: View {
    let thought: Thought
    let day: Date
    @Environment(Library.self) private var library
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .footnote) private var timeWidth: CGFloat = 46

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 0) {
            Group {
                if typeSize.isAccessibilitySize {
                    VStack(alignment: .leading, spacing: 2) { time; text }
                } else {
                    HStack(alignment: .firstTextBaseline, spacing: 4) {
                        time.frame(width: timeWidth, alignment: .leading)
                        text
                    }
                }
            }
            .padding(.leading, TodoRow.boxEdge)
            .padding(.vertical, 6)
            .frame(minHeight: 44)
            .contentShape(.rect)
            // A button would take the long press that opens the menu.
            .onTapGesture { capture.open(thought) }
            .contentShape([.contextMenuPreview, .hoverEffect], Leaf.row)
            .contextMenu { menu }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(thought.plainText)
            .accessibilityValue(thought.time ?? "")
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { capture.open(thought) }
            Menu { menu } label: {
                Image(systemName: "ellipsis").font(.system(size: 14, weight: .medium))
                    .foregroundStyle(theme.textMuted.color)
                    .frame(width: 44, height: 44)
                    .contentShape(.rect)
            }
            .accessibilityLabel("隨手記選項")
        }
    }

    private var time: some View {
        Text(thought.time ?? "").font(.interface(13, style: .footnote).monospacedDigit())
            .foregroundStyle(theme.textMuted.color)
    }

    private var text: some View {
        BlockList(blocks: DayleafCore.parse(thought.text).blocks)
            .environment(\.selectsText, false)
            .environment(\.showsLinkCards, false)
            .environment(\.noteFolder, Vault.url(Day.Part.thoughts.folder))
    }

    @ViewBuilder private var menu: some View {
        Button("放進日記", systemImage: Day.Part.diary.symbol) { library.moveToDiary(thought, of: day) }
        Button("變成待辦", systemImage: "checklist") { library.makeTask(of: thought) }
        Button("拷貝", systemImage: "doc.on.doc") { UIPasteboard.general.string = thought.text }
        Section {
            Button("刪除", systemImage: "trash", role: .destructive) { library.delete(thought) }
        }
    }
}
