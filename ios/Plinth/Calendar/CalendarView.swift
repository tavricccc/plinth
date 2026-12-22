import SwiftUI

/// The diary from its beginning up to today, and every day that is coming.
struct CalendarView: View {
    var zoom: Namespace.ID?

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    /// The past is above, so the screen begins further down, once.
    @State private var isAtStart = false

    private static let start = "now"
    private static let margin: CGFloat = 22

    /// The months before this one that something was written in, the latest last.
    private func months(of past: [WrittenDay]) -> [(start: Date, days: [WrittenDay])] {
        let now = Day.startOfMonth(of: .now)
        return Dictionary(grouping: past) { Day.startOfMonth(of: $0.date) }
            .filter { $0.key < now }.sorted { $0.key < $1.key }.map { ($0.key, $0.value) }
    }

    /// Days before today that something was written on, the latest last.
    private var past: [WrittenDay] {
        let today = Day.start(of: .now)
        let diary = Dictionary(
            library.notes.compactMap { note in Day.date(of: note.id).map { ($0, note.excerpt) } },
            uniquingKeysWith: { first, _ in first })
        return library.writtenDays.filter { $0 < today }.sorted().map { day in
            WrittenDay(date: day, excerpt: diary[day] ?? library.thoughts(on: day).map(\.text).joined(separator: "\n"))
        }
    }

    /// A year, or up to the last task.
    private var upcoming: [Date] {
        let last = library.todos.filter { !$0.isDone }.compactMap(\.day).max()
        let count = max(365, last.map { Day.days(from: .now, to: $0) } ?? 0)
        return (1...count).map { Day.adding($0, to: .now) }
    }

    var body: some View {
        let past = past
        let months = months(of: past)
        let thisMonth = past.filter { $0.date >= Day.startOfMonth(of: .now) }
        ScrollViewReader { scroll in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    VStack(alignment: .leading, spacing: 36) {
                        ForEach(months, id: \.start) { pastDays(Day.month(of: $0.start), $0.days) }
                    }
                    .padding(.bottom, months.isEmpty ? 0 : 36)
                    VStack(alignment: .leading, spacing: 48) {
                        if !thisMonth.isEmpty { pastDays(soFar, thisMonth) }
                        Today(margin: Self.margin, zoom: zoom)
                    }
                    .padding(.bottom, 44)
                    .id(Self.start)
                    LazyVStack(spacing: 0) {
                        ForEach(upcoming, id: \.self) { UpcomingDay(day: $0).padding(.horizontal, Self.margin) }
                    }
                }
                .padding(.top, 6)
                .padding(.bottom, 12)
            }
            .softTopEdge()
            .onAppear {
                guard !isAtStart else { return }
                isAtStart = true
                scroll.scrollTo(Self.start, anchor: .top)
            }
            .onChange(of: library.returns) { withAnimation(.glide) { scroll.scrollTo(Self.start, anchor: .top) } }
        }
        .background { theme.frameBg.color.ignoresSafeArea() }
        .endsAboveTabs()
        .navigationTitle("日曆")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            // The dates say where one is.
            ToolbarItem(placement: .principal) { Color.clear.frame(width: 1, height: 1).accessibilityHidden(true) }
            ToolbarItem(placement: .topBarTrailing) {
                Button("搜尋", systemImage: "magnifyingglass") { library.isSearching = true }
            }
        }
    }

    /// `12月1日 – 12月20日`
    private var soFar: String {
        let (first, last) = (Day.startOfMonth(of: .now), Day.adding(-1, to: .now))
        return first == last ? Day.name(of: first) : "\(Day.name(of: first)) – \(Day.name(of: last))"
    }

    private func pastDays(_ title: String, _ days: [WrittenDay]) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            DayLine { Text(title).font(.interface(16, bold: true)).foregroundStyle(theme.text.color) }
                .padding(.horizontal, Self.margin)
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isHeader)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 82, maximum: 130), spacing: 6)], spacing: 6) {
                ForEach(days) { day in
                    Button { library.open(day: day.date) } label: {
                        DayCard(day: day).zoomSource(Day.path(for: day.date), in: zoom).paperShadow(theme, radius: 12)
                    }
                    .buttonStyle(PressStyle())
                    .accessibilityLabel(Day.title(of: day.date))
                }
            }
            .padding(.horizontal, 14)
        }
    }
}

private struct WrittenDay: Identifiable {
    var date: Date
    var excerpt: String
    var id: Date { date }
}

/// A day that is over, small enough for a whole week to be seen at once.
private struct DayCard: View {
    let day: WrittenDay
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(Day.pastLabel(of: day.date)).font(.document(13, bold: true)).foregroundStyle(theme.text.color)
                .lineLimit(1).minimumScaleFactor(0.8)
            Text(day.excerpt).font(.document(9.5)).lineSpacing(2.5).foregroundStyle(theme.text.color.opacity(0.72))
                .multilineTextAlignment(.leading)
                .frame(maxHeight: .infinity, alignment: .top)
                .mask {
                    LinearGradient(
                        stops: [.init(color: .black, location: 0.5), .init(color: .clear, location: 1)],
                        startPoint: .top, endPoint: .bottom)
                }
        }
        .padding([.horizontal, .top], 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .frame(height: 76, alignment: .top)
        .flatPaper(theme, radius: 12, fill: theme.editorBg.color)
    }
}

/// The date of some days with a line below, like the head of a column.
private struct DayLine<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            content
            Rectangle().fill(theme.border.color).frame(height: 1)
        }
    }
}

/// Today: its date, how the diary begins, what was jotted down last, and the tasks.
private struct Today: View {
    let margin: CGFloat
    let zoom: Namespace.ID?
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        let path = Day.path(for: .now)
        let lines = library.notes.first { $0.id == path }?.lines.prefix(4) ?? []
        let thoughts = library.thoughts(on: .now)
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .lastTextBaseline) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(Day.name(of: .now)).font(.interface(20, bold: true, style: .title))
                        .foregroundStyle(theme.text.color)
                    (Text("今天").foregroundStyle(theme.accent.text.color).bold()
                        + Text(" · \(Day.weekday(of: .now))").foregroundStyle(theme.textMuted.color))
                        .font(.interface(15))
                }
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isHeader)
                Spacer()
            }
            .padding(.horizontal, margin)
            VStack(spacing: 10) {
                Button { library.open(day: .now, .diary) } label: {
                    card(.diary, minHeight: 116) {
                        ForEach(lines.indices, id: \.self) { PreviewLineView(line: lines[$0], unit: 2.55) }
                    }
                    .zoomSource(path, in: zoom)
                    .paperShadow(theme, radius: 18, fill: theme.editorBg.color)
                }
                .accessibilityLabel("寫今天的日記")
                if !thoughts.isEmpty {
                    Button { library.open(day: .now, .thoughts) } label: {
                        card(.thoughts, minHeight: 0) {
                            ForEach(thoughts.suffix(2).reversed()) { thought in
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(thought.plainText).lineLimit(1).font(.document(15))
                                        .foregroundStyle(theme.text.color.opacity(0.8))
                                    if let time = thought.time { TimeLabel(time: time) }
                                }
                            }
                        }
                        .paperShadow(theme, radius: 18, fill: theme.editorBg.color)
                    }
                    .accessibilityLabel("今天的隨手記")
                }
            }
            .buttonStyle(PressStyle(scale: 0.985))
            .padding(.horizontal, 14)
            DayTodos(day: .now, showsLine: false, addsMore: true).padding(.horizontal, margin)
        }
    }

    private func card(
        _ part: Day.Part, minHeight: CGFloat, @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack(spacing: 7) {
                Image(systemName: part.symbol).font(.system(size: 14, weight: .medium))
                Text(part.title).font(.interface(14, bold: true))
            }
            .foregroundStyle(theme.textMuted.color)
            content()
        }
        .multilineTextAlignment(.leading)
        .padding(16)
        .frame(maxWidth: .infinity, minHeight: minHeight, alignment: .topLeading)
        .flatPaper(theme, radius: 18, fill: theme.editorBg.color)
        .contentShape(.rect)
    }
}

/// A day that is coming, with or without something planned.
private struct UpcomingDay: View {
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
