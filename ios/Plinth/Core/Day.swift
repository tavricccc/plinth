import Foundation

/// Notes of single days, named after their date: `日記/2026-12-20.md`.
enum Day {
    static let folder = "日記"
    private static let locale = Locale(identifier: "zh_Hant_TW")

    private static var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        return calendar
    }

    static func path(for date: Date) -> String {
        let parts = calendar.dateComponents([.year, .month, .day], from: date)
        let name = String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0)
        return "\(folder)/\(name).md"
    }

    /// The day that a note belongs to, or `nil` for other notes.
    static func date(of path: String) -> Date? {
        guard Vault.folder(of: path) == folder,
            let match = Vault.stem(of: path).wholeMatch(of: /(\d{4})-(\d{2})-(\d{2})/)
        else { return nil }
        let parts = DateComponents(year: Int(match.1), month: Int(match.2), day: Int(match.3))
        return parts.isValidDate(in: calendar) ? calendar.date(from: parts) : nil
    }

    /// The date in words, with the year only when it is another one.
    static func title(of date: Date, now: Date = .now) -> String {
        let style = Date.FormatStyle(locale: locale).month(.defaultDigits).day()
        let isThisYear = calendar.isDate(date, equalTo: now, toGranularity: .year)
        return "\(date.formatted(isThisYear ? style : style.year())) \(weekday(of: date))"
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
