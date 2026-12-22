import SwiftUI

/// Plans something for a day.
struct AddTaskButton: View {
    let day: Date
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme

    var body: some View {
        Button { capture.openTask(for: day) } label: {
            Image(systemName: "plus")
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(theme.textMuted.color)
                .frame(width: 26, height: 26)
                .contentShape(.rect.inset(by: -9))
        }
        .buttonStyle(PressStyle(scale: 0.9))
        .accessibilityLabel("新增\(Day.label(of: day))的待辦")
    }
}

/// The tasks of a day that stand in other notes than that of the day, which shows its own.
struct DayTodos: View {
    let day: Date
    /// A line below them, which divides them from what is written about the day.
    var showsLine = true
    /// The last row makes another one.
    var addsMore = false
    @Environment(Capture.self) private var capture
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    /// Ticked off here; they stay until the screen is left.
    @State private var ticked: Set<String> = []

    var body: some View {
        let path = Day.path(for: day)
        let todos = library.todos.due(on: day, keeping: ticked).filter { $0.note != path }
        VStack(alignment: .leading, spacing: 0) {
            ForEach(todos) { todo in
                TodoRow(todo: todo, day: day) {
                    if todo.isDone { ticked.remove(todo.id) } else { ticked.insert(todo.id) }
                    library.toggle(todo)
                }
                // The boxes are in line with the text around them.
                .padding(.leading, -11)
            }
            if addsMore {
                Button { capture.openTask(for: day) } label: {
                    HStack(spacing: 0) {
                        Image(systemName: "plus").font(.system(size: 15, weight: .medium)).frame(width: 44, height: 40)
                        Text("新增待辦").font(.interface(15))
                        Spacer(minLength: 0)
                    }
                    .foregroundStyle(theme.textMuted.color)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .padding(.leading, -11)
            }
            if showsLine, addsMore || !todos.isEmpty {
                Rectangle().fill(theme.border.color).frame(height: 1).padding(.top, 8)
            }
        }
        .animation(.glide, value: todos.map(\.id))
        .sensoryFeedback(.impact(weight: .light), trigger: ticked)
        .onDisappear { ticked = [] }
    }
}
