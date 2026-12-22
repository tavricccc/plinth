import SwiftUI

/// One task: its box, what it says with the date below where that is not obvious, and its tags.
struct TodoRow: View {
    let todo: Todo
    /// The day that the list is for, if it is for one; other dates are shown.
    var day: Date?
    let toggle: () -> Void

    @Environment(Library.self) private var library
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme

    private var date: Date? {
        todo.day.flatMap { date in day.map { Day.isSame($0, date) } == true ? nil : date }
    }

    private var dateColor: Color {
        guard !todo.isDone, let date = todo.day else { return theme.textMuted.color }
        if todo.isLate() { return theme.late.color }
        return Day.isSame(date, .now) ? theme.accent.text.color : theme.textMuted.color
    }

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            Button(action: toggle) {
                TodoBox(isDone: todo.isDone).frame(width: 44, height: 44).contentShape(.rect)
            }
            .buttonStyle(PressStyle(scale: 0.86))
            .accessibilityLabel(todo.isDone ? "已完成" : "未完成")
            .accessibilityValue(todo.text)
            Button { capture.open(todo) } label: {
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(todo.text).strikethrough(todo.isDone)
                            .font(.interface(15))
                            .foregroundStyle(todo.isDone ? theme.textDim.color : theme.text.color)
                        if let date {
                            Text(Day.label(of: date)).font(.interface(13, style: .subheadline))
                                .foregroundStyle(dateColor)
                        }
                    }
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if !todo.tags.isEmpty { TagLabels(tags: todo.tags).opacity(todo.isDone ? 0.55 : 1) }
                }
                .padding(.vertical, 10)
                .frame(minHeight: 44)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(todo.text)
        }
        .contentShape(.contextMenuPreview, .rect(cornerRadius: 12))
        .contextMenu { menu }
        .animation(.quick, value: todo.isDone)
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

/// The tags of a task at the end of its row. There is room for two of them.
private struct TagLabels: View {
    let tags: [String]
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 5) {
            ForEach(tags.prefix(2), id: \.self, content: label)
            if tags.count > 2 { label("+\(tags.count - 2)") }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }

    private func label(_ text: String) -> some View {
        Text(text)
            .font(.interface(12, style: .footnote))
            .foregroundStyle(theme.textMuted.color)
            .lineLimit(1)
            .frame(maxWidth: 110)
            .fixedSize()
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(theme.ink.opacity(theme.dark ? 0.1 : 0.055), in: .rect(cornerRadius: 7))
    }
}

struct TodoBox: View {
    let isDone: Bool
    var side: CGFloat = 21
    @Environment(\.theme) private var theme

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: side * 0.29, style: .continuous)
        ZStack {
            shape.fill(isDone ? theme.accent.fill.color : .clear)
            shape.strokeBorder(isDone ? theme.accent.fill.color : theme.textDim.color, lineWidth: 1.6)
            Image(systemName: "checkmark")
                .font(.system(size: side * 0.53, weight: .bold))
                .foregroundStyle(theme.accent.onFill.color)
                .scaleEffect(isDone ? 1 : 0.4)
                .opacity(isDone ? 1 : 0)
        }
        .frame(width: side, height: side)
    }
}

/// Items of a menu for the date of a task.
struct DayChoices: View {
    @Binding var day: Date?

    static var all: [(title: String, symbol: String, date: Date)] {
        [
            ("今天", "sun.max", Day.start(of: .now)), ("明天", "sunrise", Day.adding(1, to: .now)),
            ("下週一", "calendar", Day.nextMonday(after: .now)),
        ]
    }

    var body: some View {
        ForEach(Self.all, id: \.title) { title, symbol, date in
            Button(title, systemImage: symbol) { day = date }
        }
        if day != nil {
            Section { Button("移除日期", systemImage: "xmark") { day = nil } }
        }
    }
}

/// Items of a menu for the tags of a task.
struct TagChoices: View {
    @Binding var tags: [String]
    @Environment(Library.self) private var library

    var body: some View {
        ForEach(library.tags, id: \.self) { tag in
            Toggle(tag, isOn: Binding { tags.contains(tag) } set: { isOn in
                if isOn { tags.append(tag) } else { tags.removeAll { $0 == tag } }
            })
        }
    }
}
