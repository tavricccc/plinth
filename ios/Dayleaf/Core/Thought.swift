import Foundation

/// Something that was jotted down: a paragraph that begins with the time, `14:20 走廊的聲音`, and what
/// follows it up to the next one.
struct Thought: Identifiable, Hashable, Sendable {
    /// Stays the same while other thoughts of the note change.
    var id: String
    /// Path of its note.
    var note: String
    /// Where it is in there, in UTF-16.
    var range: NSRange
    /// `nil` for what was written in front of the first time.
    var time: String?
    var text: String

    /// `text` without Markdown.
    var plainText: String { DayleafCore.parse(text).blocks.map(\.plainText).joined(separator: " ") }

    static func all(in text: String, of note: String) -> [Thought] {
        var thoughts: [Thought] = []
        var seen: [String: Int] = [:]
        var start = text.startIndex
        func finish(at end: String.Index) {
            let written = text[start..<end]
            let source = String(written.replacing(/\s+$/, with: ""))
            let time = time(of: source)
            let body = source.dropFirst(time?.mark.count ?? 0).trimmingCharacters(in: .whitespacesAndNewlines)
            guard !body.isEmpty else { return }
            let range = NSRange(location: text[..<start].utf16.count, length: source.utf16.count)
            let count = seen[source, default: 0]
            seen[source] = count + 1
            thoughts.append(
                Thought(id: "\(note)#\(source)#\(count)", note: note, range: range, time: time?.time, text: body))
        }
        var follows = true
        var index = text.startIndex
        while index < text.endIndex {
            let line = text.lineRange(for: index..<index)
            if follows, line.lowerBound > start, time(of: text[line]) != nil {
                finish(at: line.lowerBound)
                start = line.lowerBound
            }
            follows = text[line].allSatisfy(\.isWhitespace)
            index = line.upperBound
        }
        finish(at: text.endIndex)
        return thoughts
    }

    /// The time that a line begins with, and the same as it is written with the space after it.
    static func time(of line: some StringProtocol) -> (time: String, mark: String)? {
        String(line).prefixMatch(of: /(\d{2}:\d{2})(\s+|$)/).map { (String($0.1), String($0.0)) }
    }

    /// What is written for a thought. Links that stand on their own become cards.
    static func source(_ text: String, time: String?) -> String {
        [time, text.withLinksApart].compactMap { $0 }.joined(separator: " ")
    }
}
