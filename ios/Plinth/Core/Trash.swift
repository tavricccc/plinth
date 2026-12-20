import Foundation

/// Deleted notes, kept outside the vault for 30 days. Each lies in a folder of its own, at the path
/// it had, so that it can go back there.
enum Trash {
    struct Item: Identifiable, Hashable {
        /// Folder below `root`, named after the time of deletion.
        var id: String
        var path: String
        var deleted: Date
        var name: String { Vault.displayName(of: path) }
    }

    private static let root = Vault.support.appending(path: "Trash")
    private static let keep: TimeInterval = 30 * 86_400

    /// Moves a note here. Caller holds `Vault.lock`.
    static func add(_ path: String) throws -> Item {
        let item = Item(
            id: "\(Int(Date.now.timeIntervalSince1970))-\(UUID().uuidString)",
            path: path,
            deleted: .now
        )
        let target = file(of: item)
        try FileManager.default.createDirectory(
            at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
        try FileManager.default.moveItem(at: Vault.url(path), to: target)
        return item
    }

    /// Puts a note back and returns its path. Caller holds `Vault.lock`.
    static func restore(_ item: Item) throws -> String {
        let path = Vault.freePath(
            Vault.stem(of: item.path),
            extension: (item.path as NSString).pathExtension,
            in: Vault.folder(of: item.path)
        )
        try FileManager.default.createDirectory(
            at: Vault.url(path).deletingLastPathComponent(), withIntermediateDirectories: true)
        try FileManager.default.moveItem(at: file(of: item), to: Vault.url(path))
        try? FileManager.default.removeItem(at: root.appending(path: item.id))
        return path
    }

    static func remove(_ item: Item) throws {
        try FileManager.default.removeItem(at: root.appending(path: item.id))
    }

    /// Newest first; drops what is older than 30 days.
    static func items() -> [Item] {
        let ids = (try? FileManager.default.contentsOfDirectory(atPath: root.path)) ?? []
        return ids.compactMap { id -> Item? in
            guard let seconds = id.split(separator: "-").first.flatMap({ TimeInterval($0) }) else {
                return nil
            }
            let deleted = Date(timeIntervalSince1970: seconds)
            let folder = root.appending(path: id)
            let files = FileManager.default.enumerator(atPath: folder.path)?.compactMap { $0 as? String }
            guard deleted.timeIntervalSinceNow > -keep else {
                try? FileManager.default.removeItem(at: folder)
                return nil
            }
            // Pictures that were deleted on another device are kept, but there is nothing to show.
            guard let path = files?.first(where: Vault.isNote) else { return nil }
            return Item(id: id, path: path, deleted: deleted)
        }.sorted { $0.deleted > $1.deleted }
    }

    static func preview(of item: Item) -> String {
        (try? String(contentsOf: file(of: item), encoding: .utf8)) ?? ""
    }

    private static func file(of item: Item) -> URL {
        root.appending(path: item.id).appending(path: item.path)
    }
}
