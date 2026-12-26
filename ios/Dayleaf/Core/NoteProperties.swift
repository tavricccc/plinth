import Foundation

/// The YAML at the start of a note, field by field; see `crates/dayleaf-mobile-ffi/src/properties.rs`.
struct NoteProperties: Decodable, Equatable {
    enum Kind: String, Decodable, CaseIterable {
        case text, number, checkbox, date, url, link, list, select, multiselect

        /// What can be added. The labels to choose from are settings of the desktop app.
        static let addable: [Kind] = [.text, .number, .checkbox, .date, .url, .link, .list]

        var title: String {
            switch self {
            case .text: "文字"
            case .number: "數字"
            case .checkbox: "核取方塊"
            case .date: "日期"
            case .url: "網址"
            case .link: "雙向連結"
            case .list: "文字清單"
            case .select: "單選"
            case .multiselect: "多選"
            }
        }

        var symbol: String {
            switch self {
            case .text: "text.alignleft"
            case .number: "number"
            case .checkbox: "checkmark.square"
            case .date: "calendar"
            case .url: "link"
            case .link: "doc.text"
            case .list: "list.bullet"
            case .select, .multiselect: "tag"
            }
        }

        /// What a new property starts with. Nothing at all would make it a text.
        var initial: String {
            switch self {
            case .number: "0"
            case .checkbox: "false"
            case .date: Day.stamp(of: .now)
            default: ""
            }
        }
    }

    struct Field: Decodable, Equatable, Identifiable {
        var id: String { name }
        var name: String
        var kind: Kind
        var input: String
        var items: [String]
        /// Nested values can only be changed in the source.
        var editable: Bool
        /// Kinds that the value can become without losing anything.
        var kinds: [Kind]

        /// The value in one line, for reading.
        var display: String {
            guard editable else { return "複雜 YAML" }
            return switch kind {
            case .checkbox: input == "true" ? "是" : "否"
            case .date: Day.date(from: input).map { Day.name(of: $0) } ?? input
            case .list: items.joined(separator: "、")
            default: input
            }
        }
    }

    /// Whether the YAML can be shown field by field.
    var readable = true
    var source: String?
    var fields: [Field] = []
}

struct PropertyChange: Encodable {
    private var type: String
    private var name: String?
    private var kind: String?
    private var input: String?
    private var items: [String]?
    private var adding: Bool?
    private var to: String?
    private var by: Int?
    private var source: String?

    static func set(_ field: NoteProperties.Field, _ input: String) -> Self {
        Self(type: "set", name: field.name, kind: field.kind.rawValue, input: input, adding: false)
    }
    static func set(_ field: NoteProperties.Field, items: [String]) -> Self {
        Self(type: "set", name: field.name, kind: field.kind.rawValue, input: "", items: items, adding: false)
    }
    static func add(_ name: String, _ kind: NoteProperties.Kind) -> Self {
        Self(
            type: "set", name: name, kind: kind.rawValue, input: kind.initial, items: kind == .list ? [] : nil,
            adding: true)
    }
    static func convert(_ field: NoteProperties.Field, to kind: NoteProperties.Kind) -> Self {
        Self(type: "convert", name: field.name, kind: kind.rawValue)
    }
    static func rename(_ field: NoteProperties.Field, to name: String) -> Self {
        Self(type: "rename", name: field.name, to: name)
    }
    static func remove(_ field: NoteProperties.Field) -> Self { Self(type: "remove", name: field.name) }
    static func move(_ field: NoteProperties.Field, by distance: Int) -> Self {
        Self(type: "move", name: field.name, by: distance)
    }
    static func source(_ text: String) -> Self { Self(type: "source", source: text) }
}
