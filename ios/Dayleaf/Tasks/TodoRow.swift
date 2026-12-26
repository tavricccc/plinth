import SwiftUI

/// One task: its box, what it says, and at the end its tags and the date where that is not obvious.
struct TodoRow: View {
    /// Where the box begins in the row; other text of a list is in line with it.
    static let boxEdge: CGFloat = 12

    let todo: Todo
    /// The day that the list is for, if it is for one; other dates are shown.
    var day: Date?
    let toggle: () -> Void

    @Environment(Library.self) private var library
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var textSize: CGFloat = 16

    private var side: CGFloat { min(textSize * 1.25, 30) }

    private var date: Date? {
        todo.day.flatMap { date in day.map { Day.isSame($0, date) } == true ? nil : date }
    }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 0) {
            Button(action: toggle) {
                TodoBox(isDone: todo.isDone, side: side)
                    .padding(.leading, Self.boxEdge)
                    .frame(width: Self.boxEdge + side + 12, height: 44, alignment: .leading)
                    .contentShape(.rect)
            }
            .buttonStyle(PressStyle(scale: 0.86))
            .besideFirstLine(of: textSize)
            .accessibilityLabel(todo.isDone ? "已完成" : "未完成")
            .accessibilityValue(todo.text)
            Button { capture.open(todo) } label: {
                Group {
                    if typeSize.isAccessibilitySize {
                        VStack(alignment: .leading, spacing: 3) { text; facts }
                    } else {
                        HStack(alignment: .firstTextBaseline, spacing: 10) {
                            text.frame(maxWidth: .infinity, alignment: .leading)
                            facts
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.vertical, 9)
                .padding(.trailing, Self.boxEdge)
                .frame(minHeight: 44)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(todo.text)
            .accessibilityValue((todo.tags + [date.map { Day.label(of: $0) }].compactMap { $0 }).joined(separator: "，"))
        }
        .contentShape([.contextMenuPreview, .hoverEffect], Leaf.row)
        .hoverEffect(.highlight)
        .contextMenu { menu }
        .animation(.quick, value: todo.isDone)
    }

    private var text: some View {
        Text(todo.text).strikethrough(todo.isDone)
            .interfaceFont(16)
            .foregroundStyle(todo.isDone ? theme.textDim.color : theme.text.color)
            .multilineTextAlignment(.leading)
    }

    /// There is room for two tags.
    @ViewBuilder private var facts: some View {
        if !todo.tags.isEmpty || date != nil {
            HStack(spacing: 10) {
                ForEach(todo.tags.prefix(2), id: \.self) { Text("#" + $0).frame(maxWidth: 110, alignment: .trailing).fixedSize() }
                if todo.tags.count > 2 { Text("+\(todo.tags.count - 2)") }
                if let date {
                    Text(Day.label(of: date))
                        .foregroundStyle(!todo.isDone && todo.isLate() ? theme.late.color : theme.textMuted.color)
                }
            }
            .lineLimit(1)
            .interfaceFont(13, style: .footnote)
            .foregroundStyle(theme.textMuted.color)
            .opacity(todo.isDone ? 0.6 : 1)
        }
    }

    @ViewBuilder private var menu: some View {
        let day = Binding { todo.day } set: { library.change(todo, body: todo.body, tags: todo.tags, day: $0) }
        let tags = Binding { todo.tags } set: { library.change(todo, body: todo.body, tags: $0, day: todo.day) }
        Menu("日期", systemImage: "calendar") { DayChoices(day: day) }
        if !library.tags.isEmpty {
            Menu("標籤", systemImage: "tag") { TagChoices(tags: tags) }
        }
        Button("打開筆記", systemImage: "doc.text") { library.open(todo.note, at: todo.location) }
        Section {
            Button("刪除", systemImage: "trash", role: .destructive) { library.delete(todo) }
        }
    }
}

/// The leaf that is ticked; the tick draws itself.
struct TodoBox: View {
    let isDone: Bool
    var side: CGFloat = 20
    @Environment(\.theme) private var theme

    var body: some View {
        ZStack {
            Leaf.box(side).fill(isDone ? theme.accent.fill.color : .clear)
            Leaf.box(side).strokeBorder(isDone ? theme.accent.fill.color : theme.textDim.color, lineWidth: 1.6)
            Tick().trim(from: 0, to: isDone ? 1 : 0)
                .stroke(theme.accent.onFill.color, style: StrokeStyle(lineWidth: side / 9, lineCap: .round, lineJoin: .round))
                // A line of no length would still have its round end.
                .opacity(isDone ? 1 : 0)
        }
        .frame(width: side, height: side)
    }
}

private struct Tick: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.minX + rect.width * 0.27, y: rect.midY + rect.height * 0.03))
        path.addLine(to: CGPoint(x: rect.minX + rect.width * 0.43, y: rect.midY + rect.height * 0.2))
        path.addLine(to: CGPoint(x: rect.maxX - rect.width * 0.27, y: rect.midY - rect.height * 0.2))
        return path
    }
}
