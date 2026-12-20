import SwiftUI

/// The top of the page of a day: its date, its tasks, and the parts to choose from. What is written
/// goes on below.
struct DayHeader: View {
    let day: Date
    @Environment(Library.self) private var library
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .center) {
                Text(Day.name(of: day))
                    .font(.interface(26, bold: true, style: .title))
                    .foregroundStyle(theme.text.color)
                    .accessibilityLabel(Day.title(of: day))
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                Button { capture.openTask(for: day) } label: {
                    HStack(spacing: 5) {
                        Image(systemName: "plus").imageScale(.small).fontWeight(.semibold)
                        Text("待辦")
                    }
                    .font(.interface(15, style: .subheadline))
                    .foregroundStyle(theme.textMuted.color)
                    .frame(minHeight: 44)
                    .contentShape(.rect)
                }
                .buttonStyle(PressStyle(scale: 0.94))
                .accessibilityLabel("新增待辦")
            }
            DayTodos(day: day)
            HStack(spacing: 2) {
                ForEach(Day.Part.allCases, id: \.self) { part in
                    let count = part == .thoughts ? library.thoughts(on: day).count : 0
                    SegmentButton(title: part.title, count: count, isOn: library.dayPart == part) {
                        library.dayPart = part
                    }
                }
            }
            // The text of the first one is in line with what is below it, unless it is chosen.
            .padding(.leading, -2)
            .padding(.top, 4)
            .sensoryFeedback(.selection, trigger: library.dayPart)
        }
        .padding(.bottom, 16)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
