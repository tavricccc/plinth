import Foundation

struct Note: Identifiable, Hashable, Sendable {
    /// Path in the vault.
    var id: String
    var excerpt: String
    var modified: Date
    /// Beginning of the note, for its card.
    var lines: [PreviewLine] = []
    /// What its links to other notes say.
    var links: [String] = []

    var name: String { Vault.displayName(of: id) }
    var folder: String { Vault.folder(of: id) }
    /// An HTML file, which can be read but not written.
    var isPage: Bool { Vault.isPage(id) }
    var isMarkdown: Bool { Vault.isMarkdown(id) }

    /// Tells the kinds of files apart where only names stand.
    var symbol: String { isPage ? "doc.richtext" : Vault.isTypst(id) ? "doc.plaintext" : "doc.text" }
}

/// One line of the miniature of a note.
struct PreviewLine: Hashable, Sendable {
    enum Kind: Hashable, Sendable {
        case heading(Int), text, bullet, number(String), task(Bool), quote, code, rule
        /// Path of the picture in the vault.
        case picture(String)
    }

    var kind: Kind
    var text = ""
    var depth = 0

    static let limit = 12

    /// The lines that fit on a card, without a heading that only repeats the name.
    static func lines(of blocks: [Block], name: String, folder: String) -> [PreviewLine] {
        var lines: [PreviewLine] = []
        add(blocks, folder: folder, to: &lines)
        if case .heading = lines.first?.kind, lines[0].text == name { lines.removeFirst() }
        return Array(lines.prefix(limit))
    }

    private static func add(
        _ blocks: [Block], as kind: Kind = .text, depth: Int = 0, folder: String, to lines: inout [PreviewLine]
    ) {
        let isItem = switch kind {
        case .bullet, .number, .task: true
        default: false
        }
        var kind = kind
        for block in blocks {
            guard lines.count <= limit else { return }
            switch block {
            case .heading(let level, let runs): add(runs, .heading(level), depth, folder, to: &lines)
            case .paragraph(let runs): add(runs, kind, depth, folder, to: &lines)
            case .code(_, let text):
                for line in text.split(separator: "\n").prefix(4) {
                    lines.append(PreviewLine(kind: .code, text: String(line), depth: depth))
                }
            case .quote(_, let blocks): add(blocks, as: .quote, depth: depth, folder: folder, to: &lines)
            case .list(let start, let items):
                for (i, item) in items.enumerated() {
                    let mark: Kind = item.checked.map(Kind.task) ?? start.map { .number("\($0 + i).") } ?? .bullet
                    add(item.blocks, as: mark, depth: depth + (isItem ? 1 : 0), folder: folder, to: &lines)
                }
            case .table(let table):
                for row in table.rows.prefix(4) {
                    let text = row.map(\.plainText).joined(separator: "   ")
                    lines.append(PreviewLine(kind: .text, text: text, depth: depth))
                }
            case .math(let source): lines.append(PreviewLine(kind: .code, text: source, depth: depth))
            case .rule: lines.append(PreviewLine(kind: .rule))
            }
            // Only the first paragraph of an item has its mark.
            if isItem { kind = .text }
        }
    }

    private static func add(
        _ runs: [Run], _ kind: Kind, _ depth: Int, _ folder: String, to lines: inout [PreviewLine]
    ) {
        for run in runs {
            guard let link = run.image?.url, !lines.contains(where: \.isPicture),
                let file = NoteEditor.localImage(link, in: Vault.url(folder))
            else { continue }
            let root = Vault.root.standardizedFileURL.path + "/"
            lines.append(PreviewLine(kind: .picture(String(file.path.dropFirst(root.count)))))
        }
        var text = runs.plainText.trimmingCharacters(in: .whitespacesAndNewlines)
        if case .task = kind { text = Todo.words(of: text) }
        if !text.isEmpty { lines.append(PreviewLine(kind: kind, text: String(text.prefix(160)), depth: depth)) }
    }

    private var isPicture: Bool { if case .picture = kind { true } else { false } }
}

/// Contents of all notes, kept in memory for the list and for search.
actor NoteIndex {
    private struct Entry {
        var modified: Date
        var size: Int
        var text: String
        var excerpt: String
        var lines: [PreviewLine]
        var links: [String]
        var todos: [Todo]
        var thoughts: [Thought]
    }

    private var entries: [String: Entry] = [:]

    struct Listing: Sendable {
        var notes: [Note] = []
        var folders: [String] = []
        var todos: [Todo] = []
        /// What was jotted down, by the note it is in.
        var thoughts: [String: [Thought]] = [:]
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
            guard !name.hasPrefix("."), Vault.isNote(path) || Vault.isPage(path) else { continue }
            let modified = attributes[.modificationDate] as? Date ?? .distantPast
            let size = (attributes[.size] as? NSNumber)?.intValue ?? 0
            if let known = entries[path], known.modified == modified, known.size == size {
                found[path] = known
            } else if let data = try? Data(contentsOf: Vault.url(raw)) {
                let text = (try? TextFormat.decode(data).0) ?? String(decoding: data, as: UTF8.self)
                let name = Vault.stem(of: path)
                if Vault.isPage(path) {
                    let blocks = DayleafCore.parse(page: text).blocks
                    found[path] = Entry(
                        modified: modified, size: size, text: blocks.map(\.plainText).joined(separator: "\n"),
                        excerpt: Self.excerpt(of: blocks, name: name),
                        lines: PreviewLine.lines(of: blocks, name: name, folder: Vault.folder(of: path)),
                        links: [], todos: [], thoughts: [])
                    continue
                }
                if Vault.isTypst(path) {
                    let blocks = DayleafCore.parse(typst: text, lines: PreviewLine.limit).blocks
                    found[path] = Entry(
                        modified: modified, size: size, text: text, excerpt: Self.excerpt(of: blocks, name: name),
                        lines: PreviewLine.lines(of: blocks, name: name, folder: Vault.folder(of: path)),
                        links: [], todos: [], thoughts: [])
                    continue
                }
                let blocks = DayleafCore.parse(String(text.prefix(3000))).blocks
                found[path] = Entry(
                    modified: modified, size: size, text: text,
                    excerpt: Self.excerpt(of: blocks, name: name),
                    lines: PreviewLine.lines(of: blocks, name: name, folder: Vault.folder(of: path)),
                    links: Links.targets(in: text),
                    // The checkboxes of a template are no tasks yet.
                    todos: Vault.isTemplate(path) ? [] : Todo.all(in: text, of: path),
                    thoughts: Day.place(of: path)?.part == .thoughts ? Thought.all(in: text, of: path) : [])
            }
        }
        entries = found
        let notes = found.map { path, entry in
            Note(
                id: path, excerpt: entry.excerpt, modified: entry.modified, lines: entry.lines, links: entry.links)
        }.sorted { ($0.modified, $1.id) > ($1.modified, $0.id) }
        return Listing(
            notes: notes,
            folders: folders.sorted { $0.localizedStandardCompare($1) == .orderedAscending },
            // Not by the time of the last change, which ticking one off would be.
            todos: found.values.map(\.todos).filter { !$0.isEmpty }
                .sorted { a, b in a[0].note == Todo.inbox || (b[0].note != Todo.inbox && a[0].note < b[0].note) }
                .flatMap { $0 },
            thoughts: found.mapValues(\.thoughts).filter { !$0.value.isEmpty }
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
            // Daily notes are found by the date in either form.
            let name = "\(Vault.displayName(of: path))\n\(Vault.stem(of: path))"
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
            let excerpt = match.map { Self.snippet(entry.text, around: $0, isMarkdown: !Vault.isTypst(path)) } ?? entry.excerpt
            hits.append((Note(id: path, excerpt: excerpt, modified: entry.modified), inName))
        }
        return hits.sorted {
            $0.inName != $1.inName ? $0.inName : $0.note.modified > $1.note.modified
        }.map(\.note)
    }

    private static func snippet(_ text: String, around match: Range<String.Index>, isMarkdown: Bool) -> String {
        let line = text.lineRange(for: match)
        // Where links lead is only of interest if that is what was looked for.
        let plain = String(text[line])
            .replacing(/!?\[\[(?:[^\]|]*\|)?([^\]]*)\]\]/) { String($0.1) }
            .replacing(/!?\[([^\]]*)\]\([^)]*\)/) { String($0.1) }
        if isMarkdown, plain != text[line], let place = plain.range(of: text[match]) { return snippet(plain, around: place, isMarkdown: isMarkdown) }
        let start = text.index(match.lowerBound, offsetBy: -12, limitedBy: line.lowerBound)
            ?? line.lowerBound
        let end = text.index(match.upperBound, offsetBy: 80, limitedBy: line.upperBound)
            ?? line.upperBound
        var excerpt = String(text[start..<end])
        if isMarkdown {
            excerpt = excerpt.replacing(/^\s*(#{1,6}\s+|>\s?|[-*+]\s+(\[[ xX]\]\s+)?|\d+[.)]\s+)+/, with: "")
                .replacing(/\*\*|~~|==|`/, with: "")
        }
        excerpt = excerpt.trimmingCharacters(in: .whitespacesAndNewlines)
        return start > line.lowerBound ? "…\(excerpt)" : excerpt
    }

    /// First words of a note, without a heading that only repeats its name.
    private static func excerpt(of blocks: [Block], name: String) -> String {
        var parts: [String] = []
        var length = 0
        for block in blocks {
            let plain: String
            if case .list(let start, let items) = block {
                plain = items.enumerated().map { index, item in
                    let marker = start.map { "\($0 + index)." } ?? "•"
                    let words = item.blocks.map(\.plainText).joined(separator: " ")
                    return marker + "  " + (item.checked == nil ? words : Todo.words(of: words))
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
