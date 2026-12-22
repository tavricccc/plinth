import Foundation

/// A task in one of the notes: `- [ ] 交英文作業 #學校 @2026-12-23`.
struct Todo: Identifiable, Hashable, Sendable {
    /// Where tasks go that belong to no note.
    static let inbox = "待辦.md"

    /// Stays the same while other tasks of the note change.
    var id: String
    /// Path of its note.
    var note: String
    /// Start of its line, in UTF-16.
    var location: Int
    /// What follows the checkbox, as it is written.
    var source: String
    /// The same without the tags and the date.
    var body: String
    /// `body` without Markdown.
    var text: String
    var tags: [String]
    /// The day it is for. In the note of a day it is for that day unless it says something else.
    var day: Date?
    var isDone: Bool

    func isLate(_ now: Date = .now) -> Bool {
        day.map { $0 < Day.start(of: now) } ?? false
    }

    static func all(in text: String, of note: String) -> [Todo] {
        guard text.contains("[ ]") || text.contains("[x]") || text.contains("[X]") else { return [] }
        let whole = text as NSString
        let noteDay = Day.date(of: note)
        var seen: [String: Int] = [:]
        return PlinthCore.spans(text).filter { $0.kind == .task }.compactMap { span in
            let line = whole.lineRange(for: NSRange(location: span.start, length: 0))
            let source = whole.substring(with: NSRange(location: span.end, length: NSMaxRange(line) - span.end))
                .trimmingCharacters(in: .whitespacesAndNewlines)
            let parts = Parts(source)
            guard !parts.body.isEmpty else { return nil }
            let plain = PlinthCore.parse(parts.body).blocks.first?.plainText ?? ""
            let count = seen[source, default: 0]
            seen[source] = count + 1
            return Todo(
                id: "\(note)#\(source)#\(count)", note: note, location: line.location, source: source,
                body: parts.body, text: plain.isEmpty ? parts.body : plain, tags: parts.tags,
                day: parts.day ?? noteDay, isDone: span.b == 1)
        }
    }

    /// What is written for a task: its text, then its tags, then its date.
    static func source(_ body: String, tags: [String], day: Date?) -> String {
        let parts = Parts(body)
        let all = parts.tags + tags.filter { !parts.tags.contains($0) }
        return ([parts.body] + all.map { "#" + $0 } + [(day ?? parts.day).map { "@" + Day.stamp(of: $0) }])
            .compactMap { $0 }.joined(separator: " ")
    }

    /// What a task says, without its tags and its date.
    static func words(of source: String) -> String { Parts(source).body }

    /// `raw` as the name of a tag, or `nil` if nothing is left of it.
    static func tag(from raw: String) -> String? {
        let name = raw.split(whereSeparator: { $0.isWhitespace || $0 == "#" }).joined(separator: "-")
        return isTag(name) ? name : nil
    }

    private static func isTag(_ name: String) -> Bool {
        name.contains(where: \.isLetter)
            && name.allSatisfy { $0.isLetter || $0.isNumber || "_-/".contains($0) }
    }

    /// A task taken apart. Words that are a tag or a date count, wherever they stand.
    private struct Parts {
        var body = ""
        var tags: [String] = []
        var day: Date?

        init(_ source: String) {
            var words: [Substring] = []
            for word in source.split(separator: " ") {
                let rest = String(word.dropFirst())
                if word.hasPrefix("#"), isTag(rest) {
                    if !tags.contains(rest) { tags.append(rest) }
                } else if word.hasPrefix("@"), let date = Day.date(from: rest) {
                    day = date
                } else {
                    words.append(word)
                }
            }
            body = words.joined(separator: " ")
        }
    }
}

extension [Todo] {
    /// Those that are for `day`. Today also has what is left from the days before, and what was
    /// `ticked` just now.
    func due(on day: Date, keeping ticked: Set<String> = [], now: Date = .now) -> [Todo] {
        let isToday = Day.isSame(day, now)
        return filter { todo in
            guard let due = todo.day else { return false }
            return Day.isSame(due, day) || (isToday && todo.isLate(now) && (!todo.isDone || ticked.contains(todo.id)))
        }.byDay
    }

    /// The earliest first; those of one day in the order they were written.
    var byDay: [Todo] {
        enumerated().sorted { a, b in
            let (first, second) = (a.element.day ?? .distantFuture, b.element.day ?? .distantFuture)
            return first == second ? a.offset < b.offset : first < second
        }.map(\.element)
    }
}

extension String {
    /// This text with more blocks at its end. Items join a list that is there already.
    func appending(blocks: String) -> String {
        func isItem(_ line: Substring?) -> Bool { line?.firstMatch(of: /^\s*([-*+]|\d+[.)])\s/) != nil }
        let old = replacing(/\s+$/, with: "")
        let new = blocks.trimmingCharacters(in: .newlines)
        guard !old.isEmpty else { return new + "\n" }
        let joins = isItem(old.split(separator: "\n").last) && isItem(new.split(separator: "\n").first)
        return old + (joins ? "\n" : "\n\n") + new + "\n"
    }

    /// Nested items on their own, without the indent of the list they were in.
    var dedented: String {
        let indent = prefix { $0 == " " || $0 == "\t" }
        guard !indent.isEmpty else { return self }
        return split(separator: "\n", omittingEmptySubsequences: false)
            .map { $0.hasPrefix(indent) ? $0.dropFirst(indent.count) : $0 }.joined(separator: "\n")
    }
}
