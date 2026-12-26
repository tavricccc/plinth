import Foundation

/// What `![[note]]` leads to.
enum NoteEmbed: Equatable {
    case found(String)
    case missing
    /// Several notes have that name.
    case ambiguous([String])

    /// Second line of the card.
    var detail: String? {
        switch self {
        case .found(let path): Vault.folder(of: path).isEmpty ? nil : Vault.folder(of: path)
        case .missing: "找不到這則筆記"
        case .ambiguous(let paths): "有 \(paths.count) 則同名筆記"
        }
    }
}

/// Links between notes, and from notes to pictures.
enum Links {
    /// The note that a link in the note at `path` leads to.
    static func resolve(_ link: String, from path: String, in notes: [String]) -> String? {
        let target = (link.removingPercentEncoding ?? link)
            .split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false)[0]
            .trimmingCharacters(in: .whitespaces).precomposedStringWithCanonicalMapping
        guard !target.isEmpty else { return nil }
        var parts = Vault.folder(of: path).split(separator: "/").map(String.init)
        for part in target.split(separator: "/") where part != "." {
            if part == ".." { _ = parts.popLast() } else { parts.append(String(part)) }
        }
        let name = name(of: target)
        // As seen from the note, then from the top, then whatever has that name.
        for place in [parts.joined(separator: "/"), target] {
            if let match = notes.first(where: { $0 == place || $0 == place + ".md" }) { return match }
        }
        // Only Markdown is found without its extension.
        guard !Vault.isTypst(target) else {
            let file = (target as NSString).lastPathComponent
            return notes.first { ($0 as NSString).lastPathComponent.caseInsensitiveCompare(file) == .orderedSame }
        }
        return notes.first { Vault.isMarkdown($0) && Vault.stem(of: $0).caseInsensitiveCompare(name) == .orderedSame }
    }

    /// The note that `![[target]]` in a note in `folder` shows. Unlike a link it takes the only note of
    /// that name, with the rules of the desktop app, so that moving notes never makes it show another.
    static func embed(_ target: String, in folder: String, of notes: [String]) -> NoteEmbed {
        let name = target.prefix { $0 != "#" }.trimmingCharacters(in: .whitespaces)
            .precomposedStringWithCanonicalMapping
        guard !name.isEmpty else { return .missing }
        let files = ["", ".md", ".markdown"].map { name + $0 }
        guard name.contains("/") else {
            let found = notes.filter { note in files.contains { note == $0 || note.hasSuffix("/" + $0) } }
            return found.count > 1 ? .ambiguous(found) : found.first.map(NoteEmbed.found) ?? .missing
        }
        let isRelative = name.hasPrefix("./") || name.hasPrefix("../")
        var parts = isRelative ? folder.split(separator: "/").map(String.init) : []
        for part in name.split(separator: "/") where part != "." {
            guard part == ".." else { parts.append(String(part)); continue }
            guard parts.popLast() != nil else { return .missing }
        }
        let path = parts.joined(separator: "/")
        return notes.first { $0 == path || $0 == path + ".md" || $0 == path + ".markdown" }
            .map(NoteEmbed.found) ?? .missing
    }

    /// Name of the note that a link means, whether it exists or not.
    static func name(of link: String) -> String {
        let target = String((link.removingPercentEncoding ?? link).prefix { $0 != "#" })
        return Vault.isNote(target) ? Vault.stem(of: target) : (target as NSString).lastPathComponent
    }

    /// Markdown of a link to the note at `path`, which names the folder only if it has to.
    static func markdown(to path: String, in notes: [String]) -> String {
        let name = Vault.stem(of: path)
        let isOnly = !notes.contains { $0 != path && Vault.isMarkdown($0) && Vault.stem(of: $0).caseInsensitiveCompare(name) == .orderedSame }
        let target = isOnly ? name : (path as NSString).deletingPathExtension
        let label = Vault.displayName(of: path)
        return label == target ? "[[\(target)]]" : "[[\(target)|\(label)]]"
    }

    /// Targets of all links to notes in `text`.
    static func targets(in text: String) -> [String] {
        guard text.contains("[[") || text.contains("](") else { return [] }
        return text.matches(of: /\[\[([^\[\]|#\n]+)/).map { String($0.1) }
            + text.matches(of: /\]\(([^()\s]+\.(?:md|markdown|typ))(?:#[^()\s]*)?\)/).map { String($0.1) }
    }

    /// New contents of the notes in `candidates` whose links change when every note at `path` goes to
    /// `moved(path)`, by their old paths. Called before anything moves, because only links to files
    /// that exist are adjusted.
    static func changes(
        in candidates: [String], of notes: [String], _ moved: (String) -> String
    ) -> [String: Data] {
        var changes: [String: Data] = [:]
        for note in candidates where Vault.isMarkdown(note) {
            guard let data = try? Data(contentsOf: Vault.url(note)),
                let (text, format) = try? TextFormat.decode(data)
            else { continue }
            let pictures = adjusted(
                text, from: Vault.folder(of: note), to: Vault.folder(of: moved(note)), moved)
            let result = renamed(pictures, from: note, in: notes, moved)
            if result != text { changes[note] = format.encode(result) }
        }
        return changes
    }

    /// `text` with its `[[links]]` following the notes they lead to.
    private static func renamed(
        _ text: String, from note: String, in notes: [String], _ moved: (String) -> String
    ) -> String {
        guard text.contains("[[") else { return text }
        return text.replacing(/\[\[([^\[\]|#\n]+)/) { match in
            let target = String(match.1)
            guard let path = resolve(target, from: note, in: notes), moved(path) != path else {
                return String(match.0)
            }
            // Only Markdown is found without its extension.
            let full = Vault.isMarkdown(path) ? (moved(path) as NSString).deletingPathExtension : moved(path)
            let new = target.contains("/") ? full : (full as NSString).lastPathComponent
            return "[[" + new
        }
    }

    /// `text` with its picture paths, which are relative, as seen from another folder.
    static func adjusted(
        _ text: String, from folder: String, to target: String, _ moved: (String) -> String = { $0 }
    ) -> String {
        guard text.contains("](") else { return text }
        let root = Vault.root.standardizedFileURL.path + "/"
        let result = NSMutableString(string: text)
        for span in DayleafCore.spans(text).reversed() where span.kind == .image {
            let link = result.substring(with: span.extra)
            guard let file = NoteEditor.localImage(link, in: Vault.url(folder)), file.path.hasPrefix(root)
            else { continue }
            let picture = String(file.path.dropFirst(root.count)).precomposedStringWithCanonicalMapping
            let new = relative(moved(picture), from: target)
            if new != relative(picture, from: folder) {
                result.replaceCharacters(in: span.extra, with: escaped(new, like: link))
            }
        }
        return result as String
    }

    /// Link to the picture at `path` in a note in `folder`.
    static func picture(_ path: String, from folder: String) -> String {
        escaped(relative(path, from: folder), like: "")
    }

    private static func relative(_ path: String, from folder: String) -> String {
        let source = folder.split(separator: "/")
        let target = path.split(separator: "/")
        let shared = zip(source, target).prefix { $0 == $1 }.count
        return (source.dropFirst(shared).map { _ in ".." } + target.dropFirst(shared)).joined(separator: "/")
    }

    /// Names with spaces or parentheses would end the link early.
    private static func escaped(_ path: String, like link: String) -> String {
        let path = link.contains("%")
            ? path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? path : path
        return path.replacingOccurrences(of: " ", with: "%20")
            .replacingOccurrences(of: "(", with: "%28").replacingOccurrences(of: ")", with: "%29")
    }
}
