import Foundation

/// An unfinished task in one of the notes.
struct OpenTask: Identifiable, Hashable, Sendable {
    /// Path of its note.
    var note: String
    /// Start of its line, in UTF-16.
    var location: Int
    /// What follows the checkbox, as it is written.
    var source: String
    /// The same without Markdown.
    var text: String

    var id: String { "\(note)#\(location)" }

    static func all(in text: String, of note: String) -> [OpenTask] {
        guard text.contains("[ ]") else { return [] }
        let whole = text as NSString
        return PlinthCore.spans(text).filter { $0.kind == .task && $0.b == 0 }.compactMap { span in
            let line = whole.lineRange(for: NSRange(location: span.start, length: 0))
            let source = whole.substring(with: NSRange(location: span.end, length: NSMaxRange(line) - span.end))
                .trimmingCharacters(in: .whitespacesAndNewlines)
            guard !source.isEmpty else { return nil }
            let plain = PlinthCore.parse(source).blocks.first?.plainText ?? ""
            return OpenTask(
                note: note, location: line.location, source: source, text: plain.isEmpty ? source : plain)
        }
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
