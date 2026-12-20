import UIKit

/// One open note: its text view, and the file behind it.
@MainActor
@Observable
final class NoteDocument {
    private(set) var path: String
    /// Set when the file cannot be read or written; shown instead of failing silently.
    private(set) var problem: String?
    /// The file was deleted while the note was open and unchanged here.
    private(set) var isGone = false

    @ObservationIgnored let editor: NoteEditor
    /// Called after every successful save.
    @ObservationIgnored var onSave: () -> Void = {}

    /// Text of the file as last read or written: the common ancestor when the file changes.
    @ObservationIgnored private var saved = ""
    @ObservationIgnored private var format = TextFormat()
    @ObservationIgnored private var isReadable = false
    @ObservationIgnored private var pendingSave: Task<Void, Never>?

    init(path: String) {
        self.path = path
        editor = NoteEditor()
        editor.folder = Vault.url(Vault.folder(of: path))
        do {
            let (text, format) = try TextFormat.decode(Data(contentsOf: Vault.url(path)))
            (saved, self.format) = (text, format)
            isReadable = true
            editor.load(text)
        } catch {
            problem = "無法讀取這個檔案"
            editor.textView.isEditable = false
        }
        editor.onChange = { [weak self] in self?.scheduleSave() }
    }

    var name: String { Vault.displayName(of: path) }
    var isDirty: Bool { isReadable && editor.text != saved }

    /// Whether nothing was written yet, apart from the heading mark a new note starts with.
    var isBlank: Bool {
        isReadable
            && editor.text.trimmingCharacters(in: .whitespacesAndNewlines.union(["#"])).isEmpty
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
        guard editor.textView.markedTextRange == nil, Vault.lock.try() else {
            scheduleSave(after: .milliseconds(200))
            return
        }
        defer { Vault.lock.unlock() }
        store()
    }

    /// Writes unsaved text now.
    func save() {
        pendingSave?.cancel()
        Vault.locked { store() }
    }

    /// Takes over changes that were made to the file by a sync or in another app.
    func reload() {
        guard isReadable else { return }
        Vault.locked {
            guard let data = try? Data(contentsOf: Vault.url(path)) else {
                if isDirty { store() } else { isGone = true }
                return
            }
            guard let (text, format) = try? TextFormat.decode(data), text != saved else { return }
            if isDirty {
                store()
            } else {
                (saved, self.format) = (text, format)
                editor.update(to: text)
            }
        }
    }

    /// Caller holds `Vault.lock`.
    private func store() {
        guard isDirty else { return }
        do {
            let ours = editor.text
            var merged = ours
            if let data = try? Data(contentsOf: Vault.url(path)),
                let (theirs, _) = try? TextFormat.decode(data), theirs != saved, theirs != ours
            {
                if let clean = PlinthCore.merge(base: saved, ours: ours, theirs: theirs) {
                    merged = clean
                } else {
                    try Vault.write(data, to: Vault.conflictPath(for: path))
                }
            }
            try Vault.write(format.encode(merged), to: path)
            saved = merged
            problem = nil
            editor.update(to: merged)
            onSave()
        } catch {
            problem = "無法儲存，修改還留在畫面上"
        }
    }

    /// Follows the file to a new place.
    func moved(to path: String) {
        self.path = path
        editor.folder = Vault.url(Vault.folder(of: path))
    }

    /// First line as a file name, for notes the user has not named.
    var suggestedName: String? {
        let parsed = PlinthCore.parse(String(editor.text.prefix(2000)))
        return parsed.blocks.lazy.map(\.plainText)
            .compactMap { $0.split(whereSeparator: \.isNewline).first }
            .compactMap { Vault.fileName(from: String($0)) }
            .first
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
