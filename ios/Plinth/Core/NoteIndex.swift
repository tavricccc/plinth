import Foundation

struct Note: Identifiable, Hashable, Sendable {
    /// Path in the vault.
    var id: String
    var excerpt: String
    var modified: Date

    var name: String { Vault.displayName(of: id) }
    var folder: String { Vault.folder(of: id) }
}

/// Contents of all notes, kept in memory for the list and for search.
actor NoteIndex {
    private struct Entry {
        var modified: Date
        var size: Int
        var text: String
        var excerpt: String
    }

    private var entries: [String: Entry] = [:]

    struct Listing: Sendable {
        var notes: [Note] = []
        var folders: [String] = []
    }

    /// Reads files that changed since the last call.
    func refresh() -> Listing {
        var found: [String: Entry] = [:]
        var folders: [String] = []
        let files = FileManager.default.enumerator(atPath: Vault.root.path)
        while let raw = files?.nextObject() as? String {
            let path = raw.precomposedStringWithCanonicalMapping
            let name = (path as NSString).lastPathComponent
            let attributes = files?.fileAttributes ?? [:]
            if attributes[.type] as? FileAttributeType == .typeDirectory {
                if name.hasPrefix(".") || name == "assets" || name.hasSuffix(".assets") {
                    files?.skipDescendants()
                } else {
                    folders.append(path)
                }
                continue
            }
            guard !name.hasPrefix("."), Vault.isNote(path) else { continue }
            let modified = attributes[.modificationDate] as? Date ?? .distantPast
            let size = (attributes[.size] as? NSNumber)?.intValue ?? 0
            if let known = entries[path], known.modified == modified, known.size == size {
                found[path] = known
            } else if let data = try? Data(contentsOf: Vault.url(raw)) {
                let text = String(decoding: data, as: UTF8.self)
                let excerpt = Self.excerpt(of: text, name: Vault.stem(of: path))
                found[path] = Entry(modified: modified, size: size, text: text, excerpt: excerpt)
            }
        }
        entries = found
        let notes = found.map { Note(id: $0.key, excerpt: $0.value.excerpt, modified: $0.value.modified) }
        return Listing(
            notes: notes.sorted { ($0.modified, $1.id) > ($1.modified, $0.id) },
            folders: folders.sorted { $0.localizedStandardCompare($1) == .orderedAscending }
        )
    }

    /// Notes that contain every word of `query`, those with a match in the name first. The excerpt
    /// shows the first match.
    func search(_ query: String) -> [Note] {
        let words = query.split(whereSeparator: \.isWhitespace).map(String.init)
        guard !words.isEmpty else { return [] }
        let options: String.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
        var hits: [(note: Note, inName: Bool)] = []
        for (path, entry) in entries {
            let name = Vault.displayName(of: path)
            var match: Range<String.Index>?
            var inName = false
            let all = words.allSatisfy { word in
                let named = name.range(of: word, options: options) != nil
                let place = entry.text.range(of: word, options: options)
                inName = inName || named
                match = match ?? place
                return named || place != nil
            }
            guard all else { continue }
            let excerpt = match.map { Self.snippet(entry.text, around: $0) } ?? entry.excerpt
            hits.append((Note(id: path, excerpt: excerpt, modified: entry.modified), inName))
        }
        return hits.sorted {
            $0.inName != $1.inName ? $0.inName : $0.note.modified > $1.note.modified
        }.map(\.note)
    }

    private static func snippet(_ text: String, around match: Range<String.Index>) -> String {
        let line = text.lineRange(for: match)
        let start = text.index(match.lowerBound, offsetBy: -12, limitedBy: line.lowerBound)
            ?? line.lowerBound
        let end = text.index(match.upperBound, offsetBy: 80, limitedBy: line.upperBound)
            ?? line.upperBound
        let excerpt = text[start..<end].trimmingCharacters(in: .whitespacesAndNewlines)
        return start > line.lowerBound ? "…\(excerpt)" : excerpt
    }

    /// First words of a note, without a heading that only repeats its name.
    static func excerpt(of text: String, name: String) -> String {
        var parts: [String] = []
        var length = 0
        for block in PlinthCore.parse(String(text.prefix(3000))).blocks {
            let plain: String
            if case .list(let start, let items) = block {
                plain = items.enumerated().map { index, item in
                    let marker = start.map { "\($0 + index)." } ?? "•"
                    return marker + "  " + item.blocks.map(\.plainText).joined(separator: " ")
                }.joined(separator: "\n")
            } else {
                plain = block.plainText.trimmingCharacters(in: .whitespacesAndNewlines)
            }
            if plain.isEmpty || (parts.isEmpty && plain == name) { continue }
            parts.append(plain)
            length += plain.count
            if length > 120 { break }
        }
        return String(parts.joined(separator: "\n").replacing(/[ \t]{3,}/, with: " ").prefix(160))
    }
}

extension Block {
    var plainText: String {
        switch self {
        case .heading(_, let runs), .paragraph(let runs): runs.plainText
        case .code(_, let text): text
        case .quote(_, let blocks): blocks.map(\.plainText).joined(separator: " ")
        case .list(_, let items):
            items.map { $0.blocks.map(\.plainText).joined(separator: " ") }.joined(separator: " ")
        case .table(let table):
            table.rows.map { $0.map(\.plainText).joined(separator: " ") }.joined(separator: " ")
        case .math(let source): source
        case .rule: ""
        }
    }
}

extension [Run] {
    var plainText: String { filter { $0.image == nil }.map(\.text).joined() }
}
