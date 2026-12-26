import SwiftUI

/// The diary from its beginning up to today, and every day that is coming.
struct CalendarView: View {
    var zoom: Namespace.ID?

    @Environment(Library.self) private var library
    @Environment(Desk.self) private var desk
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
                .column()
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
                if !desk.hasSidebar { Button("搜尋", systemImage: "magnifyingglass") { library.search() } }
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
            DayLine { Text(title).interfaceFont(16, bold: true).foregroundStyle(theme.text.color) }
                .padding(.horizontal, Self.margin)
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isHeader)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 82, maximum: 130), spacing: 6)], spacing: 6) {
                ForEach(days) { day in
                    Button { library.open(day: day.date) } label: {
                        DayCard(day: day).zoomSource(Day.path(for: day.date), in: zoom).paperShadow(theme, radius: 12)
                    }
                    .buttonStyle(PressStyle())
                    .lifts(radius: 12)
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
struct DayLine<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            content
            Rectangle().fill(theme.border.color).frame(height: 1)
        }
    }
}
