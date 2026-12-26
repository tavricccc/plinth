import Foundation

/// A Markdown file outside of the vault: edited where it is, never synced.
struct LocalFile: Identifiable, Hashable, Codable {
    /// Absolute path when the file was last opened.
    let id: String
    /// Finds the file again after it was moved, and carries the permission to use it.
    private let bookmark: Data?

    /// `url` must be accessible.
    init(_ url: URL) {
        id = url.path
        bookmark = try? url.bookmarkData()
    }

    var name: String { Vault.stem(of: id) }
    /// Name of the folder the file lies in.
    var place: String { (Vault.folder(of: id) as NSString).lastPathComponent }

    func resolve() throws -> URL {
        guard let bookmark else { throw CocoaError(.fileNoSuchFile) }
        var isStale = false
        return try URL(resolvingBookmarkData: bookmark, bookmarkDataIsStale: &isStale)
    }

    private static let limit = 20

    static var stored: [LocalFile] {
        get {
            UserDefaults.standard.data(forKey: "localFiles")
                .flatMap { try? JSONDecoder().decode([LocalFile].self, from: $0) } ?? []
        }
        set {
            let data = try? JSONEncoder().encode(Array(newValue.prefix(limit)))
            UserDefaults.standard.set(data, forKey: "localFiles")
        }
    }
}
