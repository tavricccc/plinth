import SwiftUI

/// A day that is coming, with or without something planned.
struct UpcomingDay: View {
    let day: Date
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        let excerpt = library.notes.first { $0.id == Day.path(for: day) }?.excerpt ?? ""
        VStack(alignment: .leading, spacing: 4) {
            DayLine {
                HStack(alignment: .firstTextBaseline) {
                    Button { library.open(day: day) } label: {
                        (Text(Day.name(of: day)).font(.interface(16, bold: true)).foregroundStyle(theme.text.color)
                            + Text(Day.days(from: .now, to: day) == 1 ? "  明天 · " : "  ")
                            + Text(Day.weekday(of: day)))
                            .font(.interface(15)).foregroundStyle(theme.textMuted.color)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(.rect.inset(by: -8))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(Day.title(of: day))
                    AddTaskButton(day: day)
                }
            }
            DayTodos(day: day, showsLine: false)
            if !excerpt.isEmpty {
                Button { library.open(day: day) } label: {
                    Text(excerpt).font(.interface(14, style: .subheadline)).foregroundStyle(theme.textMuted.color)
                        .lineLimit(2).multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .buttonStyle(.plain)
                .padding(.top, 4)
            }
        }
        .padding(.bottom, 40)
    }
}
