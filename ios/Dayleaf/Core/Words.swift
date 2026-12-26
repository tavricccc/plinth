import Foundation

/// What is typed into the entry line, taken apart: a day like `明天`, `週三` or `1/5` at its start or its
/// end, and the tags. The same rules as in `cloud/dayleaf-sync-worker/public/js/words.mjs`.
struct Words: Equatable {
    /// What is left without the tags and the day.
    var text: String
    var day: Date?
    var tags: [String]

    init(_ source: String, now: Date = .now) {
        var rest: [Substring] = []
        tags = []
        for word in source.split(whereSeparator: \.isWhitespace) {
            if word.hasPrefix("#"), let tag = Todo.tag(from: String(word)), "#" + tag == word {
                if !tags.contains(tag) { tags.append(tag) }
            } else {
                rest.append(word)
            }
        }
        text = rest.joined(separator: " ")
        for form in Self.forms {
            for (range, match) in Self.places(of: form.pattern, in: text) {
                let left = text.replacingCharacters(in: range, with: "").trimmingCharacters(in: .whitespaces)
                guard !left.isEmpty, let day = form.day(match, now) else { continue }
                (text, self.day) = (left, day)
                return
            }
        }
    }

    // MARK: Days

    private struct Form {
        let pattern: String
        let day: ([String], Date) -> Date?

        init(_ pattern: String, _ day: @escaping ([String], Date) -> Date?) {
            (self.pattern, self.day) = (pattern, day)
        }
    }

    private static let weekdays: [String] = ["一", "二", "三", "四", "五", "六", "日"]

    /// The first that fits counts.
    private static let forms: [Form] = [
        Form("大後天") { _, now in Day.adding(3, to: now) },
        Form("後天") { _, now in Day.adding(2, to: now) },
        Form("明天|明日") { _, now in Day.adding(1, to: now) },
        Form("今天|今日|今晚") { _, now in Day.start(of: now) },
        Form("(下)?(?:週|周|星期|禮拜)([一二三四五六日天])") { match, now in
            guard let wanted = weekdays.firstIndex(of: match[2] == "天" ? "日" : match[2]) else { return nil }
            let today = Day.daysSinceMonday(now)
            let days = match[1].isEmpty ? (wanted - today + 7) % 7 : 7 - today + wanted
            return Day.adding(days, to: now)
        },
        Form("@?([0-9]{4}-[0-9]{2}-[0-9]{2})") { match, _ in Day.date(from: match[1]) },
        Form("([0-9]{1,2})(?:/|月)([0-9]{1,2})日?") { match, now in
            guard let month = Int(match[1]), let day = Int(match[2]), let year = Int(Day.stamp(of: now).prefix(4))
            else { return nil }
            func place(in year: Int) -> Date? {
                Day.date(from: String(format: "%04d-%02d-%02d", year, month, day))
            }
            guard let date = place(in: year) else { return nil }
            // A date that is over is meant for the next year.
            return date >= Day.start(of: now) ? date : place(in: year + 1)
        },
    ]

    /// Where `pattern` stands at the start and at the end of `text`, and its groups.
    private static func places(of pattern: String, in text: String) -> [(Range<String.Index>, [String])] {
        let whole = NSRange(text.startIndex..., in: text)
        return ["^(?:\(pattern))(?=\\s|[^0-9\\s/])\\s*", "\\s+(?:\(pattern))$"].compactMap { pattern in
            guard let regex = try? NSRegularExpression(pattern: pattern),
                let match = regex.firstMatch(in: text, range: whole), let range = Range(match.range, in: text)
            else { return nil }
            let groups = (0..<match.numberOfRanges).map { index in
                Range(match.range(at: index), in: text).map { String(text[$0]) } ?? ""
            }
            return (range, groups)
        }
    }
}
