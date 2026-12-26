import CryptoKit
import ImageIO
import UniformTypeIdentifiers

/// Pictures on the web that notes show. They are downloaded once, to a cache that iOS may empty.
@MainActor
enum RemotePicture {
    private static let limit = 20_000_000
    nonisolated private static let folder = URL.cachesDirectory.appending(path: "RemotePictures")
    private static var running: [URL: Task<URL?, Never>] = [:]

    /// Gets what is at an address.
    static var fetch: (URL) async -> Data? = { url in
        guard let (data, response) = try? await URLSession.shared.data(from: url),
            (response as? HTTPURLResponse)?.statusCode == 200
        else { return nil }
        return data
    }

    /// Address of a picture that is not a file of the vault.
    nonisolated static func address(_ link: String) -> URL? {
        guard link.lowercased().hasPrefix("https://"), let url = URL(string: link), url.host() != nil
        else { return nil }
        return url
    }

    /// The downloaded picture, if there is one.
    nonisolated static func file(_ link: String) -> URL? {
        guard let url = address(link) else { return nil }
        let place = place(of: url)
        return (try? FileManager.default.contentsOfDirectory(atPath: place.path))?.first
            .map { place.appending(path: $0) }
    }

    /// Downloads the picture unless that was done before.
    static func load(_ link: String) async -> URL? {
        if let file = file(link) { return file }
        guard let url = address(link) else { return nil }
        if let task = running[url] { return await task.value }
        let task = Task { await fetch(url).flatMap { keep($0, of: url) } }
        running[url] = task
        defer { running[url] = nil }
        return await task.value
    }

    private static func keep(_ data: Data, of url: URL) -> URL? {
        guard data.count <= limit, let source = CGImageSourceCreateWithData(data as CFData, nil),
            CGImageSourceGetCount(source) > 0,
            let type = CGImageSourceGetType(source).flatMap({ UTType($0 as String) }),
            let ending = type.preferredFilenameExtension
        else { return nil }
        let name = url.deletingPathExtension().lastPathComponent
            .map { $0.isLetter || $0.isNumber || $0 == "-" || $0 == "_" ? $0 : "-" }
        let stem = String(String(name).prefix(60)).trimmingCharacters(in: CharacterSet(charactersIn: "-"))
        let file = place(of: url).appending(path: "\(stem.isEmpty ? "image" : stem).\(ending == "jpeg" ? "jpg" : ending)")
        do {
            try FileManager.default.createDirectory(at: place(of: url), withIntermediateDirectories: true)
            try data.write(to: file, options: .atomic)
            return file
        } catch {
            return nil
        }
    }

    nonisolated private static func place(of url: URL) -> URL {
        let hash = SHA256.hash(data: Data(url.absoluteString.utf8)).prefix(16)
        return folder.appending(path: hash.map { String(format: "%02x", $0) }.joined())
    }
}
