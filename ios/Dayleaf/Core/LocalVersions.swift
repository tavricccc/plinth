import CryptoKit
import Foundation

/// Texts of notes that the server does not have: what was written while nothing could be synced. What
/// was synced is in the history there. Callers hold `Vault.lock`.
///
/// Each note has a folder with its path, and each text in it is named after the time it was begun.
enum LocalVersions {
    struct Version: Hashable {
        var url: URL
        var date: Date
    }

    static let root = Vault.support.appending(path: "Versions")
    /// Changes that follow each other this soon are one version.
    private static let pause: TimeInterval = 5 * 60
    private static let limit = 30
    private static let days: TimeInterval = 90 * 86_400
    private static let largest = 2 << 20

    private static func folder(of path: String) -> URL { root.appending(path: path) }

    /// Newest first.
    static func all(of path: String) -> [Version] {
        let folder = folder(of: path)
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        return names.compactMap(Int.init).sorted(by: >).compactMap { begun in
            let url = folder.appending(path: String(begun))
            let values = try? url.resourceValues(forKeys: [.contentModificationDateKey, .isRegularFileKey])
            guard values?.isRegularFile == true, let date = values?.contentModificationDate else { return nil }
            return Version(url: url, date: date)
        }
    }

    /// Keeps `data` as the text of the note at `path`. It takes the place of a version that was begun
    /// just before, unless it is to be one of its own. A failure must not get in the way of saving.
    static func add(_ data: Data, of path: String, apart: Bool = false, now: Date = .now) {
        guard !Vault.isLocal(path), data.count <= largest else { return }
        let existing = all(of: path)
        if let newest = existing.first {
            if (try? Data(contentsOf: newest.url)) == data { return }
            if !apart, now.timeIntervalSince(begun(newest)) < pause {
                try? data.write(to: newest.url, options: .atomic)
                return
            }
        }
        let folder = folder(of: path)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let last = existing.first.map { stamp($0) + 1 } ?? 0
        let name = max(last, Int(now.timeIntervalSince1970 * 1000))
        try? data.write(to: folder.appending(path: String(name)), options: .atomic)
        for old in existing.dropFirst(limit - 1) { try? FileManager.default.removeItem(at: old.url) }
    }

    private static func stamp(_ version: Version) -> Int { Int(version.url.lastPathComponent) ?? 0 }
    private static func begun(_ version: Version) -> Date {
        Date(timeIntervalSince1970: TimeInterval(stamp(version)) / 1000)
    }

    /// Follows a note or a folder to a new path.
    static func move(_ path: String, to target: String) {
        let (old, new) = (folder(of: path), folder(of: target))
        guard old != new, FileManager.default.fileExists(atPath: old.path) else { return }
        try? FileManager.default.createDirectory(
            at: new.deletingLastPathComponent(), withIntermediateDirectories: true)
        // Only what a note left behind that is gone can be there.
        if path.lowercased() != target.lowercased() { try? FileManager.default.removeItem(at: new) }
        try? FileManager.default.moveItem(at: old, to: new)
    }

    /// Drops the texts of a note, or of the notes in a folder, from before it was deleted for good.
    static func forget(_ path: String, before date: Date) {
        for (note, versions) in stored() where note == path || Vault.contains(path, note) {
            for version in versions where version.date <= date { try? FileManager.default.removeItem(at: version.url) }
        }
    }

    /// Drops what the server has since a sync that began at `date` is through, what is too old, and
    /// what belongs to notes that are gone for good.
    static func prune(syncedAt date: Date, trashed: [Trash.Item]) {
        for (note, versions) in stored() {
            let current = try? Vault.read(note)
            let isGone = current == nil
                && !trashed.contains { $0.path == note || ($0.isFolder && Vault.contains($0.path, note)) }
            for version in versions {
                let isSynced = version.date < date && current != nil && (try? Data(contentsOf: version.url)) == current
                if isGone || isSynced || date.timeIntervalSince(version.date) > days {
                    try? FileManager.default.removeItem(at: version.url)
                }
            }
        }
    }

    private static func stored() -> [(note: String, versions: [Version])] {
        guard let paths = FileManager.default.enumerator(atPath: root.path)?.compactMap({ $0 as? String }) else { return [] }
        return Set(paths.filter { Int(($0 as NSString).lastPathComponent) != nil }.map(Vault.folder(of:)))
            .map { ($0.precomposedStringWithCanonicalMapping, all(of: $0)) }
            .filter { !$0.1.isEmpty }
    }

    /// Name of a text on the server.
    static func hash(_ data: Data) -> String {
        SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    }
}
