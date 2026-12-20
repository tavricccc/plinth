import PhotosUI
import SwiftUI

/// One note: writing, reading, and what can be done with it.
struct NoteScreen: View {
    let document: NoteDocument

    @Environment(Library.self) private var library
    @Environment(Appearance.self) private var appearance
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL

    @State private var reading: ParsedNote?
    @State private var arranging = false
    @State private var outline: ParsedNote?
    @State private var isRenaming = false
    @State private var isPickingPhotos = false
    @State private var photos: [PhotosPickerItem] = []
    @State private var target: Int?

    private var editor: NoteEditor { document.editor }

    var body: some View {
        ZStack {
            EditorView(editor: editor, theme: theme, textSize: appearance.textSize)
                .ignoresSafeArea()
                .opacity(reading == nil ? 1 : 0)
                .accessibilityHidden(reading != nil)
            if let reading {
                ReadingView(
                    note: reading, folder: Vault.url(Vault.folder(of: document.path)),
                    target: $target, toggle: toggleTask
                )
                .environment(\.removePicture, { span in
                    editor.removeImage(span)
                    self.reading = readingNote
                })
            }
        }
        .background(theme.editorBg.color.ignoresSafeArea())
        .safeAreaInset(edge: .top, spacing: 0) {
            if let problem = document.problem {
                Text(problem)
                    .font(.subheadline)
                    .foregroundStyle(theme.error.color)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                    .background(theme.cardBg.color)
            }
        }
        .navigationTitle(document.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if document.isLocal {
                    Button("匯入") { library.addOpenFile() }
                }
                Button(reading == nil ? "閱讀" : "編輯", systemImage: reading == nil ? "book" : "pencil") {
                    toggleReading()
                }
                Menu("更多", systemImage: "ellipsis") { menu }
            }
        }
        .environment(\.openURL, OpenURLAction { follow($0.absoluteString); return .handled })
        .sheet(isPresented: $arranging, onDismiss: {
            if reading != nil { reading = readingNote }
        }) {
            BlockOrganizer(document: document)
        }
        .sheet(item: $outline) { note in
            OutlineView(note: note) { heading in
                outline = nil
                if reading == nil { editor.scroll(to: heading.utf16Start) } else { target = heading.utf16Start }
            }
        }
        .alert("重新命名", isPresented: $isRenaming) {
            RenameFields(name: Vault.stem(of: document.path)) { library.rename(document.path, to: $0) }
        }
        .photosPicker(
            isPresented: $isPickingPhotos, selection: $photos, maxSelectionCount: 10, matching: .images)
        .onChange(of: photos) { insertPhotos() }
        .onChange(of: document.revision) {
            if reading != nil { reading = readingNote }
        }
        .onAppear {
            editor.onOpenLink = { follow($0) }
            editor.onPasteImages = { images in if acceptsPhotos() { images.forEach(insert) } }
            editor.textView.onPickPhoto = { if acceptsPhotos() { isPickingPhotos = true } }
            editor.onSelection = { [weak editor] in
                guard let editor, editor.textView.isFirstResponder else { return }
                editor.textView.bar.update(
                    active: editor.activeKinds, undoManager: editor.textView.undoManager)
            }
        }
        .onDisappear { document.save() }
    }

    @ViewBuilder private var menu: some View {
        Button("排列區塊", systemImage: "arrow.up.arrow.down") {
            editor.textView.endEditing(true)
            arranging = true
        }
        Button("大綱", systemImage: "list.bullet.indent") { outline = PlinthCore.parse(editor.text) }
        if reading == nil {
            Button("在筆記中尋找", systemImage: "magnifyingglass") {
                editor.textView.findInteraction?.presentFindNavigator(showingReplace: false)
            }
        }
        ShareLink("分享", item: Vault.url(document.path))
        if !document.isLocal {
            Section {
                NoteActions(path: document.path) { isRenaming = true }
            }
        }
    }

    /// Photos are stored next to the note, which is not allowed outside of the app's own folder.
    private func acceptsPhotos() -> Bool {
        if document.isLocal { library.notice = .init(text: "匯入這個檔案後才能加照片") }
        return !document.isLocal
    }

    private var readingNote: ParsedNote {
        PlinthCore.parse(editor.text, images: editor.spans.filter { $0.kind == .image })
    }

    private func toggleReading() {
        if reading == nil {
            editor.textView.resignFirstResponder()
            reading = readingNote
        } else {
            reading = nil
        }
    }

    private func toggleTask(at location: Int) {
        editor.perform(.toggleTask, at: NSRange(location: location, length: 0))
        reading = readingNote
    }

    private func follow(_ link: String) {
        if let url = URL(string: link), let scheme = url.scheme, scheme != NoteLink.scheme {
            openURL(url)
        } else {
            library.follow(NoteLink.target(of: link), from: document.path)
        }
    }

    private func insertPhotos() {
        let items = photos
        guard !items.isEmpty else { return }
        photos = []
        Task {
            for item in items {
                if let data = try? await item.loadTransferable(type: Data.self),
                    let image = UIImage(data: data)
                {
                    insert(image)
                } else {
                    library.notice = .init(text: "無法讀取照片")
                }
            }
        }
    }

    private func insert(_ image: UIImage) {
        do {
            editor.insertBlock("![](\(try Photo.store(image, for: document.path)))")
        } catch {
            library.notice = .init(text: "無法儲存照片")
        }
    }
}

extension ParsedNote: Identifiable {
    var id: Int { headings.hashValue }
}

/// Text field and buttons of the rename dialogs.
struct RenameFields: View {
    @State var name: String
    let rename: (String) -> Void

    var body: some View {
        TextField("", text: $name)
        Button("重新命名") { rename(name) }
        Button("取消", role: .cancel) {}
    }
}

/// Actions that a note has in the list as well as when it is open.
struct NoteActions: View {
    let path: String
    let rename: () -> Void
    @Environment(Library.self) private var library

    var body: some View {
        let isPinned = library.pinned.contains(path)
        Button(isPinned ? "取消釘選" : "釘選", systemImage: isPinned ? "pin.slash" : "pin") {
            library.togglePin(path)
        }
        Button("重新命名", systemImage: "character.cursor.ibeam", action: rename)
        if !library.folders.isEmpty {
            Menu("移到", systemImage: "folder") {
                ForEach([""] + library.folders, id: \.self) { folder in
                    Button(folder.isEmpty ? "最上層" : folder) { library.move(path, to: folder) }
                        .disabled(folder == Vault.folder(of: path))
                }
            }
        }
        Button("刪除", systemImage: "trash", role: .destructive) { library.delete(path) }
    }
}

struct OutlineView: View {
    let note: ParsedNote
    let select: (ParsedNote.Heading) -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        NavigationStack {
            Group {
                if note.headings.isEmpty {
                    Text("還沒有標題").foregroundStyle(theme.textMuted.color)
                } else {
                    List(note.headings, id: \.utf16Start) { heading in
                        Button { select(heading) } label: {
                            Text(heading.text)
                                .fontWeight(heading.level == 1 ? .semibold : .regular)
                                .foregroundStyle(theme.text.color)
                                .padding(.leading, CGFloat(heading.level - 1) * 16)
                                .frame(maxWidth: .infinity, minHeight: 28, alignment: .leading)
                        }
                        .listRowBackground(Color.clear)
                        .listRowSeparatorTint(theme.border.color)
                    }
                    .listStyle(.plain)
                    .scrollContentBackground(.hidden)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(theme.editorBg.color)
            .navigationTitle("\(note.wordCount.formatted()) 字")
            .navigationBarTitleDisplayMode(.inline)
        }
        .presentationDetents([.medium, .large])
    }
}

/// Photos of a note, stored next to it the way the desktop app does.
enum Photo {
    /// Small enough to sync without a storage bucket.
    private static let longestSide: CGFloat = 2000
    private static let limit = 1_300_000

    /// Saves `image` and returns its path as seen from the note.
    @MainActor
    static func store(_ image: UIImage, for note: String) throws -> String {
        let scale = min(1, longestSide / max(image.size.width, image.size.height) / image.scale)
        let size = CGSize(
            width: image.size.width * image.scale * scale, height: image.size.height * image.scale * scale)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        let smaller = UIGraphicsImageRenderer(size: size, format: format).image { context in
            UIColor.white.setFill()
            context.fill(CGRect(origin: .zero, size: size))
            image.draw(in: CGRect(origin: .zero, size: size))
        }
        let data = [0.85, 0.7, 0.5, 0.3].lazy
            .compactMap { smaller.jpegData(compressionQuality: $0) }
            .first { $0.count <= limit }
        guard let data else { throw CocoaError(.fileWriteUnknown) }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyyMMdd-HHmmss"
        return try Vault.locked {
            let folder = Vault.join(Vault.folder(of: note), "assets")
            let path = Vault.freePath(formatter.string(from: .now), extension: "jpg", in: folder)
            try Vault.write(data, to: path)
            return "assets/\((path as NSString).lastPathComponent)".replacingOccurrences(of: " ", with: "%20")
        }
    }
}
