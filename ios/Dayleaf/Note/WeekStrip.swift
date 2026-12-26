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
        let written = library.writtenDays
        ScrollView(.horizontal, showsIndicators: false) {
            LazyHStack(spacing: 0) {
                ForEach(Self.reach, id: \.self) { offset in
                    HStack(spacing: 0) {
                        ForEach(Day.week(of: day, offset: offset), id: \.self) { date in
                            cell(date, isWritten: written.contains(date))
                        }
                    }
                    .containerRelativeFrame(.horizontal)
                }
            }
            .scrollTargetLayout()
        }
        .scrollTargetBehavior(.paging)
        .scrollPosition(id: $week)
        // A week has to fit the width.
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        .frame(maxWidth: 740)
        .frame(height: Self.height)
        .padding(.horizontal, PageMetrics.margin)
        .padding(.bottom, Self.gap)
        .frame(maxWidth: .infinity)
        // The sheet goes away below it.
        .background { theme.frameBg.color.ignoresSafeArea(edges: .top) }
        .overlay(alignment: .bottom) {
            LinearGradient(
                colors: [theme.frameBg.color, theme.frameBg.color.opacity(0)], startPoint: .top, endPoint: .bottom
            )
            .frame(height: 10).offset(y: 10).allowsHitTesting(false)
        }
    }

    private func cell(_ date: Date, isWritten: Bool) -> some View {
        let isOpen = Day.isSame(date, day)
        let isToday = Day.isSame(date, .now)
        return Button { library.open(day: date) } label: {
            VStack(spacing: 3) {
                Text(Day.weekday(of: date, .narrow)).interfaceFont(11, style: .caption2)
                    .foregroundStyle(theme.textMuted.color)
                Text(Day.number(of: date).formatted())
                    .interfaceFont(16, bold: isToday || isOpen)
                    .foregroundStyle(isOpen || isToday ? theme.accent.text.color : theme.text.color)
                    .frame(width: 34, height: 34)
                    .background { if isOpen { Circle().fill(theme.accent.soft.color) } }
                    .overlay(alignment: .bottom) {
                        if isWritten, !isOpen {
                            Circle().fill(theme.textDim.color).frame(width: 4, height: 4).offset(y: 1)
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
