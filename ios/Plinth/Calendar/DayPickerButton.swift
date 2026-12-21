import SwiftUI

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
