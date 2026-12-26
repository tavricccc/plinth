import SwiftUI

/// The notes on this device, the open one, and what can be done with them.
@MainActor
@Observable
final class Library {
    private(set) var notes: [Note] = [] {
        didSet {
            let days = Set(notes.compactMap { Day.place(of: $0.id)?.date })
            if days != writtenDays { writtenDays = days }
        }
    }
    private(set) var folders: [String] = []
    /// Tasks of all notes, done or not.
    private(set) var todos: [Todo] = [] {
        didSet {
            let used = Dictionary(todos.flatMap(\.tags).map { ($0, 1) }, uniquingKeysWith: +)
                .sorted { ($0.value, $1.key) > ($1.value, $0.key) }.map(\.key)
            if used != tags { tags = used }
        }
    }
    /// Days that something was written on, in either part.
    private(set) var writtenDays: Set<Date> = []
    /// Tags of all tasks, the most used first.
    private(set) var tags: [String] = []
    /// What was jotted down, by the note it is in.
    private var thoughts: [String: [Thought]] = [:]
    private(set) var isLoaded = false
    /// The open note, on top of the first screen of its tab.
    private(set) var document: NoteDocument?
    /// The diary of `day`, which stands on the first screen of 今天.
    private(set) var diary: NoteDocument?
    private(set) var day = Day.start(of: .now)
    /// `day` moves on at midnight.
    @ObservationIgnored private var followsToday = true
    /// Where there is room, a note that is left for another one stays below it, to go back to.
    @ObservationIgnored var stacksNotes = false
    /// What is below the search and the open note, the last on top.
    private(set) var trail: [Left] = []
    /// Notes that may be shown again, and have to follow their files.
    @ObservationIgnored private let known = NSHashTable<NoteDocument>.weakObjects()
    /// Files outside of the vault that were opened, newest first.
    private(set) var localFiles = LocalFile.stored {
        didSet { LocalFile.stored = localFiles }
    }
    /// A short message at the bottom, if there is something to say.
    var notice: Notice?
    /// What the buttons at the bottom switch between.
    var tab = Tab.today {
        didSet { if tab != oldValue { isSearching = false } }
    }
    /// Counts how often the button of the tab on screen was tapped, which leads back to its start.
    private(set) var returns = 0
    /// The search is open, in front of the folder on screen.
    var isSearching = false
    /// Several things are being chosen, which needs the bottom of the screen.
    var isChoosing = false
    /// Folder on screen; `nil` is the first screen of 筆記.
    var folder: String? {
        didSet { UserDefaults.standard.set(folder, forKey: "folder") }
    }
    /// Symbols that were chosen for folders.
    private var icons: [String: String] {
        didSet { UserDefaults.standard.set(icons, forKey: "folderIcons") }
    }
    private(set) var pinned: Set<String> {
        didSet { UserDefaults.standard.set(Array(pinned), forKey: "pinned") }
    }

    /// Counts how often the vault was read again because something else may have changed it.
    private(set) var reloads = 0
    /// Called after something in the vault changed here, so that it gets synced.
    @ObservationIgnored var onChange: () -> Void = {}
    @ObservationIgnored private let index = NoteIndex()
    /// Counts what was changed here.
    @ObservationIgnored private var changes = 0

    enum Tab: String, CaseIterable {
        case today, calendar, tasks, notes
    }

    /// Screens on top of the first one of a tab: the folders down to the current one, the search, and
    /// the open note.
    enum Route: Hashable {
        case folder(String)
        case search
        case note(UUID)
    }

    /// Something that others were opened on top of.
    enum Left {
        case search
        case note(NoteDocument)

        var route: Route {
            switch self {
            case .search: .search
            case .note(let document): .note(document.id)
            }
        }
    }

    /// Everything that decides what is on screen.
    struct Place: Equatable {
        var tab: Tab
        var folder: String?
        var trail: [Left]
        var isSearching: Bool
        var document: NoteDocument?
        /// Only where it is on screen.
        var day: Date?

        static func == (one: Place, other: Place) -> Bool {
            one.tab == other.tab && one.day == other.day && one.folder == other.folder && one.isSearching == other.isSearching
                && one.document === other.document && one.trail.map(\.route) == other.trail.map(\.route)
        }
    }

    struct Notice: Identifiable {
        let id = UUID()
        var text: String
        var undo: (@MainActor () -> Void)?
    }

    init() {
        folder = UserDefaults.standard.string(forKey: "folder")
        icons = UserDefaults.standard.dictionary(forKey: "folderIcons") as? [String: String] ?? [:]
        pinned = Set(UserDefaults.standard.stringArray(forKey: "pinned") ?? [])
    }

    /// Notes in `folder` and the folders in it; all notes for `nil`.
    func notes(below folder: String?) -> [Note] {
        guard let folder else { return notes }
        return notes.filter { Vault.contains(folder, $0.id) }
    }

    /// Folders directly in `folder`.
    func folders(in folder: String?) -> [String] {
        folders.filter { Vault.folder(of: $0) == folder ?? "" }
    }

    // MARK: Screens

    /// What is being read or written: the open note, or the diary while nothing is on top of it.
    var current: NoteDocument? { document ?? (tab == .today && !isSearching ? diary : nil) }

    /// All that is on some screen, also behind the one in front.
    private var openDocuments: [NoteDocument] { [document, diary].compactMap { $0 } }

    /// Saves everything that is open. Returns `false` if some text exists only on screen.
    @discardableResult
    func save() -> Bool { openDocuments.map { $0.save() }.allSatisfy { $0 } }

    var routes: [Route] { routes(in: tab) }

    /// Only the tab on screen has a note open.
    func routes(in tab: Tab) -> [Route] {
        var routes: [Route] = []
        var path = ""
        for part in (tab == .notes ? folder ?? "" : "").split(separator: "/") {
            path = Vault.join(path, String(part))
            routes.append(.folder(path))
        }
        guard tab == self.tab else { return routes }
        routes += trail.map(\.route)
        if isSearching { routes.append(.search) }
        if let document { routes.append(.note(document.id)) }
        return routes
    }

    /// Follows a step back that the user took.
    func show(_ routes: [Route]) {
        if let document, !routes.contains(.note(document.id)), !close() { return }
        if isSearching, !routes.contains(.search) { isSearching = false }
        trail.removeAll { !routes.contains($0.route) }
        surface()
        guard tab == .notes else { return }
        var last: String?
        for case .folder(let path) in routes { last = path }
        if folder != last { folder = last }
    }

    /// Goes to the first screen of a tab. The button of the tab on screen leads back there, too.
    func go(to tab: Tab) {
        guard close() else { return }
        if tab == self.tab {
            if tab == .notes { folder = nil }
            returns += 1
        }
        if tab == .today { guard show(day: .now) else { return } }
        (isSearching, trail) = (false, [])
        self.tab = tab
    }

    /// Goes to a folder from anywhere; `nil` is the first screen of 筆記.
    func open(folder path: String?) {
        guard close() else { return }
        (isSearching, trail) = (false, [])
        (tab, folder) = (.notes, path)
    }

    func search() {
        guard document != nil || !isSearching, leave() else { return }
        trail.removeAll { $0.route == .search }
        isSearching = true
    }

    var place: Place {
        Place(
            tab: tab, folder: folder, trail: trail, isSearching: isSearching, document: document,
            day: tab == .today ? day : nil)
    }

    /// Shows a place from before, while no note is open. Returns `false` if its note is gone.
    func show(_ place: Place) -> Bool {
        place.document?.reload()
        guard place.document?.isGone != true else { return false }
        if let day = place.day { guard show(day: day) else { return false } }
        tab = place.tab
        folder = place.folder
        leaveMissingFolder()
        (trail, isSearching, document) = (place.trail, place.isSearching, place.document)
        return true
    }

    /// Closes the open note for something else, which goes on top of it if there is room.
    private func leave() -> Bool {
        let last = document
        guard close() else { return false }
        guard stacksNotes, let last, last.problem == nil, FileManager.default.fileExists(atPath: Vault.url(last.path).path)
        else { return true }
        if isSearching { trail = trail.filter { $0.route != .search } + [.search] }
        isSearching = false
        trail = (trail + [.note(last)]).suffix(8)
        return true
    }

    /// Goes on with what was below, once nothing is on top of it.
    private func surface() {
        guard document == nil, !isSearching else { return }
        while document == nil, case .note(let below) = trail.last {
            trail.removeLast()
            below.reload()
            if !below.isGone { document = below }
        }
        guard case .search = trail.last else { return }
        trail.removeLast()
        isSearching = true
    }

    func icon(of folder: String) -> FolderIcon {
        icons[folder].flatMap(FolderIcon.init) ?? Day.Part.allCases.first { $0.folder == folder }?.icon ?? .folder
    }

    func setIcon(_ icon: FolderIcon, of folder: String) { icons[folder] = icon.rawValue }

    func refresh() async {
        var listing: NoteIndex.Listing
        var known: Int
        // What was read before a change shows notes that are gone, or tasks as they were.
        repeat {
            known = changes
            listing = await index.refresh()
        } while known != changes
        // The first time everything is simply there.
        var transaction = Transaction()
        transaction.disablesAnimations = !isLoaded
        withTransaction(transaction) { take(listing) }
        leaveMissingFolder()
    }

    private func take(_ listing: NoteIndex.Listing) {
        // Assigning what is the same would draw every screen again.
        if notes != listing.notes { notes = listing.notes }
        if folders != listing.folders { folders = listing.folders }
        if todos != listing.todos { todos = listing.todos }
        if thoughts != listing.thoughts { thoughts = listing.thoughts }
        isLoaded = true
    }

    /// Steps back from the folder on screen to one that still exists.
    private func leaveMissingFolder() {
        while let current = folder, !folders.contains(current) {
            let parent = Vault.folder(of: current)
            folder = parent.isEmpty ? nil : parent
        }
    }

    func search(_ query: String) async -> [Note] { await index.search(query) }

    /// Rereads the vault after another app or a sync changed it.
    func reload() async {
        for document in openDocuments { document.reload() }
        dropIfGone()
        followToday()
        await refresh()
        reloads += 1
    }

    private func dropIfGone() {
        guard let document, document.isGone else { return }
        if document.isLocal { localFiles.removeAll { $0.id == document.path } }
        notice = Notice(text: document.isLocal ? "找不到這個檔案了" : "這則筆記已在另一台裝置刪除")
        self.document = nil
        surface()
    }

    // MARK: Coming back

    /// What was on screen, for when the system ended the app in the background.
    private struct Memory: Codable {
        static let key = "place"
        var tab: String
        var note: String?
        var caret: Int
        /// The day on screen, unless it is today.
        var day: String?
    }

    func remember() {
        let place = Memory(
            tab: tab.rawValue, note: document.flatMap { $0.isLocal ? nil : $0.path },
            caret: current?.editor.textView.selectedRange.location ?? 0, day: followsToday ? nil : Day.stamp(of: day))
        UserDefaults.standard.set(try? JSONEncoder().encode(place), forKey: Memory.key)
    }

    /// Opens what was on screen when the app was last left.
    func restore() {
        guard let data = UserDefaults.standard.data(forKey: Memory.key),
            let place = try? JSONDecoder().decode(Memory.self, from: data)
        else { return }
        // A note that keeps the app from starting is not opened again the next time.
        UserDefaults.standard.removeObject(forKey: Memory.key)
        let noteDay = place.note.flatMap { Day.place(of: $0)?.date }
        // The first screen was called "home" before there was 今天, which takes its place.
        guard let stored = Tab(rawValue: place.tab) else {
            tab = .today
            show(day: noteDay ?? .now)
            return
        }
        tab = stored
        // Days were notes on top of the calendar once.
        if noteDay != nil { tab = .today }
        if tab == .today { show(day: noteDay ?? place.day.flatMap { Day.date(from: $0) } ?? .now) }
        if let note = place.note, noteDay == nil {
            guard FileManager.default.fileExists(atPath: Vault.url(note).path) else { return }
            show(NoteDocument(path: note))
        }
        guard let editor = current?.editor else { return }
        editor.textView.selectedRange = NSRange(location: min(place.caret, editor.text.utf16.count), length: 0)
        if place.caret > 0 { editor.reveal(editor.textView.selectedRange.location) }
    }

    // MARK: Opening

    /// Opens a note, and scrolls to `location` in it.
    func open(_ path: String, at location: Int) {
        open(path)
        if let current, current.path == path { current.editor.reveal(location) }
    }

    func open(_ path: String?) {
        // A day is no note of its own, but a place to go to.
        if let path, let place = Day.place(of: path) { return open(day: place.date) }
        guard path != document?.path, leave(), let path else { return }
        if let file = localFiles.first(where: { $0.id == path }) {
            attempt("找不到「\(file.name)」") { show(local: try file.resolve()) }
        } else {
            show(NoteDocument(path: path))
        }
    }

    private func show(_ document: NoteDocument) {
        document.onGone = { [weak self] in self?.dropIfGone() }
        if !document.isLocal { document.onSave = { [weak self] in self?.changed() } }
        trail.removeAll { if case .note(let below) = $0 { below.path == document.path } else { false } }
        known.add(document)
        self.document = document
    }

    // MARK: Days

    /// Goes to a day from anywhere.
    func open(day: Date) {
        guard close(), show(day: day) else { return }
        (isSearching, trail, tab) = (false, [], .today)
    }

    /// Makes sure that there is a diary for 今天 to show.
    func showDay() {
        if diary == nil { show(day: followsToday ? .now : day) } else { followToday() }
    }

    /// Moves on to the new day after midnight, unless one is still writing.
    func followToday() {
        guard followsToday, diary != nil, !Day.isSame(day, .now), diary?.editor.state.isEditing != true else { return }
        show(day: .now)
    }

    @discardableResult
    private func show(day date: Date) -> Bool {
        let path = Day.path(for: date)
        if diary?.path != path {
            guard putAwayDiary() else { return false }
            let diary = NoteDocument(path: path, mayBeMissing: true)
            diary.onSave = { [weak self] in self?.changed() }
            (self.diary, day) = (diary, Day.start(of: date))
        }
        followsToday = Day.isSame(date, .now)
        return true
    }

    /// Saves the diary on screen. A day that nothing is written about needs no file. Returns `false`
    /// if it could not be saved.
    @discardableResult
    func putAwayDiary() -> Bool {
        guard let diary else { return true }
        guard diary.save() else {
            notice = Notice(text: "無法儲存「\(diary.name)」，所以先不關閉")
            return false
        }
        if diary.problem == nil, diary.isBlank {
            attempt("無法整理這一天") { if try removeBlank(diary.path) { changed() } }
            diary.reload()
        }
        return true
    }

    /// Removes the file of a note unless something is written in it. Returns whether it did.
    private func removeBlank(_ path: String) throws -> Bool {
        try Vault.locked {
            // A sync may have put text there that is not on screen yet.
            guard let data = try Vault.read(path), NoteDocument.isBlank(try TextFormat.decode(data).0, of: path)
            else { return false }
            try FileManager.default.removeItem(at: Vault.url(path))
            return true
        }
    }

    /// Opens the diary of today with the keyboard up at its end, after `text` was added there.
    func writeDiary(adding text: String = "") {
        let path = Day.path(for: .now)
        if !text.isEmpty, append(text, to: path) == nil { return }
        open(day: .now)
        guard let editor = current?.editor, current?.path == path else { return }
        let end = editor.text.utf16.count
        editor.textView.selectedRange = NSRange(location: end, length: 0)
        editor.reveal(end)
        if editor.textView.window == nil {
            editor.wantsFocus = true
        } else {
            editor.textView.becomeFirstResponder()
        }
    }

    /// Creates a note in `target`, or in the folder on screen, and opens it with the keyboard up. A
    /// new note in the diary is the one of today, unless it has to be a note of its own.
    func create(
        text: String = "# ", as type: String = "md", in target: String? = nil, onItsOwn: Bool = false
    ) {
        if !onItsOwn, (target ?? folder ?? "") == Day.Part.diary.folder {
            return writeDiary(adding: text == "# " ? "" : text)
        }
        guard leave() else { return }
        attempt("無法新增筆記") {
            let path = try Vault.locked {
                let path = Vault.freePath(Vault.untitled, extension: type, in: target ?? folder ?? "")
                try Vault.write(Data(text.utf8), to: path)
                return path
            }
            open(path)
            document?.editor.wantsFocus = true
            Task { await refresh() }
        }
    }

    /// Saves the open note; an empty new one is dropped, an unnamed one is named after its first
    /// line. Returns `false` and keeps the note open if it could not be saved.
    @discardableResult
    func close() -> Bool {
        guard let document else { return true }
        guard document.save() else {
            notice = Notice(text: "無法儲存「\(document.name)」，所以先不關閉")
            return false
        }
        self.document = nil
        guard document.problem == nil, !document.isLocal, !document.isPage, Vault.isUntitled(document.path)
        else { return true }
        attempt("無法命名筆記") {
            if document.isBlank {
                _ = try removeBlank(document.path)
                changed()
            } else if let name = document.suggestedName, !Vault.isUntitled(name) {
                let path = try relocate(document.path, name: name, folder: Vault.folder(of: document.path))
                if stacksNotes { document.moved(to: path) }
            }
        }
        return true
    }

    // MARK: Files outside of the vault

    /// Opens a file from the Files app or another app where it is.
    func open(file url: URL) {
        guard url.isFileURL else { return }
        let root = Vault.root.resolvingSymlinksInPath().path + "/"
        let file = url.resolvingSymlinksInPath().path
        guard file.hasPrefix(root) else {
            guard close() else { return }
            attempt("無法打開這個檔案") { show(local: url) }
            return
        }
        let path = String(file.dropFirst(root.count)).precomposedStringWithCanonicalMapping
        // Where iOS puts files that another app sends as a copy.
        guard Vault.folder(of: path) == "Inbox" else { return open(path) }
        attempt("無法打開這個檔案") {
            let target = try Vault.locked {
                let target = Vault.freePath(
                    Vault.stem(of: path), extension: (path as NSString).pathExtension, in: folder ?? "")
                try Vault.move(path, to: target)
                return target
            }
            open(target)
            changed()
        }
    }

    private func show(local url: URL) {
        let access = FileAccess(url)
        let file = LocalFile(access.url)
        localFiles.removeAll { $0.id == file.id }
        localFiles.insert(file, at: 0)
        show(NoteDocument(path: file.id, access: access))
    }

    /// Takes a file off the list. The file itself stays where it is.
    func forget(_ file: LocalFile) {
        if document?.path == file.id { guard close() else { return } }
        localFiles.removeAll { $0.id == file.id }
    }

    /// Copies files into the vault, where they get synced, and opens the last one.
    func add(_ urls: [URL]) {
        guard close() else { return }
        attempt(urls.count == 1 ? "無法匯入這個檔案" : "有檔案無法匯入") {
            for url in urls {
                let access = FileAccess(url)
                guard let data = try Vault.read(access.url.path) else {
                    throw CocoaError(.fileReadNoSuchFile)
                }
                _ = try TextFormat.decode(data)
                let name = Vault.fileName(from: url.deletingPathExtension().lastPathComponent)
                let path = try Vault.locked {
                    let path = Vault.freePath(
                        name ?? Vault.untitled,
                        extension: Vault.isNote(url.path) || Vault.isPage(url.path) ? url.pathExtension : "md",
                        in: folder ?? "")
                    try Vault.write(data, to: path)
                    return path
                }
                localFiles.removeAll { $0.id == url.path }
                show(NoteDocument(path: path))
            }
        }
        changed()
    }

    /// Copies the open file into the vault and goes on with the copy.
    func addOpenFile() {
        guard let file = localFiles.first(where: { $0.id == document?.path }) else { return }
        add(file)
    }

    /// Copies a file on the list into the vault.
    func add(_ file: LocalFile) {
        attempt("找不到「\(file.name)」") {
            let url = try file.resolve()
            add([url])
            if document?.isLocal == false { localFiles.removeAll { $0.id == file.id } }
        }
    }

    /// Opens the note that a link points to.
    func follow(_ link: String, from path: String) {
        let name = Links.name(of: link)
        guard !name.isEmpty else { return }
        if let match = Links.resolve(link, from: path, in: notes.map(\.id)) {
            open(match)
        } else {
            notice = Notice(text: "找不到「\(name)」")
        }
    }

    /// Notes with a link to the one at `path`.
    func mentions(of path: String) -> [Note] {
        let name = Vault.stem(of: path)
        let all = notes.map(\.id)
        return notes.filter { note in
            note.id != path && note.links.contains { link in
                Links.name(of: link).caseInsensitiveCompare(name) == .orderedSame
                    && Links.resolve(link, from: note.id, in: all) == path
            }
        }
    }

    // MARK: Between notes

    /// Makes a note of `text` in `folder` without opening it. Returns where it is, and
    /// what takes it away again.
    func makeNote(_ text: String, named name: String? = nil, in folder: String) -> (path: String, undo: @MainActor () -> Void)? {
        let first = DayleafCore.parse(text).blocks.map(\.plainText)
            .compactMap { $0.split(whereSeparator: \.isNewline).first }.first
        let file = (name ?? first.map { String($0) }).flatMap { Vault.fileName(from: $0) } ?? Vault.untitled
        let data = Data((text.trimmingCharacters(in: .newlines) + "\n").utf8)
        return attempt("無法新增筆記") {
            let new = try Vault.locked {
                let new = Vault.freePath(file, in: folder)
                try Vault.write(data, to: new)
                return new
            }
            notes.insert(Note(id: new, excerpt: "", modified: .now), at: 0)
            changed()
            return (new, { [weak self] in
                self?.attempt("無法復原") {
                    try Vault.locked {
                        // Something may have been written into it in the meantime.
                        guard try Vault.read(new) == data else { return }
                        try FileManager.default.removeItem(at: Vault.url(new))
                    }
                    self?.changed()
                }
            })
        }
    }

    /// Changes the text of a note, whether it is open or not; a note that does not exist is empty
    /// and gets created, and `nil` deletes it. Returns what takes the change back.
    private func rewrite(
        _ path: String, _ failure: String, _ change: (String) throws -> String?
    ) -> (@MainActor () -> Void)? {
        let open = openDocuments.first { $0.path == path }
        guard open?.save() != false else { return nil }
        defer { changed() }
        return attempt(failure) {
            let (old, new) = try Vault.locked {
                let old = try Vault.read(path)
                let (text, format) = try old.map(TextFormat.decode) ?? ("", TextFormat())
                let new = try change(text).map(format.encode)
                try Vault.put(new, at: path)
                if let new { LocalVersions.add(new, of: path) }
                return (old, new)
            }
            open?.reload()
            return { [weak self] in
                self?.attempt("無法復原") {
                    try Vault.locked {
                        guard try Vault.read(path) == new else { return }
                        try Vault.put(old, at: path)
                    }
                    self?.openDocuments.forEach { $0.reload() }
                    self?.changed()
                }
            }
        }
    }

    /// Adds blocks to the end of the note at `path`, which is created if there is none. Returns what
    /// takes them away again.
    @discardableResult
    func append(_ blocks: String, to path: String) -> (@MainActor () -> Void)? {
        rewrite(path, "無法加到「\(Vault.displayName(of: path))」") { $0.appending(blocks: blocks) }
    }

    // MARK: Tasks and the diary

    func thoughts(on day: Date) -> [Thought] { thoughts[Day.path(for: day, .thoughts)] ?? [] }

    /// Jots a thought down for `day`, with the time it came.
    @discardableResult
    func jot(_ text: String, on day: Date? = nil, at time: Date = .now) -> (@MainActor () -> Void)? {
        let path = Day.path(for: day ?? time, .thoughts)
        let undo = append(Thought.source(text, time: Day.time(of: time)), to: path)
        if undo != nil { for address in text.loneAddresses { addTitle(to: address, in: path) } }
        return undo
    }

    /// Gives an address that stands on its own the title of its page, as soon as that is known.
    private func addTitle(to address: String, in path: String) {
        guard let link = WebLink(address) else { return }
        Task {
            guard let title = await LinkPreviews.shared.title(of: link.url) else { return }
            func titled(_ text: String) -> String {
                text.split(separator: "\n", omittingEmptySubsequences: false).map { line in
                    let time = Thought.time(of: line)?.mark ?? ""
                    return line.dropFirst(time.count) == address ? time + WebLink.markdown(title, address) : String(line)
                }.joined(separator: "\n")
            }
            let text = (try? Vault.read(path)).flatMap { try? TextFormat.decode($0).0 } ?? ""
            guard titled(text) != text else { return }
            _ = rewrite(path, "無法更新連結") { titled($0) }
        }
    }

    func change(_ thought: Thought, text: String) {
        guard text != thought.text else { return }
        _ = rewrite(thought) { $0.replacingCharacters(in: $1, with: Thought.source(text, time: thought.time)) }
    }

    func delete(_ thought: Thought) {
        guard let undo = remove(thought) else { return }
        notice = Notice(text: "已刪除", undo: undo)
    }

    /// Makes a thought a part of the diary of its day.
    func moveToDiary(_ thought: Thought, of day: Date) {
        pass(thought, "已放進日記") { append(thought.text, to: Day.path(for: day)) }
    }

    func makeTask(of thought: Thought) {
        // `明天` is the day after the one it was written on.
        let written = Day.place(of: thought.note)?.date ?? .now
        pass(thought, "已變成待辦") { addTasks(thought.text.replacing(/\s*\n\s*/, with: " "), asOf: written) }
    }

    /// Takes a thought away once it has arrived somewhere else.
    private func pass(_ thought: Thought, _ text: String, _ arrive: () -> (@MainActor () -> Void)?) {
        guard let leave = arrive() else { return }
        guard let restore = remove(thought) else { return leave() }
        notice = Notice(text: text) {
            restore()
            leave()
        }
    }

    private func remove(_ thought: Thought) -> (@MainActor () -> Void)? {
        rewrite(thought) { text, range in
            let before = text.substring(to: range.location).replacing(/\s+$/, with: "")
            let after = text.substring(from: NSMaxRange(range)).replacing(/^\s+/, with: "")
            let rest = [before, after].filter { !$0.isEmpty }.joined(separator: "\n\n")
            return rest.isEmpty ? nil : rest + (after.isEmpty ? "\n" : "")
        }
    }

    /// Changes the note of a thought, given where it is, unless it is not there any more.
    private func rewrite(_ thought: Thought, _ change: (NSString, NSRange) -> String?) -> (@MainActor () -> Void)? {
        rewrite(thought.note, "這則剛剛改過了") { text in
            guard let now = Thought.all(in: text, of: thought.note).first(where: { $0.id == thought.id })
            else { throw CocoaError(.fileReadCorruptFile) }
            return change(text as NSString, now.range)
        }
    }

    /// Adds tasks, one for each line of `text`. A day that is written there, like `明天`, comes before
    /// `day`; `now` is what it is counted from.
    @discardableResult
    func addTasks(
        _ text: String, tags: [String] = [], day: Date? = nil, asOf now: Date = .now
    ) -> (@MainActor () -> Void)? {
        let lines = text.split(whereSeparator: \.isNewline).map { Words(String($0), now: now) }
            .filter { !$0.text.isEmpty }
        guard !lines.isEmpty else { return nil }
        let tasks = lines.map { words in
            let more = tags.filter { !words.tags.contains($0) }
            return "- [ ] " + Todo.source(words.text, tags: words.tags + more, day: words.day ?? day)
        }
        return append(tasks.joined(separator: "\n"), to: Todo.inbox)
    }

    /// Ticks a task off, or takes that back.
    func toggle(_ todo: Todo) {
        let line = NSRange(location: todo.location, length: 0)
        let undo = rewrite(todo) { text, _ in
            DayleafCore.edit(text, selection: line, command: .toggleTask)?.applied(to: text)
        }
        // The list does not wait for the file to be read again.
        if undo != nil, let index = todos.firstIndex(where: { $0.id == todo.id }) { todos[index].isDone.toggle() }
    }

    func change(_ todo: Todo, body: String, tags: [String], day: Date?) {
        // A task of the diary is for the day of the diary as it is.
        let day = day.flatMap { day in
            Day.date(of: todo.note).map { Day.isSame($0, day) } == true ? nil : day
        }
        let source = Todo.source(body, tags: tags, day: day, insteadOf: todo.source)
        guard source != todo.source else { return }
        _ = rewrite(todo) { text, line in
            let place = (text as NSString).range(of: todo.source, options: .backwards, range: line)
            return (text as NSString).replacingCharacters(in: place, with: source)
        }
    }

    /// Deletes a task and what is nested in it.
    func delete(_ todo: Todo) {
        let undo = rewrite(todo) { text, line in
            DayleafCore.blocks(text).first { $0.list && NSLocationInRange($0.start, line) }
                .flatMap { DayleafCore.deleteBlocks(text, at: [$0.start]) }?.applied(to: text)
        }
        guard let undo else { return }
        todos.removeAll { $0.id == todo.id }
        notice = Notice(text: "已刪除「\(todo.text)」", undo: undo)
    }

    /// Changes the note of a task, given the line the task is in, unless the task is not there any more.
    private func rewrite(_ todo: Todo, _ change: (String, NSRange) -> String?) -> (@MainActor () -> Void)? {
        rewrite(todo.note, "這個待辦剛剛改過了") { text in
            guard todo.location < text.utf16.count else { throw CocoaError(.fileReadCorruptFile) }
            let line = (text as NSString).lineRange(for: NSRange(location: todo.location, length: 0))
            guard (text as NSString).substring(with: line).contains(todo.source), let new = change(text, line)
            else { throw CocoaError(.fileReadCorruptFile) }
            return new
        }
    }

    // MARK: Organizing

    func rename(_ path: String, to raw: String) {
        guard let name = Vault.fileName(from: raw) else {
            notice = Notice(text: "這個名稱不能用")
            return
        }
        guard name != Vault.stem(of: path) else { return }
        attempt("無法重新命名") {
            try relocate(path, name: name, folder: Vault.folder(of: path))
        }
    }

    func move(_ path: String, to folder: String) {
        guard folder != Vault.folder(of: path) else { return }
        attempt("無法移動") { try relocate(path, name: Vault.stem(of: path), folder: folder) }
    }

    /// Creates a folder in `parent` and returns its path.
    @discardableResult
    func createFolder(_ raw: String, in parent: String? = nil) -> String? {
        guard let name = Vault.fileName(from: raw) else {
            notice = Notice(text: "這個名稱不能用")
            return nil
        }
        let path = Vault.freeFolder(name, in: parent ?? "")
        return attempt("無法新增資料夾") {
            try FileManager.default.createDirectory(at: Vault.url(path), withIntermediateDirectories: true)
            insert(folder: path)
            return path
        }
    }

    func renameFolder(_ path: String, to raw: String) {
        guard let name = Vault.fileName(from: raw) else {
            notice = Notice(text: "這個名稱不能用")
            return
        }
        guard name != (path as NSString).lastPathComponent else { return }
        attempt("無法重新命名") {
            try relocate(folder: path, to: Vault.freeFolder(name, in: Vault.folder(of: path), except: path))
        }
    }

    func moveFolder(_ path: String, to parent: String) {
        guard canMove(folder: path, to: parent) else { return }
        attempt("無法移動") {
            let name = (path as NSString).lastPathComponent
            try relocate(folder: path, to: Vault.freeFolder(name, in: parent))
        }
    }

    /// A folder goes neither into itself nor to where it is.
    func canMove(folder path: String, to parent: String) -> Bool {
        parent != path && !Vault.contains(path, parent) && Vault.folder(of: path) != parent
    }

    func togglePin(_ path: String) {
        if pinned.remove(path) == nil { pinned.insert(path) }
    }

    func delete(_ path: String) { delete(notes: [path], folders: []) }

    /// Deletes notes and whole folders; one tap brings them all back.
    func delete(notes paths: [String], folders: [String]) {
        let folders = folders.filter { path in !folders.contains { Vault.contains($0, path) } }
        let paths = paths.filter { path in !folders.contains { Vault.contains($0, path) } }
        var items: [Trash.Item] = []
        attempt("無法刪除") {
            if let document, paths.contains(document.path) || folders.contains(where: { Vault.contains($0, document.path) }) {
                guard document.save() else { throw CocoaError(.fileWriteUnknown) }
                self.document = nil
            }
            guard diary?.save() != false else { throw CocoaError(.fileWriteUnknown) }
            for path in folders + paths {
                items.append(try Vault.locked { try Trash.add(path, isFolder: folders.contains(path)) })
            }
        }
        diary?.reload()
        guard let first = items.first else { return }
        let gone = Set(items.map(\.path))
        notes.removeAll { note in gone.contains(note.id) || folders.contains { Vault.contains($0, note.id) } }
        self.folders.removeAll { path in gone.contains(path) || folders.contains { Vault.contains($0, path) } }
        if isLoaded { leaveMissingFolder() }
        trail.removeAll { if case .note(let below) = $0 { gone.contains(below.path) || folders.contains { Vault.contains($0, below.path) } } else { false } }
        surface()
        let deleted = items
        let what = items.count == 1 ? "「\(first.name)」" : " \(items.count) 個項目"
        notice = Notice(text: "已刪除\(what)") { [weak self] in deleted.forEach { self?.restore($0) } }
        changed()
    }

    /// Moves what was dropped on a folder. Returns whether there was anything to move.
    func take(_ items: [String], into target: String) -> Bool {
        let moved = items.filter { item in notes.contains { $0.id == item } && Vault.folder(of: item) != target }
        move(notes: moved, folders: [], to: target)
        return !moved.isEmpty
    }

    func move(notes paths: [String], folders: [String], to target: String) {
        for path in folders { moveFolder(path, to: target) }
        for path in paths { move(path, to: target) }
    }

    /// The two versions that `path` is one of, if sync could not merge them.
    func versions(of path: String) -> Vault.Versions? { Vault.versions(of: path, in: notes.map(\.id)) }

    /// Keeps one version under the name of the note. The other one goes to Recently Deleted, always
    /// as the copy, so that the history of the note stays with the note.
    func keep(_ kept: String, of versions: Vault.Versions) {
        settle(versions, "已保留這個版本，另一個移到「最近刪除」") {
            if kept == versions.note {
                _ = try Trash.add(versions.copy)
            } else {
                let old = Vault.conflictPath(for: versions.note)
                try Vault.put(Vault.read(versions.note), at: old)
                try Vault.put(Vault.read(versions.copy), at: versions.note)
                try Vault.put(nil, at: versions.copy)
                _ = try Trash.add(old)
            }
        }
    }

    /// Makes the second version a note of its own.
    func keepBoth(_ versions: Vault.Versions) {
        let path = Vault.freePath(
            Vault.stem(of: versions.note), extension: (versions.note as NSString).pathExtension,
            in: Vault.folder(of: versions.note))
        settle(versions, "另一個版本已另存為「\(Vault.displayName(of: path))」") {
            try Vault.move(versions.copy, to: path)
        }
    }

    /// Changes the files of `versions`, and leaves the note open if one of the two was.
    private func settle(_ versions: Vault.Versions, _ done: String, _ change: () throws -> Void) {
        attempt("無法處理這兩個版本") {
            let open = openDocuments.filter { [versions.note, versions.copy].contains($0.path) }
            guard open.allSatisfy({ $0.save() }) else { throw CocoaError(.fileWriteUnknown) }
            defer { changed() }
            try Vault.locked(change)
            if document?.path == versions.copy {
                document = nil
                self.open(versions.note)
            } else {
                for document in open { document.reload() }
            }
            notes.removeAll { $0.id == versions.copy }
            notice = Notice(text: done)
        }
    }

    func purge(_ item: Trash.Item) {
        attempt("無法刪除") {
            try Vault.locked {
                try Trash.remove(item)
                LocalVersions.forget(item.path, before: item.deleted)
            }
            changed()
        }
    }

    func restore(_ item: Trash.Item) {
        attempt("無法復原") {
            _ = try Vault.locked { try Trash.restore(item) }
            diary?.reload()
            changed()
        }
    }

    private func insert(folder path: String) {
        guard !folders.contains(path) else { return }
        folders = (folders + [path]).sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }

    private func relocate(folder path: String, to target: String) throws {
        guard save() else { throw CocoaError(.fileWriteUnknown) }
        func moved(_ old: String) -> String {
            old == path || Vault.contains(path, old) ? target + old.dropFirst(path.count) : old
        }
        try Vault.locked {
            let notes = notes.map(\.id)
            let plan = Links.changes(in: notes, of: notes, moved)
            try Vault.move(path, to: target)
            LocalVersions.move(path, to: target)
            for (note, data) in plan { try Vault.write(data, to: moved(note)) }
        }
        for document in known.allObjects where !document.isLocal { document.moved(to: moved(document.path)) }
        for document in openDocuments { document.reload() }
        pinned = Set(pinned.map(moved))
        icons = Dictionary(icons.map { (moved($0.key), $0.value) }) { first, _ in first }
        folders = folders.map(moved).sorted { $0.localizedStandardCompare($1) == .orderedAscending }
        notes = notes.map { note in
            var note = note
            note.id = moved(note.id)
            return note
        }
        folder = folder.map(moved)
        changed()
    }

    @discardableResult
    private func relocate(_ path: String, name: String, folder: String) throws -> String {
        guard save() else { throw CocoaError(.fileWriteUnknown) }
        let target = try Vault.locked {
            let target = Vault.freePath(
                name,
                extension: (path as NSString).pathExtension,
                in: folder,
                except: path
            )
            func moved(_ old: String) -> String { old == path ? target : old }
            let linking = notes.filter { !$0.links.isEmpty && $0.id != path }.map(\.id)
            let others = Links.changes(in: linking, of: notes.map(\.id), moved)
            if let adjusted = Links.changes(in: [path], of: [], moved)[path] {
                // The original is the last thing to go, so a failure leaves it as it was.
                try Vault.write(adjusted, to: target)
                do {
                    try FileManager.default.removeItem(at: Vault.url(path))
                } catch {
                    try? FileManager.default.removeItem(at: Vault.url(target))
                    throw error
                }
            } else {
                try Vault.move(path, to: target)
            }
            LocalVersions.move(path, to: target)
            for (note, data) in others { try Vault.write(data, to: note) }
            return target
        }
        for document in known.allObjects where document.path == path && (stacksNotes || document === self.document) {
            document.moved(to: target)
        }
        for document in openDocuments { document.reload() }
        if pinned.remove(path) != nil { pinned.insert(target) }
        changed()
        return target
    }

    private func changed() {
        changes += 1
        onChange()
        Task { await refresh() }
    }

    @discardableResult
    private func attempt<T>(_ failure: String, _ action: () throws -> T) -> T? {
        do { return try action() } catch {
            notice = Notice(text: failure)
            return nil
        }
    }
}
