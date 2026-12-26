import Foundation

/// What the interface around the editor shows.
@MainActor
@Observable
final class EditorState {
    /// The keyboard is up.
    var isEditing = false
    /// The panel to find text takes the bottom of the screen.
    var isFinding = false
    /// Whole blocks are being chosen.
    var isSelecting = false
    var selectedCount = 0
    /// The panel with what a block can be stands in front of the note.
    var showsFormat = false
    /// Writing goes on when that panel is closed.
    var isFormattingFromKeyboard = false
    /// Some of the text is selected while writing.
    var hasSelection = false
    /// Formatting at the caret or of the chosen blocks.
    var kinds: Set<Span.Kind> = []
    var heading: Int?
    /// Counts the changes of the text, for what shows something of it elsewhere.
    var edits = 0
    var canUndo = false
    var canRedo = false

    /// Assigns only what is different, so that typing does not redraw the interface.
    func set<T: Equatable>(_ key: ReferenceWritableKeyPath<EditorState, T>, _ value: T) {
        if self[keyPath: key] != value { self[keyPath: key] = value }
    }

    func isOn(_ command: Command) -> Bool {
        switch command {
        case .bold: kinds.contains(.strong)
        case .italic: kinds.contains(.emphasis)
        case .strike: kinds.contains(.strike)
        case .highlight: kinds.contains(.highlight)
        case .code: kinds.contains(.code)
        case .link: kinds.contains(.link)
        case .heading1: heading == 1
        case .heading2: heading == 2
        case .heading3: heading == 3
        case .body: kinds.isDisjoint(with: [.heading, .bullet, .ordered, .task, .quote, .codeBlock])
        case .bullet: kinds.contains(.bullet)
        case .ordered: kinds.contains(.ordered)
        case .task: kinds.contains(.task)
        case .quote: kinds.contains(.quote) && !kinds.contains(.alert)
        case .callout: kinds.contains(.alert)
        case .codeBlock: kinds.contains(.codeBlock)
        default: false
        }
    }
}
