import Foundation

/// The folder of notes. Paths are relative, use `/` and NFC, the same form the sync engine uses. An
/// absolute path is a file outside of it that was opened from the Files app and is never synced.
enum Vault {
    /// Visible in the Files app.
    static let root = URL.documentsDirectory
    /// Everything that must neither be synced nor shown in the Files app.
    static let support = URL.applicationSupportDirectory.appending(path: "Dayleaf")

    /// Held by whoever touches files in the vault. The sync engine holds it too, except while it
    /// waits for the network, so a save can never land between its check and its write.
    static let lock = NSLock()

    static let noteExtensions: Set<String> = ["md", "markdown", "txt", typst]
    /// Notes that are typeset instead of being Markdown.
    static let typst = "typ"
    /// Files that are shown as a page and not written here.
    static let pageExtensions: Set<String> = ["html", "htm"]
    static let untitled = "未命名"
    private static let conflictMark = ".sync-conflict-"

    static func isLocal(_ path: String) -> Bool { path.hasPrefix("/") }

    static func url(_ path: String) -> URL {
        isLocal(path) ? URL(filePath: path) : root.appending(path: path)
    }

    /// Path of a folder in the vault; that of any other folder is empty.
    static func path(of folder: URL) -> String {
        let root = root.standardizedFileURL.path + "/"
        let path = folder.standardizedFileURL.path
        guard path.hasPrefix(root) else { return "" }
        return path.dropFirst(root.count).precomposedStringWithCanonicalMapping
    }

    static func isNote(_ path: String) -> Bool {
        noteExtensions.contains((path as NSString).pathExtension.lowercased())
    }

    static func isPage(_ path: String) -> Bool {
        pageExtensions.contains((path as NSString).pathExtension.lowercased())
    }

    static func isTypst(_ path: String) -> Bool { (path as NSString).pathExtension.lowercased() == typst }

    /// A note that the rules of Markdown apply to: links, tasks, properties and blocks.
    static func isMarkdown(_ path: String) -> Bool { isNote(path) && !isTypst(path) }

    /// Whether `path` is one of the user's own templates; see `crates/dayleaf-config/src/templates.rs`.
    static func isTemplate(_ path: String) -> Bool { folder(of: path).lowercased() == "templates" }

    static func folder(of path: String) -> String { (path as NSString).deletingLastPathComponent }

    /// Whether `path` lies in `folder` or a folder in it.
    static func contains(_ folder: String, _ path: String) -> Bool { path.hasPrefix(folder + "/") }

    static func join(_ folder: String, _ name: String) -> String {
        folder.isEmpty ? name : "\(folder)/\(name)"
    }

    /// File name without its extension.
    static func stem(of path: String) -> String {
        ((path as NSString).lastPathComponent as NSString).deletingPathExtension
    }

    /// Name shown to the user.
    static func displayName(of path: String) -> String {
        if let place = Day.place(of: path) {
            return Day.title(of: place.date) + (place.part == .diary ? "" : " " + place.part.title)
        }
        let stem = stem(of: path)
        guard let mark = stem.range(of: conflictMark) else { return stem }
        return "\(stem[..<mark.lowerBound]) 衝突副本"
    }

    static func isUntitled(_ path: String) -> Bool {
        stem(of: path).wholeMatch(of: /未命名( \d+)?/) != nil
    }

    /// Where the other version of a note goes when both were changed in the same place.
    static func conflictPath(for path: String) -> String {
        let ext = (path as NSString).pathExtension
        // Only the opened file itself may be touched outside of the vault, not its folder. The name
        // must not make it a version of a note that happens to be called the same.
        if isLocal(path) { return freePath("\(stem(of: path)) 衝突副本", extension: ext, in: "") }
        let seconds = Int(Date.now.timeIntervalSince1970)
        let names = (seconds...).lazy.map { "\(stem(of: path))\(conflictMark)\($0).\(ext)" }
        return join(folder(of: path), names.first { !exists(join(folder(of: path), $0)) }!)
    }

    private static func exists(_ path: String) -> Bool {
        FileManager.default.fileExists(atPath: url(path).path)
    }

    /// A note and the version of it that sync could not merge.
    struct Versions: Hashable, Identifiable {
        var id: Self { self }
        var note: String
        var copy: String
    }

    /// The pair that `path` belongs to, whichever of the two it is; the oldest copy comes first.
    static func versions(of path: String, in paths: [String]) -> Versions? {
        func original(_ path: String) -> String? {
            let stem = stem(of: path)
            guard let mark = stem.range(of: conflictMark) else { return nil }
            return join(folder(of: path), "\(stem[..<mark.lowerBound]).\((path as NSString).pathExtension)")
        }
        if let note = original(path) {
            return paths.contains(note) ? Versions(note: note, copy: path) : nil
        }
        // Only what begins like the note is looked at closely: this is asked whenever the note is drawn.
        let start = (path as NSString).deletingPathExtension
        return paths.filter { $0.hasPrefix(start) && original($0) == path }.min().map { Versions(note: path, copy: $0) }
    }

    /// Makes `raw` a file name that every device accepts, or `nil` if nothing is left of it.
    static func fileName(from raw: String) -> String? {
        let forbidden = CharacterSet(charactersIn: "<>:\"/\\|?*").union(.controlCharacters)
        let cleaned = raw.components(separatedBy: forbidden).joined(separator: " ")
            .replacing(/\s+/, with: " ")
            .trimmingCharacters(in: CharacterSet(charactersIn: ". ~"))
        let name = String(cleaned.prefix(50)).trimmingCharacters(in: .whitespaces)
        let reserved = /(?i)(con|prn|aux|nul|com\d|lpt\d)/
        guard !name.isEmpty, !name.contains(conflictMark), name.wholeMatch(of: reserved) == nil
        else { return nil }
        return name.precomposedStringWithCanonicalMapping
    }

    /// `folder/name.ext`, numbered if that is taken by anything but `current`. Letter case is
    /// ignored, because Windows and macOS ignore it.
    static func freePath(
        _ name: String,
        extension ext: String = "md",
        in folder: String,
        except current: String? = nil
    ) -> String {
        let siblings = (try? FileManager.default.contentsOfDirectory(atPath: url(folder).path)) ?? []
        let taken = Set(siblings.map { $0.precomposedStringWithCanonicalMapping.lowercased() })
        let own = current.map { ($0 as NSString).lastPathComponent.lowercased() }
        var number = 1
        while true {
            let file = number == 1 ? "\(name).\(ext)" : "\(name) \(number).\(ext)"
            let key = file.lowercased()
            if !taken.contains(key) || (key == own && self.folder(of: current ?? "") == folder) {
                return join(folder, file)
            }
            number += 1
        }
    }

    /// `parent/name` as a new folder, numbered if that is taken by anything but `current`.
    static func freeFolder(_ name: String, in parent: String, except current: String? = nil) -> String {
        let siblings = (try? FileManager.default.contentsOfDirectory(atPath: url(parent).path)) ?? []
        var taken = Set(siblings.map { $0.precomposedStringWithCanonicalMapping.lowercased() })
        if let current, folder(of: current) == parent {
            taken.remove((current as NSString).lastPathComponent.lowercased())
        }
        let names = (1...).lazy.map { $0 == 1 ? name : "\(name) \($0)" }
        return join(parent, names.first { !taken.contains($0.lowercased()) } ?? name)
    }

    /// The text of a note, or `nil` if it cannot be read.
    static func text(of path: String) -> String? {
        (try? read(path)).flatMap { $0 }.map { String(decoding: $0, as: UTF8.self) }
    }

    /// Contents of a file, or `nil` if there is none.
    static func read(_ path: String) throws -> Data? {
        do {
            return isLocal(path)
                ? try coordinated(path, writing: false) { try Data(contentsOf: $0) }
                : try Data(contentsOf: url(path))
        } catch let error as CocoaError where error.code == .fileReadNoSuchFile {
            return nil
        }
    }

    static func write(_ data: Data, to path: String) throws {
        if isLocal(path) {
            return try coordinated(path, writing: true) { target in
                // Not every file provider lets the app put a new file next to the old one.
                do { try data.write(to: target, options: .atomic) } catch { try data.write(to: target) }
            }
        }
        let target = url(path)
        try FileManager.default.createDirectory(
            at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
        try data.write(to: target, options: .atomic)
    }

    /// Writes `data`, or deletes the file for `nil`.
    static func put(_ data: Data?, at path: String) throws {
        if let data { try write(data, to: path) } else { try FileManager.default.removeItem(at: url(path)) }
    }

    static func move(_ path: String, to target: String) throws {
        try FileManager.default.createDirectory(
            at: url(target).deletingLastPathComponent(), withIntermediateDirectories: true)
        try FileManager.default.moveItem(at: url(path), to: url(target))
    }

    /// Takes turns with the app or the cloud service that a file outside of the vault belongs to.
    private static func coordinated<T>(
        _ path: String, writing: Bool, _ body: (URL) throws -> T
    ) throws -> T {
        var failure: NSError?
        var result: Result<T, Error>?
        let coordinator = NSFileCoordinator()
        if writing {
            coordinator.coordinate(writingItemAt: url(path), error: &failure) { url in
                result = Result { try body(url) }
            }
        } else {
            coordinator.coordinate(readingItemAt: url(path), error: &failure) { url in
                result = Result { try body(url) }
            }
        }
        guard let result else { throw failure ?? CocoaError(.fileReadUnknown) }
        return try result.get()
    }

    /// Runs `body` while nothing else touches the files.
    static func locked<T>(_ body: () throws -> T) rethrows -> T {
        lock.lock()
        defer { lock.unlock() }
        return try body()
    }
}
