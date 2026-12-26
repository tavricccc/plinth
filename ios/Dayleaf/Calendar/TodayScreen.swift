import SwiftUI

/// The first place of the app: the diary of today, or of another day of the week above it.
struct TodayScreen: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        ZStack {
            theme.editorBg.color.ignoresSafeArea()
            if let diary = library.diary { NoteScreen(document: diary, day: library.day) }
        }
        .onAppear { library.showDay() }
        .onDisappear { library.putAwayDiary() }
    }
}

/// The date of the day on screen; a tap goes to any other one.
struct DayTitle: View {
    let day: Date
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @State private var isPicking = false

    var body: some View {
        HStack(spacing: 10) {
            Button { isPicking = true } label: {
                HeadTitle(name: Day.name(of: day), detail: Day.weekday(of: day))
                    .frame(minHeight: 44)
                    .contentShape(.rect)
            }
            .buttonStyle(PressStyle(scale: 0.98))
            .accessibilityLabel(Day.title(of: day))
            .accessibilityHint("選日期")
            .accessibilityIdentifier("day")
            .popover(isPresented: $isPicking) {
                DayPicker(day: day) { day in
                    isPicking = false
                    library.open(day: day)
                }
                .presentationCompactAdaptation(.popover)
            }
            if !Day.isSame(day, .now) {
                Button { library.open(day: .now) } label: { Chip(title: "今天", isOn: true) }
                    .buttonStyle(PressStyle(scale: 0.94))
                    .accessibilityLabel("回到今天")
                    .transition(.opacity)
            }
        }
        .animation(.quick, value: Day.isSame(day, .now))
    }
}
