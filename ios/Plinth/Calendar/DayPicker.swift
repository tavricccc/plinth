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

/// Goes to the page of any day, picked from a month.
struct DayPickerButton: View {
    /// The day that the month opens at.
    var day = Date.now
    @Environment(Library.self) private var library
    @State private var isPicking = false

    var body: some View {
        Button("選日期", systemImage: "calendar") { isPicking = true }
            .popover(isPresented: $isPicking) {
                DayPicker(day: day) { day in
                    isPicking = false
                    library.open(day: day)
                }
                .presentationCompactAdaptation(.popover)
            }
    }
}
