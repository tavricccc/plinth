import Foundation

/// The notes on this device, the open one, and what can be done with them.
@MainActor
@Observable
final class Library {
    private(set) var notes: [Note] = []
    private(set) var folders: [String] = []
    private(set) var isLoaded = false
    private(set) var document: NoteDocument?
    /// Files outside of the vault that were opened, newest first.
    private(set) var localFiles = LocalFile.stored {
        didSet { LocalFile.stored = localFiles }
    }
    /// A short message at the bottom, if there is something to say.
    var notice: Notice?
    /// Folder shown in the list; `nil` is all notes.
    var folder: String? {
        didSet { UserDefaults.standard.set(folder, forKey: "folder") }
    }
    private(set) var pinned: Set<String> {
        didSet { UserDefaults.standard.set(Array(pinned), forKey: "pinned") }
    }

    /// Called after something in the vault changed here, so that it gets synced.
    @ObservationIgnored var onChange: () -> Void = {}
    @ObservationIgnored private let index = NoteIndex()

    struct Notice: Identifiable {
        let id = UUID()
        var text: String
        var undo: (@MainActor () -> Void)?
    }

    init() {
        folder = UserDefaults.standard.string(forKey: "folder")
        pinned = Set(UserDefaults.standard.stringArray(forKey: "pinned") ?? [])
    }

    var visibleNotes: [Note] {
        guard let folder else { return notes }
        return notes.filter { $0.folder == folder || $0.folder.hasPrefix(folder + "/") }
    }

    func refresh() async {
        let listing = await index.refresh()
        notes = listing.notes
        folders = listing.folders
        isLoaded = true
        if let folder, !folders.contains(folder) { self.folder = nil }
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

    /// Creates a note in the folder on screen and opens it with the keyboard up.
    func create(text: String = "# ") {
        guard close() else { return }
        attempt("無法新增筆記") {
            let path = try Vault.locked {
                let path = Vault.freePath(Vault.untitled, in: folder ?? "")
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
        guard document.problem == nil, !document.isLocal, Vault.isUntitled(document.path) else {
            return true
        }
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
            return attempt("無法打開這個檔案") { show(local: url) }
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
        let target = (link.removingPercentEncoding ?? link)
            .split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false)[0]
            .precomposedStringWithCanonicalMapping
        guard !target.isEmpty else { return }
        var parts = Vault.folder(of: path).split(separator: "/").map(String.init)
        for part in target.split(separator: "/") where part != "." {
            if part == ".." { _ = parts.popLast() } else { parts.append(String(part)) }
        }
        let relative = parts.joined(separator: "/")
        let name = Vault.isNote(target) ? Vault.stem(of: target) : (target as NSString).lastPathComponent
        let match = notes.first { $0.id == relative || $0.id == relative + ".md" }
            ?? notes.first { Vault.stem(of: $0.id).caseInsensitiveCompare(name) == .orderedSame }
        if let match {
            open(match.id)
        } else {
            notice = Notice(text: "找不到「\(name)」")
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

    func createFolder(_ raw: String) {
        guard let name = Vault.fileName(from: raw) else {
            notice = Notice(text: "這個名稱不能用")
            return
        }
        attempt("無法新增資料夾") {
            try FileManager.default.createDirectory(
                at: Vault.url(name), withIntermediateDirectories: true)
            if !folders.contains(name) { folders.append(name) }
            folder = name
        }
    }

    func togglePin(_ path: String) {
        if pinned.remove(path) == nil { pinned.insert(path) }
    }

    func delete(_ path: String) {
        attempt("無法刪除") {
            if let document, document.path == path {
                guard document.save() else { throw CocoaError(.fileWriteUnknown) }
                self.document = nil
            }
            let item = try Vault.locked { try Trash.add(path) }
            notes.removeAll { $0.id == path }
            notice = Notice(text: "已刪除「\(item.name)」") { [weak self] in self?.restore(item) }
            changed()
        }
    }

    func restore(_ item: Trash.Item) {
        attempt("無法復原") {
            _ = try Vault.locked { try Trash.restore(item) }
            changed()
        }
    }

    private func relocate(_ path: String, name: String, folder: String) throws {
        let document = document?.path == path ? document : nil
        guard document?.save() != false else { throw CocoaError(.fileWriteUnknown) }
        let target = try Vault.locked {
            let target = Vault.freePath(
                name,
                extension: (path as NSString).pathExtension,
                in: folder,
                except: path
            )
            if folder != Vault.folder(of: path), let adjusted = try relinked(path, for: folder) {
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
            return target
        }
        document?.moved(to: target)
        document?.reload()
        if pinned.remove(path) != nil { pinned.insert(target) }
        changed()
    }

    /// Contents of a note with its image paths adjusted to `folder`, or `nil` if they stay the same.
    private func relinked(_ path: String, for folder: String) throws -> Data? {
        let data = try Data(contentsOf: Vault.url(path))
        guard let (text, format) = try? TextFormat.decode(data) else { return nil }
        let source = Vault.folder(of: path).split(separator: "/")
        let target = folder.split(separator: "/")
        let shared = zip(source, target).prefix { $0 == $1 }.count
        let way = (target.dropFirst(shared).map { _ in ".." } + source.dropFirst(shared))
            .joined(separator: "/")
        let result = NSMutableString(string: text)
        for span in PlinthCore.spans(text).reversed() where span.kind == .image {
            let link = result.substring(with: span.extra)
            guard NoteEditor.localImage(link, in: Vault.url(Vault.folder(of: path))) != nil else {
                continue
            }
            let plain = link.hasPrefix("./") ? String(link.dropFirst(2)) : link
            result.replaceCharacters(in: span.extra, with: way.isEmpty ? plain : "\(way)/\(plain)")
        }
        return result as String == text ? nil : format.encode(result as String)
    }

    private func changed() {
        onChange()
        Task { await refresh() }
    }

    private func attempt(_ failure: String, _ action: () throws -> Void) {
        do { try action() } catch { notice = Notice(text: failure) }
    }
}
