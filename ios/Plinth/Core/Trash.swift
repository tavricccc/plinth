import Foundation

/// Deleted notes and folders, kept outside the vault for 30 days. Each lies in a folder of its own,
/// at the path it had, so that it can go back there.
enum Trash {
    struct Item: Identifiable, Hashable {
        /// Folder below `root`, named after the time of deletion.
        var id: String
        var path: String
        var deleted: Date
        var isFolder = false
        var name: String { isFolder ? (path as NSString).lastPathComponent : Vault.displayName(of: path) }
    }

    private static let root = Vault.support.appending(path: "Trash")
    private static let keep: TimeInterval = 30 * 86_400
    /// Holds the path of a deleted folder, which the files in it do not tell.
    private static let folderMark = ".folder"

    /// Moves a note or a folder here. Caller holds `Vault.lock`.
    static func add(_ path: String, isFolder: Bool = false) throws -> Item {
        let item = Item(
            id: "\(Int(Date.now.timeIntervalSince1970))-\(UUID().uuidString)",
            path: path,
            deleted: .now,
            isFolder: isFolder
        )
        let target = file(of: item)
        try FileManager.default.createDirectory(
            at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
        if isFolder {
            try Data(path.utf8).write(to: root.appending(path: item.id).appending(path: folderMark))
        }
        try FileManager.default.moveItem(at: Vault.url(path), to: target)
        return item
    }

    /// Puts a note or a folder back and returns its path. Caller holds `Vault.lock`.
    static func restore(_ item: Item) throws -> String {
        let path = item.isFolder
            ? Vault.freeFolder(item.name, in: Vault.folder(of: item.path))
            : Vault.freePath(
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
            if let path = try? String(contentsOf: folder.appending(path: folderMark), encoding: .utf8) {
                return Item(id: id, path: path, deleted: deleted, isFolder: true)
            }
            // Pictures that were deleted on another device are kept, but there is nothing to show.
            guard let path = files?.first(where: Vault.isNote) else { return nil }
            return Item(id: id, path: path, deleted: deleted)
        }.sorted { $0.deleted > $1.deleted }
    }

    private static func file(of item: Item) -> URL {
        root.appending(path: item.id).appending(path: item.path)
    }
}
