import SwiftUI

/// The diary as a stream of days: those that were, today, and what is coming.
struct CalendarView: View {
    var zoom: Namespace.ID?

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @State private var isPickingDay = false

    /// Days that something was written on, the latest last.
    private var past: [(date: Date, note: Note)] {
        let today = Day.start(of: .now)
        return library.notes.compactMap { note in Day.date(of: note.id).map { ($0, note) } }
            .filter { $0.0 < today }.sorted { $0.0 < $1.0 }
    }

    /// Days after today with something planned or written.
    private var upcoming: [Date] {
        let tomorrow = Day.adding(1, to: .now)
        let days = library.todos.filter { !$0.isDone }.compactMap(\.day)
            + library.notes.compactMap { Day.date(of: $0.id) }
        return Set(days).filter { $0 >= tomorrow }.sorted()
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                if !past.isEmpty { pastDays }
                TodaySheet().zoomSource(Day.path(for: .now), in: zoom).paperShadow(theme, radius: 22)
                    .padding(.horizontal, 12)
                ForEach(upcoming, id: \.self) { UpcomingDay(day: $0).padding(.horizontal, 22) }
            }
            .padding(.top, 6)
            .padding(.bottom, 12)
        }
        .background { theme.frameBg.color.ignoresSafeArea() }
        .endsAboveTabs()
        .navigationTitle(Day.month(of: .now))
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button("選日期", systemImage: "calendar") { isPickingDay = true }
                    .popover(isPresented: $isPickingDay) {
                        DayPicker(day: .now) { day in
                            isPickingDay = false
                            library.open(day: day)
                        }
                        .presentationCompactAdaptation(.popover)
                    }
                Button("搜尋", systemImage: "magnifyingglass") { library.isSearching = true }
            }
        }
    }

    private var pastDays: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            LazyHStack(spacing: 10) {
                ForEach(past, id: \.note.id) { date, note in
                    Button { library.open(day: date) } label: {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(Day.days(from: date, to: .now) < 7 ? Day.weekday(of: date) : Day.name(of: date))
                                .font(.interface(14, bold: true, style: .subheadline))
                                .foregroundStyle(theme.text.color)
                                .lineLimit(1)
                            Text(note.excerpt)
                                .font(.interface(12, style: .footnote))
                                .foregroundStyle(theme.textMuted.color)
                                .lineSpacing(2)
                                .multilineTextAlignment(.leading)
                        }
                        .padding(12)
                        .frame(width: 124, height: 100, alignment: .topLeading)
                        .flatPaper(theme, radius: 16)
                        .zoomSource(note.id, in: zoom)
                        .paperShadow(theme, radius: 16)
                    }
                    .buttonStyle(PressStyle())
                    .accessibilityLabel(Day.title(of: date))
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 4)
        }
        .defaultScrollAnchor(.trailing)
        .scrollClipDisabled()
        .frame(height: 108)
    }
}

/// Today: its tasks, and how the diary begins. A tap opens the page to write on.
private struct TodaySheet: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    private var lines: [PreviewLine] {
        library.notes.first { $0.id == Day.path(for: .now) }?.lines ?? []
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { library.open(day: .now) } label: {
                VStack(alignment: .leading, spacing: 3) {
                    Text(Day.name(of: .now)).font(.interface(26, bold: true, style: .title))
                        .foregroundStyle(theme.text.color)
                    (Text("今天").foregroundStyle(theme.accent.text.color).bold()
                        + Text(" · \(Day.weekday(of: .now))").foregroundStyle(theme.textMuted.color))
                        .font(.interface(15, style: .subheadline))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("寫今天的日記")
            DayTodos(day: .now).padding(.top, 8)
            VStack(alignment: .leading, spacing: 9) {
                ForEach(lines.indices, id: \.self) { PreviewLineView(line: lines[$0], unit: 2.75) }
            }
            .padding(.top, lines.isEmpty ? 0 : 14)
            .frame(maxWidth: .infinity, minHeight: 72, alignment: .topLeading)
            .contentShape(.rect)
            .onTapGesture { library.open(day: .now) }
            .accessibilityHidden(true)
        }
        .padding(18)
        .flatPaper(theme, radius: 22, fill: theme.editorBg.color)
    }
}

private struct UpcomingDay: View {
    let day: Date
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        let excerpt = library.notes.first { $0.id == Day.path(for: day) }?.excerpt ?? ""
        VStack(alignment: .leading, spacing: 2) {
            Button { library.open(day: day) } label: {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(Day.name(of: day)).font(.interface(17, bold: true)).foregroundStyle(theme.text.color)
                    Text(Day.days(from: .now, to: day) == 1 ? "明天" : Day.weekday(of: day))
                        .font(.interface(15, style: .subheadline)).foregroundStyle(theme.textMuted.color)
                }
                .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            DayTodos(day: day, showsLine: false)
            if !excerpt.isEmpty {
                Text(excerpt).font(.interface(15, style: .subheadline)).foregroundStyle(theme.textMuted.color)
                    .lineLimit(2)
            }
        }
    }
}

/// The tasks of a day that stand in other notes than that of the day, which shows its own.
struct DayTodos: View {
    let day: Date
    /// A line below them, which divides them from what is written about the day.
    var showsLine = true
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
            if showsLine, !todos.isEmpty {
                Rectangle().fill(theme.border.color).frame(height: 1).padding(.top, 8)
            }
        }
        .animation(.glide, value: todos.map(\.id))
        .sensoryFeedback(.impact(weight: .light), trigger: ticked)
        .onDisappear { ticked = [] }
    }
}
