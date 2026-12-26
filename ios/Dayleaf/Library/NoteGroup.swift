import Foundation

extension Date {
    /// Time for today, weekday for this week, otherwise the date.
    var listLabel: String {
        let calendar = Calendar.current
        if calendar.isDateInToday(self) { return formatted(date: .omitted, time: .shortened) }
        let days = calendar.dateComponents([.day], from: self, to: .now).day ?? 0
        if days < 7 { return formatted(.dateTime.weekday(.wide)) }
        if calendar.isDate(self, equalTo: .now, toGranularity: .year) {
            return formatted(.dateTime.month(.defaultDigits).day())
        }
        return formatted(.dateTime.year().month(.defaultDigits).day())
    }
}

/// Notes under one heading of the list.
struct NoteGroup: Identifiable {
    var title: String
    var notes: [Note]
    var id: String { title }

    static func groups(of notes: [Note], pinned: Set<String>, now: Date = .now) -> [NoteGroup] {
        var groups: [NoteGroup] = []
        let fixed = notes.filter { pinned.contains($0.id) }
        if !fixed.isEmpty { groups.append(NoteGroup(title: "已釘選", notes: fixed)) }
        for note in notes where !pinned.contains(note.id) {
            let title = title(for: note.modified, now: now)
            if groups.last?.title == title {
                groups[groups.count - 1].notes.append(note)
            } else {
                groups.append(NoteGroup(title: title, notes: [note]))
            }
        }
        return groups
    }

    private static func title(for date: Date, now: Date) -> String {
        let calendar = Calendar.current
        let days = calendar.dateComponents(
            [.day], from: calendar.startOfDay(for: date), to: calendar.startOfDay(for: now)
        ).day ?? 0
        let parts = calendar.dateComponents([.year, .month], from: date)
        return switch days {
        case ...0: "今天"
        case 1: "昨天"
        case ..<7: "過去 7 天"
        case ..<30: "過去 30 天"
        default:
            parts.year == calendar.component(.year, from: now)
                ? "\(parts.month ?? 1) 月" : "\(String(parts.year ?? 0)) 年"
        }
    }
}
