import Foundation

/// The notes on this device, the open one, and what can be done with them.
@MainActor
@Observable
final class Library {
    private(set) var notes: [Note] = []
    private(set) var folders: [String] = []
    /// Unfinished tasks of all notes.
    private(set) var tasks: [OpenTask] = []
    private(set) var isLoaded = false
    private(set) var document: NoteDocument?
    /// Files outside of the vault that were opened, newest first.
    private(set) var localFiles = LocalFile.stored {
        didSet { LocalFile.stored = localFiles }
    }
    /// A short message at the bottom, if there is something to say.
    var notice: Notice?
    /// Folder on screen; `nil` is the home screen.
    var folder: String? {
        didSet { UserDefaults.standard.set(folder, forKey: "folder") }
    }
    /// The screen with all the tasks is open.
    var showsTasks = false
    /// Colors that were chosen for folders.
    private var colors: [String: Int] {
        didSet { UserDefaults.standard.set(colors, forKey: "folderTints") }
    }
    private(set) var pinned: Set<String> {
        didSet { UserDefaults.standard.set(Array(pinned), forKey: "pinned") }
    }

    /// Called after something in the vault changed here, so that it gets synced.
    @ObservationIgnored var onChange: () -> Void = {}
    @ObservationIgnored private let index = NoteIndex()

    /// Screens on top of the home screen: the tasks or the folders down to the current one, then the
    /// open note.
    enum Route: Hashable {
        case tasks
        case folder(String)
        case note(UUID)
    }

    struct Notice: Identifiable {
        let id = UUID()
        var text: String
        var undo: (@MainActor () -> Void)?
    }

    init() {
        folder = UserDefaults.standard.string(forKey: "folder")
        colors = UserDefaults.standard.dictionary(forKey: "folderTints") as? [String: Int] ?? [:]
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

    var routes: [Route] {
        var routes: [Route] = []
        var path = ""
        if showsTasks { routes.append(.tasks) }
        for part in (showsTasks ? "" : folder ?? "").split(separator: "/") {
            path = Vault.join(path, String(part))
            routes.append(.folder(path))
        }
        if let document { routes.append(.note(document.id)) }
        return routes
    }

    /// Follows a step back that the user took.
    func show(_ routes: [Route]) {
        if let document, !routes.contains(.note(document.id)), !close() { return }
        showsTasks = routes.contains(.tasks)
        var last: String?
        for case .folder(let path) in routes { last = path }
        if folder != last { folder = last }
    }

    func color(of folder: String) -> FolderColor {
        colors[folder].flatMap { FolderColor(rawValue: $0) } ?? .graphite
    }

    func setColor(_ color: FolderColor, of folder: String) { colors[folder] = color.rawValue }

    func refresh() async {
        let listing = await index.refresh()
        notes = listing.notes
        folders = listing.folders
        tasks = listing.tasks
        isLoaded = true
        leaveMissingFolder()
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
        document?.reload()
        dropIfGone()
        await refresh()
    }

    private func dropIfGone() {
        guard let document, document.isGone else { return }
        if document.isLocal { localFiles.removeAll { $0.id == document.path } }
        notice = Notice(text: document.isLocal ? "找不到這個檔案了" : "這則筆記已在另一台裝置刪除")
        self.document = nil
    }

    // MARK: Opening

    /// Opens a note, and scrolls to `location` in it.
    func open(_ path: String, at location: Int) {
        open(path)
        if let document, document.path == path { document.editor.reveal(location) }
    }

    func open(_ path: String?) {
        guard path != document?.path, close(), let path else { return }
        if let file = localFiles.first(where: { $0.id == path }) {
            attempt("找不到「\(file.name)」") { show(local: try file.resolve()) }
        } else {
            show(NoteDocument(path: path))
        }
    }

    private func show(_ document: NoteDocument) {
        document.onGone = { [weak self] in self?.dropIfGone() }
        if !document.isLocal { document.onSave = { [weak self] in self?.changed() } }
        self.document = document
    }

    /// Opens the note of a day and creates it if there is none. It takes the place of another day.
    func open(day: Date) {
        let path = Day.path(for: day)
        guard path != document?.path else { return }
        let screen = document.flatMap { Day.date(of: $0.path) == nil ? nil : $0.id }
        guard close() else { return }
        attempt("無法打開這一天") {
            try Vault.locked {
                if try Vault.read(path) == nil { try Vault.write(Data(), to: path) }
            }
            show(NoteDocument(path: path, id: screen ?? UUID()))
            Task { await refresh() }
        }
    }

    /// Creates a note in `target`, or in the folder on screen, and opens it with the keyboard up.
    func create(text: String = "# ", in target: String? = nil) {
        guard close() else { return }
        attempt("無法新增筆記") {
            let path = try Vault.locked {
                let path = Vault.freePath(Vault.untitled, in: target ?? folder ?? "")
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
        let isEmptyDay = Day.date(of: document.path) != nil && document.isBlank
        guard document.problem == nil, !document.isLocal, isEmptyDay || Vault.isUntitled(document.path)
        else { return true }
        attempt("無法命名筆記") {
            if document.isBlank {
                try Vault.locked {
                    // A sync may have put text there that is not on screen yet.
                    guard let data = try Vault.read(document.path),
                        NoteDocument.isBlank(try TextFormat.decode(data).0)
                    else { return }
                    try FileManager.default.removeItem(at: Vault.url(document.path))
                }
                changed()
            } else if let name = document.suggestedName, !Vault.isUntitled(name) {
                try relocate(document.path, name: name, folder: Vault.folder(of: document.path))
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
                        extension: Vault.isNote(url.path) ? url.pathExtension : "md",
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

    /// Makes a note of `text` next to the one at `path` without opening it. Returns where it is, and
    /// what takes it away again.
    func makeNote(_ text: String, named name: String? = nil, beside path: String) -> (path: String, undo: @MainActor () -> Void)? {
        let first = PlinthCore.parse(text).blocks.map(\.plainText)
            .compactMap { $0.split(whereSeparator: \.isNewline).first }.first
        let file = (name ?? first.map { String($0) }).flatMap { Vault.fileName(from: $0) } ?? Vault.untitled
        let data = Data((text.trimmingCharacters(in: .newlines) + "\n").utf8)
        return attempt("無法新增筆記") {
            let new = try Vault.locked {
                let new = Vault.freePath(file, in: Vault.folder(of: path))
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

    /// Adds blocks to the end of the note at `path`, which is created if there is none. Returns what
    /// takes them away again.
    @discardableResult
    func append(_ blocks: String, to path: String) -> (@MainActor () -> Void)? {
        let open = document?.path == path ? document : nil
        guard open?.save() != false else { return nil }
        return attempt("無法加到「\(Vault.displayName(of: path))」") {
            let (old, new) = try Vault.locked {
                let old = try Vault.read(path)
                let (text, format) = try old.map(TextFormat.decode) ?? ("", TextFormat())
                let new = format.encode(text.appending(blocks: blocks))
                try Vault.write(new, to: path)
                return (old, new)
            }
            open?.reload()
            changed()
            return { [weak self] in
                self?.attempt("無法復原") {
                    try Vault.locked {
                        guard try Vault.read(path) == new else { return }
                        if let old {
                            try Vault.write(old, to: path)
                        } else {
                            try FileManager.default.removeItem(at: Vault.url(path))
                        }
                    }
                    self?.document?.reload()
                    self?.changed()
                }
            }
        }
    }

    /// Adds a task to the note of today.
    func addTask(_ text: String) { append("- [ ] \(text)", to: Day.path(for: .now)) }

    /// Ticks a task off, or takes that back.
    func toggle(_ task: OpenTask) {
        let open = document?.path == task.note ? document : nil
        guard open?.save() != false else { return }
        attempt("這個待辦剛剛改過了") {
            try Vault.locked {
                guard let data = try Vault.read(task.note) else { throw CocoaError(.fileReadNoSuchFile) }
                let (text, format) = try TextFormat.decode(data)
                let place = NSRange(location: task.location, length: 0)
                guard task.location < text.utf16.count,
                    (text as NSString).substring(with: (text as NSString).lineRange(for: place)).contains(task.source),
                    let edit = PlinthCore.edit(text, selection: place, command: .toggleTask)
                else { throw CocoaError(.fileReadCorruptFile) }
                try Vault.write(format.encode(edit.applied(to: text)), to: task.note)
            }
            open?.reload()
        }
        changed()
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
            for path in folders + paths {
                items.append(try Vault.locked { try Trash.add(path, isFolder: folders.contains(path)) })
            }
        }
        guard let first = items.first else { return }
        let gone = Set(items.map(\.path))
        notes.removeAll { note in gone.contains(note.id) || folders.contains { Vault.contains($0, note.id) } }
        self.folders.removeAll { path in gone.contains(path) || folders.contains { Vault.contains($0, path) } }
        if isLoaded { leaveMissingFolder() }
        let deleted = items
        let what = items.count == 1 ? "「\(first.name)」" : " \(items.count) 個項目"
        notice = Notice(text: "已刪除\(what)") { [weak self] in deleted.forEach { self?.restore($0) } }
        changed()
    }

    func move(notes paths: [String], folders: [String], to target: String) {
        for path in folders { moveFolder(path, to: target) }
        for path in paths { move(path, to: target) }
    }

    func restore(_ item: Trash.Item) {
        attempt("無法復原") {
            _ = try Vault.locked { try Trash.restore(item) }
            changed()
        }
    }

    private func insert(folder path: String) {
        guard !folders.contains(path) else { return }
        folders = (folders + [path]).sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }

    private func relocate(folder path: String, to target: String) throws {
        guard document?.save() != false else { throw CocoaError(.fileWriteUnknown) }
        func moved(_ old: String) -> String {
            old == path || Vault.contains(path, old) ? target + old.dropFirst(path.count) : old
        }
        try Vault.locked {
            let notes = notes.map(\.id)
            let plan = Links.changes(in: notes, of: notes, moved)
            try Vault.move(path, to: target)
            for (note, data) in plan { try Vault.write(data, to: moved(note)) }
        }
        if let document {
            if !document.isLocal { document.moved(to: moved(document.path)) }
            document.reload()
        }
        pinned = Set(pinned.map(moved))
        colors = Dictionary(colors.map { (moved($0.key), $0.value) }) { first, _ in first }
        folders = folders.map(moved).sorted { $0.localizedStandardCompare($1) == .orderedAscending }
        notes = notes.map { note in
            var note = note
            note.id = moved(note.id)
            return note
        }
        folder = folder.map(moved)
        changed()
    }

    private func relocate(_ path: String, name: String, folder: String) throws {
        guard document?.save() != false else { throw CocoaError(.fileWriteUnknown) }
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
            for (note, data) in others { try Vault.write(data, to: note) }
            return target
        }
        if let document {
            if document.path == path { document.moved(to: target) }
            document.reload()
        }
        if pinned.remove(path) != nil { pinned.insert(target) }
        changed()
    }

    private func changed() {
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
