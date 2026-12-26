import CoreGraphics
import Foundation

/// The source of Typst documents.
extension DayleafCore {
    static func spans(typst text: String) -> SpanList {
        SpanList(withBytes(text) { dayleaf_typst_spans($0).take() } ?? Data())
    }

    /// The outline and the number of words, and the first `lines` paragraphs as blocks of a note.
    static func parse(typst text: String, lines: Int = .max) -> ParsedNote {
        withBytes(text) { dayleaf_typst_parse($0, lines).decoded() } ?? ParsedNote()
    }

    static func edit(typst text: String, selection: NSRange, command: Command) -> TextEdit? {
        withBytes(text) { text in
            withBytes(command.rawValue) { dayleaf_typst_edit(text, selection.location, NSMaxRange(selection), $0).decoded() }
        }
    }

    /// The outline of the note or document at `path`.
    static func outline(of text: String, at path: String) -> ParsedNote {
        Vault.isTypst(path) ? parse(typst: text) : parse(text)
    }
}

/// The result of typesetting a text.
struct TypstResult: Decodable, Sendable {
    /// The pages are those of the text; after an error they are the last good ones.
    var typeset: Bool
    /// The document uses other files.
    var files: Bool
    var pages: [TypstPage]
    /// Errors first.
    var messages: [TypstMessage]
}

/// A page in points.
struct TypstPage: Decodable, Equatable, Sendable {
    var width: Double
    var height: Double
    /// Changes whenever the page looks different.
    var print: String
}

struct TypstMessage: Decodable, Equatable, Sendable {
    var error: Bool
    var start: Int?
    var end: Int?
    /// The other file that this is about, and the line.
    var file: String?
    var text: String
    var hints: [String]
    var reason: String?

    var range: NSRange? {
        guard let start, let end else { return nil }
        return NSRange(location: start, length: end - start)
    }

    /// What Typst says, or our own words where those would not help.
    var words: String {
        switch reason {
        case "package": "不支援線上套件（@preview/…），可以改成引用筆記庫裡的檔案"
        case "crash": "Typst 處理這段內容時出錯，復原剛才的修改就能恢復畫面"
        default: text
        }
    }

    var advice: [String] { reason == nil ? hints : [] }

    /// Whether `other` says the same, wherever that is now.
    func isSame(as other: TypstMessage) -> Bool {
        error == other.error && text == other.text && file == other.file && reason == other.reason
    }
}

/// Where a tap on a page leads.
enum TypstTarget: Decodable, Equatable, Sendable {
    case text(Int)
    case file(path: String, at: Int)
    case page(TypstSpot)
    case url(String)

    private enum Key: String, CodingKey { case kind, at, path, url }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "text": self = .text(try c.decode(Int.self, forKey: .at))
        case "file": self = .file(path: try c.decode(String.self, forKey: .path), at: try c.decode(Int.self, forKey: .at))
        case "url": self = .url(try c.decode(String.self, forKey: .url))
        default: self = .page(try TypstSpot(from: decoder))
        }
    }
}

/// A place on a page in points. Pages count from 0.
struct TypstSpot: Decodable, Equatable, Sendable {
    var page: Int
    var x: Double
    var y: Double
}

/// One document in the core. Every call takes its time, and only one may be made at once: use it from a
/// single queue that is not the main one.
final class TypstEngine: @unchecked Sendable {
    private let document: OpaquePointer

    /// `path` is that of the document in the vault. One outside of the vault may use no other files.
    init(path: String) {
        let isLocal = Vault.isLocal(path)
        let fonts = Bundle.main.resourceURL ?? Bundle.main.bundleURL
        document = withBytes(isLocal ? "" : Vault.root.path) { root in
            withBytes(isLocal ? (path as NSString).lastPathComponent : Vault.url(path).path) { file in
                withBytes(fonts.path) { dayleaf_typst_open(root, file, $0) }
            }
        }
    }

    deinit { dayleaf_typst_close(document) }

    func typeset(_ text: String) -> TypstResult {
        let offset = Int32(TimeZone.current.secondsFromGMT() / 60)
        return withBytes(text) { dayleaf_typst_typeset(document, $0, offset).decoded() }
            ?? TypstResult(typeset: false, files: false, pages: [], messages: [])
    }

    /// A part of a page, from `origin` in points, with `scale` pixels for each.
    func picture(of page: Int, from origin: CGPoint, scale: Double, width: Int, height: Int) -> CGImage? {
        let pixels = dayleaf_typst_picture(document, page, origin.x, origin.y, scale, UInt32(width), UInt32(height))
        guard let data = pixels.take(), data.count == width * height * 4, let provider = CGDataProvider(data: data as CFData)
        else { return nil }
        return CGImage(
            width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue), provider: provider, decode: nil,
            shouldInterpolate: true, intent: .defaultIntent)
    }

    func click(_ spot: TypstSpot) -> TypstTarget? { dayleaf_typst_click(document, spot.page, spot.x, spot.y).decoded() }
    func find(_ location: Int) -> TypstSpot? { dayleaf_typst_find(document, location).decoded() }
    func pdf() -> Data? { dayleaf_typst_pdf(document).take() }
    func png(of page: Int, scale: Double) -> Data? { dayleaf_typst_png(document, page, scale).take() }
}
