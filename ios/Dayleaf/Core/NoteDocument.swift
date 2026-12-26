import UIKit

/// One open note: its text view, and the file behind it.
@MainActor
@Observable
final class NoteDocument {
    /// Stays the same when the file is renamed or moved.
    let id = UUID()
    private(set) var path: String
    /// Set when the file cannot be read or written; shown instead of failing silently.
    private(set) var problem: String?
    /// The file was deleted while the note was open and unchanged here.
    private(set) var isGone = false
    /// Counts the changes that came from outside, for views that show the text in another form.
    private(set) var revision = 0

    @ObservationIgnored let editor: NoteEditor
    /// The pages of a Typst document.
    @ObservationIgnored private(set) lazy var typst = TypstHost(path: path)
    /// Called after every successful save.
    @ObservationIgnored var onSave: () -> Void = {}
    /// Called when a reload that had to wait finds the file deleted.
    @ObservationIgnored var onGone: () -> Void = {}

    /// Text of the file as last read or written: the common ancestor when the file changes.
    @ObservationIgnored private var saved = ""
    @ObservationIgnored private var format = TextFormat()
    @ObservationIgnored private var isReadable = false
    @ObservationIgnored private var pendingSave: Task<Void, Never>?
    @ObservationIgnored private var needsReload = false
    /// The next text saved does not take the place of the last version.
    @ObservationIgnored private var keepsApart = false
    /// Keeps a file outside of the vault accessible.
    @ObservationIgnored private let access: FileAccess?
    /// Without a file it is an empty text, which gets one as soon as something is written: a day of the diary.
    @ObservationIgnored private let mayBeMissing: Bool

    init(path: String, access: FileAccess? = nil, mayBeMissing: Bool = false) {
        self.path = path
        self.access = access
        self.mayBeMissing = mayBeMissing
        editor = NoteEditor(language: Vault.isTypst(path) ? .typst : Vault.isPage(path) ? .plain : .markdown)
        editor.folder = Vault.url(Vault.folder(of: path))
        do {
            if let data = try Vault.read(path) {
                (saved, format) = try TextFormat.decode(data)
            } else if !mayBeMissing {
                throw CocoaError(.fileReadNoSuchFile)
            }
            isReadable = true
            editor.load(saved)
        } catch {
            problem = "無法讀取這個檔案"
            editor.textView.isEditable = false
        }
        editor.onChange = { [weak self] in
            self?.editor.state.edits += 1
            self?.scheduleSave()
        }
    }

    var name: String { Vault.displayName(of: path) }
    var isDirty: Bool { isReadable && editor.text != saved }
    /// A file outside of the vault, which is edited in its place and not synced.
    var isLocal: Bool { Vault.isLocal(path) }
    /// An HTML file, of which the text view only keeps the source.
    var isPage: Bool { Vault.isPage(path) }
    var isTypst: Bool { Vault.isTypst(path) }
    /// Whether a word is being composed, for example with Zhuyin.
    var isComposing: Bool { editor.textView.markedTextRange != nil }

    /// Whether nothing was written yet, apart from the heading mark a new note starts with.
    var isBlank: Bool { isReadable && Self.isBlank(editor.text, of: path) }

    static func isBlank(_ text: String, of path: String) -> Bool {
        let mark: CharacterSet = Vault.isTypst(path) ? ["="] : ["#"]
        return text.trimmingCharacters(in: .whitespacesAndNewlines.union(mark)).isEmpty
    }

    private func scheduleSave(after delay: Duration = .milliseconds(700)) {
        pendingSave?.cancel()
        pendingSave = Task { [weak self] in
            try? await Task.sleep(for: delay)
            if !Task.isCancelled { self?.saveIfIdle() }
        }
    }

    /// Saves unless that would interrupt something: the sync engine working on the files, or the
    /// composition of a word.
    private func saveIfIdle() {
        guard !isComposing, Vault.lock.try() else {
            scheduleSave(after: .milliseconds(200))
            return
        }
        if needsReload { reconcile() } else { store() }
        Vault.lock.unlock()
        if isGone { onGone() }
    }

    /// Writes unsaved text now. Returns `false` if text is left that exists only on screen.
    @discardableResult
    func save() -> Bool {
        pendingSave?.cancel()
        Vault.locked { store() }
        return !isDirty
    }

    /// Takes over changes that were made to the file by a sync or in another app.
    func reload() {
        guard isReadable else { return }
        guard !isComposing else {
            needsReload = true
            scheduleSave(after: .milliseconds(200))
            return
        }
        Vault.locked { reconcile() }
    }

    /// Caller holds `Vault.lock`.
    private func reconcile() {
        needsReload = false
        guard !isDirty else { return store() }
        do {
            let data = try Vault.read(path)
            guard data != nil || mayBeMissing else {
                isGone = true
                return
            }
            let contents = try data.map(TextFormat.decode) ?? ("", TextFormat())
            guard contents.0 != saved else { return }
            (saved, format) = contents
            editor.update(to: saved)
            revision += 1
        } catch {
            // Nothing to lose here; if text is added later, saving it deals with the file.
        }
    }

    /// Caller holds `Vault.lock`.
    private func store() {
        guard isDirty else { return }
        let ours = editor.text
        do {
            var merged = ours
            let data: Data?
            let theirs: String?
            do {
                data = try Vault.read(path)
                theirs = try data.map { try TextFormat.decode($0).0 }
            } catch {
                return try keepCopy(of: ours)
            }
            if let data, let theirs, theirs != saved, theirs != ours {
                if let clean = DayleafCore.merge(base: saved, ours: ours, theirs: theirs) {
                    merged = clean
                } else {
                    try Vault.write(data, to: Vault.conflictPath(for: path))
                }
            }
            // Until the first sync, the text from before is nowhere else.
            if let data, !SyncService.hasSynced, LocalVersions.all(of: path).isEmpty {
                LocalVersions.add(data, of: path)
                keepsApart = true
            }
            let written = format.encode(merged)
            try Vault.write(written, to: path)
            LocalVersions.add(written, of: path, apart: keepsApart)
            keepsApart = false
            saved = merged
            problem = nil
            if merged != ours {
                editor.update(to: merged)
                revision += 1
            }
            onSave()
        } catch {
            problem = "無法儲存，修改還留在畫面上"
        }
    }

    /// The file exists but is not the text it was: it stays as it is, and the changes made here go
    /// into a file of their own.
    private func keepCopy(of text: String) throws {
        try Vault.write(format.encode(text), to: Vault.conflictPath(for: path))
        saved = text
        isReadable = false
        editor.textView.isEditable = false
        problem = "無法讀取原本的檔案，你的修改已另存衝突副本"
        onSave()
    }

    /// The text as saved, as the sync server names it.
    var savedHash: String { LocalVersions.hash(format.encode(saved)) }

    /// Puts an earlier text in the place of this one, as an edit like any other. The text of now stays
    /// a version of its own, on the server or here. Returns whether that is certain and it was done.
    func restore(_ text: String) -> Bool {
        guard isReadable, !isComposing, save() else { return false }
        Vault.locked { LocalVersions.add(format.encode(saved), of: path, apart: true) }
        keepsApart = true
        editor.replace(NSRange(location: 0, length: editor.text.utf16.count), with: text)
        editor.textView.selectedRange = NSRange(location: 0, length: 0)
        revision += 1
        return save()
    }

    /// Returns `false`, and leaves the text alone, when `change` is not possible.
    func change(_ change: PropertyChange) -> Bool {
        guard isReadable, !isComposing, Vault.isMarkdown(path), let edit = DayleafCore.edit(editor.text, properties: change) else { return false }
        let range = NSRange(location: edit.start, length: edit.end - edit.start)
        guard range.length > 0 || !edit.text.isEmpty else { return true }
        editor.replaceElsewhere(range, with: edit.text)
        revision += 1
        return true
    }

    /// Follows the file to a new place.
    func moved(to path: String) {
        self.path = path
        editor.folder = Vault.url(Vault.folder(of: path))
        if isTypst { typst.moved(to: path) }
    }

    /// First line as a file name, for notes the user has not named.
    var suggestedName: String? {
        let parsed = isTypst
            ? DayleafCore.parse(typst: editor.text, lines: 4) : DayleafCore.parse(String(editor.text.prefix(2000)))
        return parsed.blocks.lazy.map(\.plainText)
            .compactMap { $0.split(whereSeparator: \.isNewline).first }
            .compactMap { Vault.fileName(from: String($0)) }
            .first
    }
}

/// Permission to use a file that the user picked outside of the app, for as long as this exists.
final class FileAccess {
    let url: URL
    private let isScoped: Bool

    init(_ url: URL) {
        self.url = url
        isScoped = url.startAccessingSecurityScopedResource()
    }

    deinit {
        if isScoped { url.stopAccessingSecurityScopedResource() }
    }
}

/// What has to be put back when a text is written: the byte order mark and Windows line ends.
struct TextFormat {
    private static let mark = Data([0xEF, 0xBB, 0xBF])
    var hasMark = false
    var usesCRLF = false

    static func decode(_ data: Data) throws -> (String, TextFormat) {
        let hasMark = data.starts(with: mark)
        guard let raw = String(data: hasMark ? data.dropFirst(3) : data, encoding: .utf8) else {
            throw CocoaError(.fileReadInapplicableStringEncoding)
        }
        let usesCRLF = raw.contains("\r\n")
        let text = usesCRLF ? raw.replacingOccurrences(of: "\r\n", with: "\n") : raw
        return (text, TextFormat(hasMark: hasMark, usesCRLF: usesCRLF))
    }

    func encode(_ text: String) -> Data {
        let text = usesCRLF ? text.replacingOccurrences(of: "\n", with: "\r\n") : text
        return (hasMark ? Self.mark : Data()) + Data(text.utf8)
    }
}
