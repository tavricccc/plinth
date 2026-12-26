import UIKit
import WebKit

enum ExportFormat: CaseIterable {
    case pdf, image, html, markdown

    /// What the note at `path` can become.
    static func all(for path: String) -> [ExportFormat] { Vault.isTypst(path) ? [.pdf, .image] : allCases }

    var title: String {
        switch self {
        case .pdf: "PDF"
        case .image: "圖片"
        case .html: "HTML"
        case .markdown: "Markdown"
        }
    }

    var symbol: String {
        switch self {
        case .pdf: "doc.richtext"
        case .image: "photo"
        case .html: "globe"
        case .markdown: "doc.text"
        }
    }
}

/// Writes a note as a file for other apps.
@MainActor
enum NoteExport {
    enum Failure: Error {
        case notWritten, tooLong
        /// There is an error in a Typst document.
        case notTypeset(TypstMessage?)
    }

    /// A4 in points, with margins of 18 mm.
    private static let paper = CGRect(x: 0, y: 0, width: 595.2, height: 841.8)
    private static let margin: CGFloat = 51
    /// Pictures are as wide as this in points, and take no more pixels than the memory allows.
    private static let imageWidth: CGFloat = 600
    private nonisolated static let mostPixels: CGFloat = 40_000_000

    /// The files are in a temporary folder, which the next export empties. Only the pages of a Typst
    /// document become more than one.
    static func files(of text: String, path: String, as format: ExportFormat) async throws -> [URL] {
        guard Vault.isTypst(path) else { return [try await file(of: text, path: path, as: format)] }
        let (folder, name) = place(for: path)
        return try await Task.detached {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            return try typeset(text, path: path, as: format, in: folder, name)
        }.value
    }

    private nonisolated static func typeset(
        _ text: String, path: String, as format: ExportFormat, in folder: URL, _ name: String
    ) throws -> [URL] {
        let engine = TypstEngine(path: path)
        let result = engine.typeset(text)
        guard result.typeset else { throw Failure.notTypeset(result.messages.first { $0.error }) }
        func write(_ data: Data?, _ name: String) throws -> URL {
            guard let data else { throw Failure.notWritten }
            let url = folder.appending(path: name)
            try data.write(to: url)
            return url
        }
        guard format == .image else { return [try write(engine.pdf(), name + ".pdf")] }
        let digits = String(result.pages.count).count
        return try result.pages.enumerated().map { index, page in
            let number = String(index + 1)
            let end = result.pages.count == 1 ? "" : "-" + String(repeating: "0", count: digits - number.count) + number
            let scale = min(3, (Double(mostPixels) / (page.width * page.height)).squareRoot())
            return try write(engine.png(of: index, scale: scale), name + end + ".png")
        }
    }

    private static func place(for path: String) -> (folder: URL, name: String) {
        let all = FileManager.default.temporaryDirectory.appending(path: "Export")
        try? FileManager.default.removeItem(at: all)
        let name = Vault.displayName(of: path).replacingOccurrences(of: "/", with: "-")
        return (all.appending(path: UUID().uuidString).appending(path: name), name)
    }

    static func file(of text: String, path: String, as format: ExportFormat) async throws -> URL {
        let (folder, name) = place(for: path)
        let source = Vault.url(path).deletingLastPathComponent()
        let target = folder.appending(path: name).appendingPathExtension(format == .markdown ? "md" : "html")
        let title = name
        guard await Task.detached(operation: {
            DayleafCore.export(text, title: title, from: source, to: target)
        }).value else { throw Failure.notWritten }
        switch format {
        case .html: return target
        case .markdown:
            // Pictures are in a folder beside the note; one file is easier to pass on.
            let files = try FileManager.default.contentsOfDirectory(atPath: folder.path)
            return files.count == 1 ? target : try zipped(folder)
        case .pdf:
            let page = await WebPage.load(target, width: paper.width - 2 * margin)
            return try write(pdf(of: page), beside: target, "pdf")
        case .image:
            let page = await WebPage.load(target, width: imageWidth)
            return try write(try await image(of: page), beside: target, "png")
        }
    }

    private static func write(_ data: Data, beside page: URL, _ type: String) throws -> URL {
        let url = page.deletingPathExtension().appendingPathExtension(type)
        try data.write(to: url)
        return url
    }

    private static func zipped(_ folder: URL) throws -> URL {
        let zip = folder.appendingPathExtension("zip")
        var problem: NSError?
        var result: Result<Void, Error> = .failure(Failure.notWritten)
        NSFileCoordinator().coordinate(readingItemAt: folder, options: .forUploading, error: &problem) { made in
            result = Result { try FileManager.default.copyItem(at: made, to: zip) }
        }
        if let problem { throw problem }
        try result.get()
        return zip
    }

    private static func pdf(of page: WKWebView) -> Data {
        let renderer = UIPrintPageRenderer()
        renderer.addPrintFormatter(page.viewPrintFormatter(), startingAtPageAt: 0)
        // The only way to choose the paper without a printer.
        renderer.setValue(paper, forKey: "paperRect")
        renderer.setValue(paper.insetBy(dx: margin, dy: margin), forKey: "printableRect")
        return UIGraphicsPDFRenderer(bounds: paper).pdfData { context in
            for index in 0..<max(renderer.numberOfPages, 1) {
                context.beginPage()
                renderer.drawPage(at: index, in: paper)
            }
        }
    }

    private static func image(of page: WKWebView) async throws -> Data {
        // Goes through a PDF, because a snapshot ends at the size of a texture.
        let data = try await page.pdf()
        guard let provider = CGDataProvider(data: data as CFData), let document = CGPDFDocument(provider) else {
            throw Failure.notWritten
        }
        let pages = (1...max(document.numberOfPages, 1)).compactMap { document.page(at: $0) }
        let boxes = pages.map { $0.getBoxRect(.mediaBox) }
        let size = CGSize(width: boxes.map(\.width).max() ?? 0, height: boxes.map(\.height).reduce(0, +))
        guard size.width > 0, size.height > 0 else { throw Failure.notWritten }
        let format = UIGraphicsImageRendererFormat()
        format.scale = min(2, (mostPixels / (size.width * size.height)).squareRoot())
        format.opaque = true
        // Letters would not be readable.
        guard format.scale >= 1 else { throw Failure.tooLong }
        return UIGraphicsImageRenderer(size: size, format: format).pngData { context in
            UIColor.white.setFill()
            context.fill(CGRect(origin: .zero, size: size))
            var top: CGFloat = 0
            for (page, box) in zip(pages, boxes) {
                context.cgContext.saveGState()
                context.cgContext.translateBy(x: -box.minX, y: top + box.maxY)
                context.cgContext.scaleBy(x: 1, y: -1)
                context.cgContext.drawPDFPage(page)
                context.cgContext.restoreGState()
                top += box.height
            }
        }
    }
}

/// Loads a page without showing it. It is as tall as what is in it.
@MainActor
private final class WebPage: NSObject, WKNavigationDelegate {
    /// Pictures from the web may never come.
    private static let patience = Duration.seconds(12)
    private var isLoaded: CheckedContinuation<Void, Never>?

    static func load(_ url: URL, width: CGFloat) async -> WKWebView {
        let configuration = WKWebViewConfiguration()
        configuration.defaultWebpagePreferences.allowsContentJavaScript = false
        configuration.websiteDataStore = .nonPersistent()
        let view = WKWebView(frame: CGRect(x: 0, y: 0, width: width, height: 1), configuration: configuration)
        view.overrideUserInterfaceStyle = .light
        let page = WebPage()
        view.navigationDelegate = page
        let limit = Task {
            try await Task.sleep(for: patience)
            page.finish()
        }
        await withCheckedContinuation { continuation in
            page.isLoaded = continuation
            view.loadFileURL(url, allowingReadAccessTo: url)
        }
        limit.cancel()
        return view
    }

    private func finish() {
        isLoaded?.resume()
        isLoaded = nil
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) { finish() }
    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { finish() }
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        finish()
    }
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { finish() }
}
