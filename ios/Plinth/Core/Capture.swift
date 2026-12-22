import Foundation

/// What is being written in the panel of the "+" button: a thought, a task or the start of a note.
/// The panel also changes thoughts and tasks.
@MainActor
@Observable
final class Capture {
    enum Mode: String, CaseIterable {
        case day, task, note

        var title: String {
            switch self {
            case .day: Day.Part.thoughts.title
            case .task: "待辦"
            case .note: "新筆記"
            }
        }

        var symbol: String {
            switch self {
            case .day: Day.Part.thoughts.symbol
            case .task: "checkmark.square"
            case .note: "square.and.pencil"
            }
        }
    }

    private(set) var isOpen = false
    var mode = Mode.day
    /// Kept when the panel is closed without sending, even if the app is.
    var text: String {
        didSet { if !isChanging { UserDefaults.standard.set(text, forKey: "draft") } }
    }
    var day: Date?
    var tags: [String] = []
    /// The task that is being changed, if there is one.
    private(set) var todo: Todo?
    /// The thought that is being changed, if there is one.
    private(set) var thought: Thought?
    /// The day that thoughts go to; `nil` is today.
    private var thoughtDay: Date?

    /// Where a new note goes; `nil` is the folder on screen.
    private var target: String?

    @ObservationIgnored private let library: Library

    init(library: Library) {
        self.library = library
        text = UserDefaults.standard.string(forKey: "draft") ?? ""
    }

    var isChanging: Bool { todo != nil || thought != nil }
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

    /// A thought for a day that is on screen.
    func openThought(for day: Date) {
        thoughtDay = day
        open(.day)
    }

    func open(_ thought: Thought) {
        self.thought = thought
        (mode, text) = (.day, thought.text)
        isOpen = true
    }

    func open(_ todo: Todo) {
        self.todo = todo
        (mode, text, day, tags) = (.task, todo.body, todo.day, todo.tags)
        isOpen = true
    }

    func close() {
        isOpen = false
        (thoughtDay, target) = (nil, nil)
        guard isChanging else { return }
        (todo, thought) = (nil, nil)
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
        if let thought {
            library.change(thought, text: text)
            return close()
        }
        let undo: (@MainActor () -> Void)?
        switch mode {
        case .day: undo = library.jot(text, on: thoughtDay)
        case .task: undo = library.addTasks(text, tags: tags, day: day)
        case .note where isInDiary:
            undo = library.append(text, to: Day.path(for: .now))
        case .note:
            undo = library.makeNote(Self.titled(text), in: folder).map(\.undo)
        }
        // What could not be saved stays here.
        guard let undo else { return }
        let (isSeen, isInDiary) = (self.isSeen, self.isInDiary)
        self.text = ""
        if goesOn { return }
        (day, tags) = (nil, [])
        close()
        if isSeen { return }
        let done = switch mode {
        case .note: isInDiary ? "已放進日記" : "已新增筆記"
        default: "已加到\(mode.title)"
        }
        library.notice = .init(text: done, undo: undo)
    }

    /// What is added shows up on the screen behind the panel.
    private var isSeen: Bool {
        switch mode {
        case .day:
            library.dayPart == .thoughts && library.document?.path == Day.path(for: thoughtDay ?? .now)
        case .task: library.tab == .tasks && library.document == nil
        case .note: isInDiary && library.document?.path == Day.path(for: .now)
        }
    }

    /// Goes on in a note of its own, on the whole screen.
    func expand() {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let (folder, isInDiary) = (self.folder, self.isInDiary)
        close()
        library.create(text: isInDiary ? text : Self.titled(text), in: folder)
        if library.document != nil { self.text = "" }
    }

    /// The templates to choose from, those used last first.
    static var templates: [NoteTemplate] { PlinthCore.templates(used: recentTemplates) }

    private static var recentTemplates: [String] {
        get { UserDefaults.standard.stringArray(forKey: "recentTemplates") ?? [] }
        set { UserDefaults.standard.set(newValue, forKey: "recentTemplates") }
    }

    /// Starts a note from `template`, or an empty one, on the whole screen. What was being written in
    /// the panel stays there.
    func start(from template: NoteTemplate?) {
        let folder = folder
        close()
        let last = library.document
        library.create(text: template?.text ?? "# ", in: folder, onItsOwn: true)
        guard let template, let document = library.document, document !== last else { return }
        Self.recentTemplates = Array(([template.id] + Self.recentTemplates.filter { $0 != template.id }).prefix(8))
    }

    /// New notes go into the folder on screen, unless another one was chosen.
    var folder: String {
        get { target ?? (library.tab == .home ? library.folder ?? "" : "") }
        set { target = newValue }
    }

    /// A new note in the diary is written into the one of today.
    private var isInDiary: Bool { folder == Day.Part.diary.folder }

    func title(of mode: Mode) -> String { mode == .note && isInDiary ? Day.Part.diary.title : mode.title }

    func symbol(of mode: Mode) -> String { mode == .note && isInDiary ? Day.Part.diary.symbol : mode.symbol }

    /// The first line of a new note is its title.
    private static func titled(_ text: String) -> String {
        text.hasPrefix("#") ? text : "# " + text.replacing(/\n+/, with: "\n\n", maxReplacements: 1)
    }
}
