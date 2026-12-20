import SwiftUI

/// The days around the one on screen; swiping goes to other weeks.
struct WeekStrip: View {
    static let height: CGFloat = 64
    /// Space between the strip and the sheet below it.
    static let gap: CGFloat = 6

    let day: Date
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @State private var week: Int? = 0

    private static let reach = -260...52

    var body: some View {
        let written = Set(library.notes.lazy.map(\.id).filter { Vault.folder(of: $0) == Day.folder })
        ScrollView(.horizontal, showsIndicators: false) {
            LazyHStack(spacing: 0) {
                ForEach(Self.reach, id: \.self) { offset in
                    HStack(spacing: 0) {
                        ForEach(Day.week(of: day, offset: offset), id: \.self) { date in
                            cell(date, isWritten: written.contains(Day.path(for: date)))
                        }
                    }
                    .containerRelativeFrame(.horizontal)
                }
            }
            .scrollTargetLayout()
        }
        .scrollTargetBehavior(.paging)
        .scrollPosition(id: $week)
        .clipShape(.rect(cornerRadius: 22))
        .frame(maxWidth: 740)
        .frame(height: Self.height)
        .floating(theme, radius: 22)
        .padding(.horizontal, PageMetrics.margin)
        .padding(.bottom, Self.gap)
    }

    private func cell(_ date: Date, isWritten: Bool) -> some View {
        let isOpen = Day.isSame(date, day)
        let isToday = Day.isSame(date, .now)
        return Button { library.open(day: date) } label: {
            VStack(spacing: 3) {
                Text(Day.weekday(of: date, .narrow)).font(.caption2.weight(.medium))
                    .foregroundStyle(theme.textMuted.color)
                Text(Day.number(of: date).formatted())
                    .font(.system(size: 16, weight: isToday || isOpen ? .bold : .medium).monospacedDigit())
                    .foregroundStyle(isOpen ? theme.onInk : theme.text.color)
                    .frame(width: 34, height: 34)
                    .background { if isOpen { Circle().fill(theme.ink) } }
                    .overlay { if isToday, !isOpen { Circle().strokeBorder(theme.ink, lineWidth: 1.5) } }
                    .overlay(alignment: .bottom) {
                        if isWritten, !isOpen {
                            Circle().fill(theme.ink).frame(width: 4, height: 4).offset(y: isToday ? -4 : 2)
                        }
                    }
            }
            .frame(maxWidth: .infinity, minHeight: Self.height)
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.9))
        .accessibilityLabel(Day.title(of: date))
        .accessibilityAddTraits(isOpen ? .isSelected : [])
    }
}
