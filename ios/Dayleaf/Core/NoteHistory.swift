import Foundation

/// An earlier text of a note.
struct NoteVersion: Identifiable, Hashable {
    enum Source: Hashable {
        case server(Int)
        /// Not on the server.
        case phone(URL)
    }

    var id: Source { source }
    var source: Source
    var date: Date
    var hash: String
}

/// Reads the history of notes that the sync server keeps for 90 days.
struct HistoryClient {
    enum Failure: Error {
        case offline, unauthorized
        /// The server is older than this feature, or is not a Dayleaf server.
        case unsupported
    }

    let vault: URL
    let token: String
    var session = URLSession.shared

    private struct Listing: Decodable {
        struct Entry: Decodable {
            var version: Int
            var sha256: String?
            var at: TimeInterval
        }
        var versions: [Entry]
    }

    /// Newest first, without the times the note was deleted.
    func versions(of path: String) async throws -> [NoteVersion] {
        let data = try await get(["path": path])
        guard let listing = try? JSONDecoder().decode(Listing.self, from: data) else { throw Failure.unsupported }
        return Self.versions(from: listing.versions.map { ($0.version, $0.sha256, $0.at) })
    }

    static func versions(from entries: [(version: Int, hash: String?, at: TimeInterval)]) -> [NoteVersion] {
        var found: [NoteVersion] = []
        // Of the same text in a row, the first one tells when it was written.
        for entry in entries.reversed() {
            guard let hash = entry.hash, hash != found.last?.hash else { continue }
            found.append(NoteVersion(source: .server(entry.version), date: Date(timeIntervalSince1970: entry.at), hash: hash))
        }
        return found.reversed()
    }

    func text(of path: String, version: Int) async throws -> Data {
        try await get(["path": path, "version": String(version)])
    }

    static func address(_ vault: URL, _ query: [String: String]) -> URL {
        var parts = URLComponents(url: vault.appending(path: "history"), resolvingAgainstBaseURL: false)!
        parts.queryItems = query.sorted { $0.key < $1.key }.map { URLQueryItem(name: $0.key, value: $0.value) }
        // A plus sign means a space to the server.
        parts.percentEncodedQuery = parts.percentEncodedQuery?.replacingOccurrences(of: "+", with: "%2B")
        return parts.url!
    }

    private func get(_ query: [String: String]) async throws -> Data {
        var request = URLRequest(url: Self.address(vault, query), cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 20)
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        guard let (data, response) = try? await session.data(for: request), let http = response as? HTTPURLResponse
        else { throw Failure.offline }
        switch http.statusCode {
        case 200: return data
        case 401, 403: throw Failure.unauthorized
        case 404, 405, 501: throw Failure.unsupported
        default: throw Failure.offline
        }
    }
}

extension Library {
    /// Texts of a note that only this phone has.
    func versionsOnPhone(of path: String) -> [NoteVersion] {
        Vault.locked {
            LocalVersions.all(of: path).compactMap { version in
                (try? Data(contentsOf: version.url)).map {
                    NoteVersion(source: .phone(version.url), date: version.date, hash: LocalVersions.hash($0))
                }
            }
        }
    }

    /// Drops what turned out to be on the server after all, such as the text from before a restore.
    func forgetOnPhone(_ versions: [NoteVersion], knownTo server: [NoteVersion]) {
        let known = Set(server.map(\.hash))
        Vault.locked {
            for case .phone(let url) in versions.filter({ known.contains($0.hash) }).map(\.source) {
                try? FileManager.default.removeItem(at: url)
            }
        }
    }

    /// Everything there is, newest first. What the server has is not listed twice.
    static func merged(phone: [NoteVersion], server: [NoteVersion]) -> [NoteVersion] {
        let known = Set(server.map(\.hash))
        return (phone.filter { !known.contains($0.hash) } + server).sorted { $0.date > $1.date }
    }
}
