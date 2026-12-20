import SwiftUI

/// The top of the page of a day: its date and its tasks. The diary goes on below.
struct DayHeader: View {
    let day: Date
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
        }
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
