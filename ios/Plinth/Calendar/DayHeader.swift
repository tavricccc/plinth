import SwiftUI

/// The top of the page of a day: its date, its tasks, and the parts to choose from. What is written
/// goes on below.
struct DayHeader: View {
    let day: Date
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .center) {
                Text(Day.name(of: day))
                    .font(.interface(20, bold: true, style: .title))
                    .foregroundStyle(theme.text.color)
                    .accessibilityLabel(Day.title(of: day))
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                AddTaskButton(day: day, label: "新增待辦")
            }
            DayTodos(day: day)
            HStack(spacing: 2) {
                ForEach(Day.Part.allCases, id: \.self) { part in
                    let count = part == .thoughts ? library.thoughts(on: day).count : 0
                    SegmentButton(title: part.title, symbol: part.symbol, count: count, isOn: library.dayPart == part) {
                        withAnimation(.quick) { library.dayPart = part }
                    }
                }
            }
            .padding(.leading, -2)
            .padding(.top, 4)
            .sensoryFeedback(.selection, trigger: library.dayPart)
        }
        .padding(.bottom, 16)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
