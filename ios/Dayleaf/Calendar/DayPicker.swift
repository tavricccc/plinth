import SwiftUI

/// A month to pick a day from; a tap is enough.
struct DayPicker: View {
    @State var day: Date
    let pick: (Date) -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        DatePicker("日期", selection: $day, displayedComponents: .date)
            .datePickerStyle(.graphical)
            .environment(\.locale, Day.locale)
            .tint(theme.accent.fill.color)
            .frame(width: 320)
            .padding(8)
            .onChange(of: day) { pick(day) }
    }
}
