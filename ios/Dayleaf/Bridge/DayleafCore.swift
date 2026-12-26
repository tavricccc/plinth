import Foundation

/// Dayleaf's Rust core: the same parser, formatting commands, themes and sync engine as on the
/// desktop. All offsets are UTF-16, like `NSRange`.
enum DayleafCore {
    static func installStarter() {
        let result = withBytes(Vault.root.path) { root in
            withBytes(Vault.support.path) { support in
                withBytes(Day.stamp(of: .now)) { dayleaf_install_starter(root, support, $0).string() }
            }
        }
        guard let result else { return }
        if result.hasPrefix("!") {
            NSLog("Dayleaf starter notes: %@", String(result.dropFirst()))
            return
        }
        UserDefaults.standard.set([result], forKey: "pinned")
    }

    static func spans(_ text: String) -> SpanList {
        SpanList(withBytes(text) { dayleaf_spans($0).take() } ?? Data())
    }

    static func blocks(_ text: String) -> [DocumentBlock] {
        withBytes(text) { dayleaf_blocks($0).decoded() } ?? []
    }

    /// Moves the blocks that start at `from` before or after the one that starts at `to`.
    static func move(_ text: String, from: [Int], to: Int, after: Bool) -> TextEdit? {
        withBytes(text) { dayleaf_move_blocks($0, from, from.count, to, after).decoded() }
    }

    static func deleteBlocks(_ text: String, at starts: [Int]) -> TextEdit? {
        withBytes(text) { dayleaf_delete_blocks($0, starts, starts.count).decoded() }
    }

    static func duplicateBlocks(_ text: String, at starts: [Int]) -> TextEdit? {
        withBytes(text) { dayleaf_duplicate_blocks($0, starts, starts.count).decoded() }
    }

    /// Puts `new` in the place of some blocks.
    static func replaceBlocks(_ text: String, at starts: [Int], with new: String) -> TextEdit? {
        withBytes(text) { text in
            withBytes(new) { dayleaf_replace_blocks(text, starts, starts.count, $0).decoded() }
        }
    }

    /// What the end of `before`, a line up to the caret, asks to complete.
    static func trigger(_ before: String) -> Trigger? {
        withBytes(before) { dayleaf_trigger($0).decoded() }
    }

    /// Markdown of some blocks.
    static func blocks(_ text: String, at starts: [Int]) -> String? {
        withBytes(text) { dayleaf_extract_blocks($0, starts, starts.count).string() }
    }

    static func parse(_ text: String, images: [Span] = []) -> ParsedNote {
        let decoder = JSONDecoder()
        if !images.isEmpty { decoder.userInfo[ImagePositions.key] = ImagePositions(text, images) }
        return withBytes(text) { dayleaf_parse($0).decoded(using: decoder) } ?? ParsedNote()
    }

    /// The HTML file `html` as a static page: nothing in it runs or loads from the web.
    static func parse(page html: String) -> ParsedNote {
        withBytes(html) { dayleaf_parse_page($0).decoded() } ?? ParsedNote()
    }

    /// Plans `command`, or returns `nil` when the text view should do what it does by default.
    static func edit(_ text: String, selection: NSRange, command: Command) -> TextEdit? {
        withBytes(text) { text in
            withBytes(command.rawValue) { command in
                dayleaf_edit(text, selection.location, NSMaxRange(selection), command).decoded()
            }
        }
    }

    static func properties(_ text: String) -> NoteProperties {
        withBytes(text) { dayleaf_properties($0).decoded() } ?? NoteProperties()
    }

    /// Plans `change`, or returns `nil` when it is not possible without touching anything else.
    static func edit(_ text: String, properties change: PropertyChange) -> TextEdit? {
        guard let change = try? JSONEncoder().encode(change) else { return nil }
        return withBytes(text) { text in withBytes(change) { dayleaf_change_properties(text, $0).decoded() } }
    }

    /// Writes a page or, for a target that is not HTML, Markdown with its pictures beside it.
    nonisolated static func export(_ text: String, title: String, from folder: URL, to target: URL) -> Bool {
        withBytes(text) { text in
            withBytes(title) { title in
                withBytes(folder.path) { folder in
                    withBytes(target.path) { dayleaf_export(text, title, folder, $0) }
                }
            }
        }
    }

    static func link(in text: String, at location: Int) -> String? {
        withBytes(text) { dayleaf_link_at($0, location).string() }
    }

    static func themes() -> [Theme] {
        dayleaf_themes().decoded() ?? []
    }

    /// Every template for new notes, those in `used` first.
    static func templates(used: [String]) -> [NoteTemplate] {
        withBytes(Vault.root.path) { root in
            withBytes(used.joined(separator: "\n")) { used in
                withBytes(Day.stamp(of: .now)) { dayleaf_templates(root, used, $0).decoded() }
            }
        } ?? []
    }

    /// Three-way merge, or `nil` when both sides changed the same lines.
    static func merge(base: String, ours: String, theirs: String) -> String? {
        withBytes(base) { base in
            withBytes(ours) { ours in
                withBytes(theirs) { dayleaf_merge(base, ours, $0).string() }
            }
        }
    }

    /// A `width` x `height` picture as WebP. `draw` puts its pixels in the size it gets where it is told,
    /// red, green, blue and alpha of each, and returns whether it could.
    static func webP(
        width: Int, height: Int, quality: UInt8,
        draw: @escaping (Int, Int, UnsafeMutableRawPointer) -> Bool
    ) -> Data? {
        let painter = Unmanaged.passRetained(Painter(draw))
        defer { painter.release() }
        return dayleaf_webp(UInt32(width), UInt32(height), quality, { context, width, height, pixels in
            Unmanaged<Painter>.fromOpaque(context!).takeUnretainedValue()
                .draw(Int(width), Int(height), pixels)
        }, painter.toOpaque()).take()
    }

    private final class Painter {
        let draw: (Int, Int, UnsafeMutableRawPointer) -> Bool
        init(_ draw: @escaping (Int, Int, UnsafeMutableRawPointer) -> Bool) { self.draw = draw }
    }

    /// Syncs `root` once. Blocks, and calls `send` on the calling thread.
    static func sync(
        root: URL,
        support: URL,
        vault: URL,
        send: @escaping (SyncRequest) -> SyncReply
    ) -> SyncOutcome {
        let sender = Unmanaged.passRetained(Sender(send))
        defer { sender.release() }
        let outcome: SyncOutcome? = withBytes(root.path) { root in
            withBytes(support.path) { support in
                withBytes(vault.absoluteString) { identity in
                    dayleaf_sync(root, support, identity, { context, method, key, ifMatch, body, reply in
                        let sender = Unmanaged<Sender>.fromOpaque(context!).takeUnretainedValue()
                        let answer = sender.send(
                            SyncRequest(
                                method: method.string ?? "",
                                key: key.string ?? "",
                                ifMatch: ifMatch.string,
                                body: body.data ?? Data()
                            )
                        )
                        withBytes(answer.etag) { etag in
                            withBytes(answer.body) { body in
                                dayleaf_http_respond(reply, answer.status, etag, body)
                            }
                        }
                    }, sender.toOpaque()).decoded()
                }
            }
        }
        return outcome ?? SyncOutcome(localChanged: true, conflicts: 0, error: .local, message: nil)
    }

    private final class Sender {
        let send: (SyncRequest) -> SyncReply
        init(_ send: @escaping (SyncRequest) -> SyncReply) { self.send = send }
    }
}

// MARK: - Values

/// A styled range of the live editor; see `crates/dayleaf-mobile-ffi/src/spans.rs`.
struct Span: Equatable {
    enum Kind: UInt32 {
        case unknown = 0, heading, strong, emphasis, strike, highlight, code, link, math, image
        case codeBlock, quote, frontMatter, rule, table, taskDone, separator, alert
        case marker = 20, hidden, bullet, ordered, task, embed
        /// A word of source text, `a` is its place in `Theme.syntax`.
        case token
    }

    var kind: Kind
    var start: Int
    var end: Int
    var a: Int
    var b: Int

    var range: NSRange { NSRange(location: start, length: end - start) }

    /// `a` and `b` as a range; only meaningful for `marker`, `image` and `embed`.
    var extra: NSRange { NSRange(location: a, length: b - a) }

}

enum Command: String {
    case bold, italic, underline, strike, highlight, code, link
    case heading1, heading2, heading3, body
    case bullet, ordered, task, quote, callout, codeBlock, math, mathBlock, indent, outdent
    case toggleTask, lineBreak = "return", delete
}

struct DocumentBlock: Decodable, Equatable {
    let start, end, depth: Int
    let list: Bool

    var range: NSRange { NSRange(location: start, length: end - start) }

    /// Whether `other` is an item nested in this one.
    func contains(_ other: DocumentBlock) -> Bool { start < other.start && other.end <= end }
}

struct TextEdit: Decodable {
    var start: Int
    var end: Int
    var text: String
    var selectStart: Int
    var selectEnd: Int

    func applied(to old: String) -> String {
        (old as NSString).replacingCharacters(in: NSRange(location: start, length: end - start), with: text)
    }
}

/// The start of a new note, filled in for today.
struct NoteTemplate: Decodable, Identifiable {
    let id, name, text: String
}

/// Something that is being typed and can be completed from a list.
struct Trigger: Decodable, Equatable {
    /// `[[`, a link to a note; otherwise `/`, a command.
    var link: Bool
    /// Where it starts in the line.
    var start: Int
    var query: String
}

struct ParsedNote: Decodable {
    struct Heading: Decodable, Hashable {
        var level: Int
        var text: String
        var utf16Start: Int
    }

    var title = ""
    var wordCount = 0
    var headings: [Heading] = []
    var blocks: [Block] = []
}

indirect enum Block: Decodable {
    case heading(level: Int, runs: [Run])
    case paragraph([Run])
    case code(lang: String, text: String)
    case quote(alert: String?, blocks: [Block])
    case list(start: Int?, items: [ListItem])
    case table(Table)
    case math(String)
    case rule

    struct ListItem: Decodable {
        var checked: Bool?
        var taskUtf16: Int?
        var blocks: [Block]
    }

    struct Table: Decodable {
        var alignments: [String]
        var rows: [[[Run]]]
        var hasHeader: Bool
    }

    private enum Key: String, CodingKey {
        case type, level, runs, lang, text, alert, blocks, start, items, latex
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        switch try c.decode(String.self, forKey: .type) {
        case "heading":
            self = .heading(
                level: try c.decode(Int.self, forKey: .level),
                runs: try c.decode([Run].self, forKey: .runs)
            )
        case "paragraph":
            self = .paragraph(try c.decode([Run].self, forKey: .runs))
        case "code":
            self = .code(
                lang: try c.decode(String.self, forKey: .lang),
                text: try c.decode(String.self, forKey: .text)
            )
        case "quote":
            self = .quote(
                alert: try c.decodeIfPresent(String.self, forKey: .alert),
                blocks: try c.decode([Block].self, forKey: .blocks)
            )
        case "list":
            self = .list(
                start: try c.decodeIfPresent(Int.self, forKey: .start),
                items: try c.decode([ListItem].self, forKey: .items)
            )
        case "table":
            self = .table(try Table(from: decoder))
        case "math":
            self = .math(try c.decode(String.self, forKey: .latex))
        default:
            self = .rule
        }
    }
}

struct Run: Decodable {
    var text: String
    var strong: Bool
    var emphasis: Bool
    var strike: Bool
    var code: Bool
    var mark: Bool
    var sup: Bool
    var sub: Bool
    var math: Bool
    var link: String?
    var image: ImageReference?
    /// Target of `![[note]]`, which stands as a card.
    var embed: String?
}

/// Associate repeated image URLs with their individual positions in document order.
private final class ImagePositions {
    static let key = CodingUserInfoKey(rawValue: "imagePositions")!
    var positions: [String: [Span]]

    init(_ text: String, _ images: [Span]) {
        positions = Dictionary(grouping: images.reversed()) { (text as NSString).substring(with: $0.extra) }
    }
}

struct ImageReference: Decodable {
    let url: String
    let span: Span?

    init(from decoder: Decoder) throws {
        url = try decoder.singleValueContainer().decode(String.self)
        let positions = decoder.userInfo[ImagePositions.key] as? ImagePositions
        span = positions?.positions[url]?.popLast()
    }
}

struct SyncRequest {
    var method: String
    var key: String
    var ifMatch: String?
    var body: Data
}

/// `status` 0 means the server was not reached; `body` is then the reason.
struct SyncReply {
    var status: UInt16
    var etag: String?
    var body: Data
}

struct SyncOutcome: Decodable {
    enum Failure: String, Decodable {
        case offline, unauthorized, busy, server, local
    }

    var localChanged: Bool
    /// Pictures that no note uses went to the trash, or came back.
    var swept = false
    var conflicts: Int
    var oversized: [String] = []
    var blocked: [String] = []
    var error: Failure?
    var message: String?
}

// MARK: - C values

func withBytes<R>(_ text: String, _ body: (DayleafBytes) -> R) -> R {
    var text = text
    return text.withUTF8 { body(DayleafBytes(ptr: $0.baseAddress, len: $0.count)) }
}

private func withBytes<R>(_ text: String?, _ body: (DayleafBytes) -> R) -> R {
    guard let text else { return body(DayleafBytes(ptr: nil, len: 0)) }
    return withBytes(text, body)
}

private func withBytes<R>(_ data: Data, _ body: (DayleafBytes) -> R) -> R {
    data.withUnsafeBytes {
        body(DayleafBytes(ptr: $0.bindMemory(to: UInt8.self).baseAddress, len: $0.count))
    }
}

private extension DayleafBytes {
    var data: Data? { ptr.map { Data(bytes: $0, count: len) } }
    var string: String? { data.map { String(decoding: $0, as: UTF8.self) } }
}

extension DayleafBuffer {
    /// Copies the bytes and releases the buffer.
    func take() -> Data? {
        guard let ptr else { return nil }
        defer { dayleaf_buffer_free(self) }
        return Data(bytes: ptr, count: len)
    }

    func string() -> String? {
        take().map { String(decoding: $0, as: UTF8.self) }
    }

    func decoded<T: Decodable>(using decoder: JSONDecoder = JSONDecoder()) -> T? {
        take().flatMap { data in
            do {
                return try decoder.decode(T.self, from: data)
            } catch {
                assertionFailure("Core returned unexpected JSON: \(error)")
                return nil
            }
        }
    }
}
