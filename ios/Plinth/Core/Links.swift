import Foundation

/// Keeps pictures in place when notes or folders move: their paths are relative to the note.
enum Links {
    /// Contents of a note with its picture paths as seen from `target`, or `nil` if they stay the
    /// same. Called before the note moves.
    static func adjusted(_ path: String, movedTo target: String) -> Data? {
        rewrite(path, to: Vault.folder(of: target)) { $0 }
    }

    /// New contents of the notes whose picture paths change when the folder `path` becomes `target`,
    /// by their old paths. Called before the folder moves.
    static func adjusted(for path: String, movedTo target: String, notes: [String]) -> [String: Data] {
        func moved(_ old: String) -> String {
            Vault.contains(path, old) ? target + old.dropFirst(path.count) : old
        }
        var changes: [String: Data] = [:]
        for note in notes {
            changes[note] = rewrite(note, to: Vault.folder(of: moved(note)), moved)
        }
        return changes
    }

    private static func rewrite(
        _ note: String, to folder: String, _ moved: (String) -> String
    ) -> Data? {
        guard let data = try? Data(contentsOf: Vault.url(note)),
            let (text, format) = try? TextFormat.decode(data), text.contains("](")
        else { return nil }
        let root = Vault.root.standardizedFileURL.path + "/"
        let result = NSMutableString(string: text)
        for span in PlinthCore.spans(text).reversed() where span.kind == .image {
            let link = result.substring(with: span.extra)
            guard let file = NoteEditor.localImage(link, in: Vault.url(Vault.folder(of: note))),
                file.path.hasPrefix(root)
            else { continue }
            let picture = String(file.path.dropFirst(root.count)).precomposedStringWithCanonicalMapping
            let target = relative(moved(picture), from: folder)
            let current = relative(picture, from: Vault.folder(of: note))
            if target != current { result.replaceCharacters(in: span.extra, with: escaped(target, like: link)) }
        }
        return result as String == text ? nil : format.encode(result as String)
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
