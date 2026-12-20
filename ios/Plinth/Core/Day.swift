import Foundation

/// Notes of single days, named after their date: `日記/2026-12-20.md`.
enum Day {
    static let folder = "日記"
    static let locale = Locale(identifier: "zh_Hant_TW")

    private static var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        return calendar
    }

    static func path(for date: Date) -> String { "\(folder)/\(stamp(of: date)).md" }

    /// `2026-12-20`
    static func stamp(of date: Date) -> String {
        let parts = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0)
    }

    static func date(from stamp: String) -> Date? {
        guard let match = stamp.wholeMatch(of: /(\d{4})-(\d{2})-(\d{2})/) else { return nil }
        let parts = DateComponents(year: Int(match.1), month: Int(match.2), day: Int(match.3))
        return parts.isValidDate(in: calendar) ? calendar.date(from: parts) : nil
    }

    /// The day that a note belongs to, or `nil` for other notes.
    static func date(of path: String) -> Date? {
        Vault.folder(of: path) == folder ? date(from: Vault.stem(of: path)) : nil
    }

    /// The date and the day of the week.
    static func title(of date: Date, now: Date = .now) -> String {
        "\(name(of: date, now: now)) \(weekday(of: date))"
    }

    /// The date in words, with the year only when it is another one.
    static func name(of date: Date, now: Date = .now) -> String {
        let style = Date.FormatStyle(locale: locale).month(.wide).day()
        let isThisYear = calendar.isDate(date, equalTo: now, toGranularity: .year)
        return date.formatted(isThisYear ? style : style.year())
    }

    static func month(of date: Date) -> String {
        date.formatted(Date.FormatStyle(locale: locale).month(.wide))
    }

    /// How one would say it: 昨天, 今天, 明天, the day of the week for the next days, or the date.
    static func label(of date: Date, now: Date = .now) -> String {
        switch days(from: now, to: date) {
        case -1: "昨天"
        case 0: "今天"
        case 1: "明天"
        case 2...6: weekday(of: date)
        default: name(of: date, now: now)
        }
    }

    /// `14:20`
    static func time(of date: Date) -> String {
        let parts = calendar.dateComponents([.hour, .minute], from: date)
        return String(format: "%02d:%02d", parts.hour ?? 0, parts.minute ?? 0)
    }

    static func start(of date: Date) -> Date { calendar.startOfDay(for: date) }

    static func days(from start: Date, to end: Date) -> Int {
        calendar.dateComponents([.day], from: self.start(of: start), to: self.start(of: end)).day ?? 0
    }

    static func adding(_ days: Int, to date: Date) -> Date {
        calendar.date(byAdding: .day, value: days, to: start(of: date)) ?? date
    }

    /// The Monday after `date`.
    static func nextMonday(after date: Date) -> Date {
        let weekday = calendar.component(.weekday, from: date)
        return adding((8 - weekday) % 7 + 1, to: date)
    }

    static func weekday(of date: Date, _ width: Date.FormatStyle.Symbol.Weekday = .wide) -> String {
        date.formatted(Date.FormatStyle(locale: locale).weekday(width))
    }

    static func number(of date: Date) -> Int { calendar.component(.day, from: date) }

    static func isSame(_ a: Date, _ b: Date) -> Bool { calendar.isDate(a, inSameDayAs: b) }

    /// The days of the week that is `offset` weeks after the one of `date`, from Sunday on.
    static func week(of date: Date, offset: Int = 0) -> [Date] {
        var calendar = calendar
        calendar.firstWeekday = 1
        guard let start = calendar.dateInterval(of: .weekOfYear, for: date)?.start else { return [] }
        return (0..<7).compactMap { calendar.date(byAdding: .day, value: offset * 7 + $0, to: start) }
    }
}
