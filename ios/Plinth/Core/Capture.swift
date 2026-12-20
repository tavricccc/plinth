import Foundation

/// What is being written in the panel of the "+" button: a thought, a task or the start of a note.
/// The panel also changes tasks.
@MainActor
@Observable
final class Capture {
    enum Mode: String, CaseIterable {
        case day, task, note

        var title: String {
            switch self {
            case .day: "今天"
            case .task: "待辦"
            case .note: "新筆記"
            }
        }
    }

    private(set) var isOpen = false
    var mode = Mode.day
    /// Kept when the panel is closed without sending, even if the app is.
    var text: String {
        didSet { if todo == nil { UserDefaults.standard.set(text, forKey: "draft") } }
    }
    var day: Date?
    var tags: [String] = []
    /// The task that is being changed, if there is one.
    private(set) var todo: Todo?

    @ObservationIgnored private let library: Library

    init(library: Library) {
        self.library = library
        text = UserDefaults.standard.string(forKey: "draft") ?? ""
    }

    var isEmpty: Bool { text.allSatisfy(\.isWhitespace) }

    /// Opens the panel with what fits the screen, or with `mode`.
    func open(_ mode: Mode? = nil) {
        self.mode = mode ?? (library.tab == .tasks ? .task : .day)
        isOpen = true
    }

    /// A task for a day that is on screen.
    func openTask(for day: Date) {
        self.day = day
        open(.task)
    }

    func open(_ todo: Todo) {
        self.todo = todo
        (mode, text, day, tags) = (.task, todo.body, todo.day, todo.tags)
        isOpen = true
    }

    func close() {
        isOpen = false
        guard todo != nil else { return }
        todo = nil
        (text, day, tags) = (UserDefaults.standard.string(forKey: "draft") ?? "", nil, [])
    }

    /// Puts the text where it belongs. The screen behind the panel stays; with `goesOn`, the panel
    /// does too.
    func send(goesOn: Bool = false) {
        guard !isEmpty else { return }
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if let todo {
            library.change(todo, body: text, tags: tags, day: day)
            return close()
        }
        let undo: (@MainActor () -> Void)?
        switch mode {
        case .day: undo = library.jot(text)
        case .task: undo = library.addTasks(text, tags: tags, day: day)
        case .note:
            undo = library.makeNote(Self.titled(text), in: folder).map(\.undo)
        }
        // What could not be saved stays here.
        guard let undo else { return }
        self.text = ""
        if goesOn { return }
        (day, tags) = (nil, [])
        close()
        // On their own screen, new tasks can be seen.
        if mode == .task, library.tab == .tasks, library.document == nil { return }
        library.notice = .init(text: mode == .note ? "已新增筆記" : "已加到\(mode.title)", undo: undo)
    }

    /// Goes on in a note of its own, on the whole screen.
    func expand() {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        close()
        library.create(text: Self.titled(text), in: folder)
        if library.document != nil { self.text = "" }
    }

    /// New notes go into the folder on screen.
    private var folder: String { library.tab == .home ? library.folder ?? "" : "" }

    /// The first line of a new note is its title.
    private static func titled(_ text: String) -> String {
        text.hasPrefix("#") ? text : "# " + text.replacing(/\n+/, with: "\n\n", maxReplacements: 1)
    }
}
