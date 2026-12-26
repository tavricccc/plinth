import LinkPresentation
import UIKit
import UniformTypeIdentifiers

/// A line that is a link to a page and nothing else: `[Title](https://…)` or just the address.
struct WebLink: Equatable {
    var url: URL
    /// What to call it, in the line; for an address alone this is its host.
    var title: NSRange
    var isTitled: Bool

    var host: String { Self.name(of: url.host() ?? "") }

    init?(_ line: String) {
        if line.hasPrefix("http"), let url = Self.address(line), let host = url.host(),
            let range = line.range(of: Self.name(of: host))
        {
            (self.url, title, isTitled) = (url, NSRange(range, in: line), false)
        } else if line.hasPrefix("["), line.hasSuffix(")"),
            let match = line.wholeMatch(of: /\[([^\[\]]+)\]\((\S+)\)/), let url = Self.address(String(match.2))
        {
            (self.url, title, isTitled) = (url, NSRange(match.1.startIndex..<match.1.endIndex, in: line), true)
        } else {
            return nil
        }
    }

    private static func address(_ text: String) -> URL? {
        guard text.hasPrefix("https://") || text.hasPrefix("http://"), !text.contains(where: \.isWhitespace),
            let url = URL(string: text), url.host()?.contains(".") == true
        else { return nil }
        return url
    }

    private static func name(of host: String) -> String { host.hasPrefix("www.") ? String(host.dropFirst(4)) : host }

    /// The line for a page with this title.
    static func markdown(_ title: String, _ address: String) -> String {
        let label = title.replacing(/\s+/, with: " ").replacing("[", with: "(").replacing("]", with: ")")
            .trimmingCharacters(in: .whitespaces)
        return "[\(label.prefix(120))](\(address))"
    }
}

extension String {
    /// Addresses of pages that have a line for themselves.
    var loneAddresses: [String] {
        split(whereSeparator: \.isNewline).map(String.init).filter { WebLink($0).map { !$0.isTitled } ?? false }
    }

    /// The same text with every such line as a paragraph of its own.
    var withLinksApart: String {
        split(separator: "\n", omittingEmptySubsequences: false).map { line in
            WebLink(String(line)) == nil ? String(line) : "\n\(line)\n"
        }.joined(separator: "\n").replacing(/\n{3,}/, with: "\n\n").trimmingCharacters(in: .newlines)
    }
}

/// Titles and icons of pages. Icons are kept, one for each site.
@MainActor
final class LinkPreviews {
    static let shared = LinkPreviews()

    /// Asks the page about itself.
    var fetch: (URL) async -> LPLinkMetadata? = { url in
        let provider = LPMetadataProvider()
        provider.timeout = 12
        return try? await provider.startFetchingMetadata(for: url)
    }

    private let folder = URL.cachesDirectory.appending(path: "LinkIcons")
    private var icons: [String: UIImage] = [:]
    /// Sites that were asked for since the app was started, with or without success.
    private var asked: Set<String> = []

    /// The icon of the site, or `nil` as long as there is none; `LinkPreviews.changed` tells when one
    /// has come.
    static let changed = Notification.Name("LinkPreviewsChanged")

    func icon(for link: WebLink) -> UIImage? {
        if let icon = icons[link.host] { return icon }
        guard asked.insert(link.host).inserted else { return nil }
        if let icon = UIImage(contentsOfFile: file(link.host).path) {
            icons[link.host] = icon
            return icon
        }
        Task { _ = await load(link.url) }
        return nil
    }

    /// Asks the page for its title, and keeps its icon.
    func title(of url: URL) async -> String? {
        if let host = WebLink(url.absoluteString)?.host { asked.insert(host) }
        return await load(url)
    }

    private func load(_ url: URL) async -> String? {
        guard let data = await fetch(url) else { return nil }
        if let host = WebLink(url.absoluteString)?.host, icons[host] == nil, let source = data.iconProvider,
            let image = await Self.image(from: source)
        {
            let icon = image.preparingThumbnail(of: CGSize(width: 96, height: 96)) ?? image
            icons[host] = icon
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try? icon.pngData()?.write(to: file(host))
            NotificationCenter.default.post(name: Self.changed, object: nil)
        }
        return data.title.flatMap { $0.allSatisfy(\.isWhitespace) ? nil : $0 }
    }

    private static func image(from provider: NSItemProvider) async -> UIImage? {
        await withCheckedContinuation { done in
            _ = provider.loadDataRepresentation(for: .image) { data, _ in
                done.resume(returning: data.flatMap(UIImage.init))
            }
        }
    }

    private func file(_ host: String) -> URL { folder.appending(path: host + ".png") }
}
