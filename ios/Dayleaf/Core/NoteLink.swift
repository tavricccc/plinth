import Foundation

/// Links to other notes, carried through `URL`, which does not accept every file name.
enum NoteLink {
    static let scheme = "dayleaf-note"

    static func url(for link: String) -> URL? {
        if let url = URL(string: link), url.scheme != nil { return url }
        return url("note", link)
    }

    /// Address of the note in `![[target]]`.
    static func url(forEmbed target: String) -> URL? { url("embed", target) }

    private static func url(_ kind: String, _ target: String) -> URL? {
        var parts = URLComponents()
        parts.scheme = scheme
        parts.host = "open"
        parts.queryItems = [URLQueryItem(name: kind, value: target)]
        return parts.url
    }

    /// Target of `![[target]]`; `nil` for other links.
    static func embed(of link: String) -> String? {
        guard link.hasPrefix(scheme + ":") else { return nil }
        return URLComponents(string: link)?.queryItems?.first { $0.name == "embed" }?.value
    }

    static func target(of link: String) -> String {
        guard link.hasPrefix(scheme + ":") else { return link }
        return URLComponents(string: link)?.queryItems?.first?.value ?? link
    }
}
