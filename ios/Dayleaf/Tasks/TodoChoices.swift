import SwiftUI

/// Items of a menu for the date of a task.
struct DayChoices: View {
    @Binding var day: Date?

    static var all: [(title: String, symbol: String, date: Date)] {
        [
            ("今天", "sun.max", Day.start(of: .now)), ("明天", "sunrise", Day.adding(1, to: .now)),
            ("下週一", "calendar", Day.nextMonday(after: .now)),
        ]
    }

    var body: some View {
        ForEach(Self.all, id: \.title) { title, symbol, date in
            Button(title, systemImage: symbol) { day = date }
        }
        if day != nil {
            Section { Button("移除日期", systemImage: "xmark") { day = nil } }
        }
    }
}

/// Items of a menu for the tags of a task.
struct TagChoices: View {
    @Binding var tags: [String]
    @Environment(Library.self) private var library

    var body: some View {
        ForEach(library.tags, id: \.self) { tag in
            Toggle(tag, isOn: Binding { tags.contains(tag) } set: { isOn in
                if isOn { tags.append(tag) } else { tags.removeAll { $0 == tag } }
            })
        }
    }
}
