import PhotosUI
import SwiftUI

/// One note: writing, reading, and what can be done with it.
struct NoteScreen: View {
    let document: NoteDocument

    @Environment(Library.self) private var library
    @Environment(Appearance.self) private var appearance
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    @State private var reading: ParsedNote?
    @State private var outline: ParsedNote?
    @State private var isRenaming = false
    @State private var isMoving = false
    @State private var isPickingPhotos = false
    @State private var photos: [PhotosPickerItem] = []
    @State private var target: Int?
    /// The formatting panel above the bar of the chosen blocks.
    @State private var showsFormat = false
    /// The name in the bar would only repeat the first line.
    @State private var repeatsName = true

    private var editor: NoteEditor { document.editor }
    private var state: EditorState { editor.state }
    private var isIdle: Bool { !state.isEditing && !state.isSelecting }

    private var title: String {
        if state.isSelecting { return state.selectedCount == 0 ? "選取區塊" : "已選 \(state.selectedCount) 項" }
        return repeatsName ? "" : document.name
    }

    private var tint: Color? {
        let folder = Vault.folder(of: document.path)
        return document.isLocal || folder.isEmpty ? nil : library.color(of: folder).color
    }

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
                .transition(.opacity)
            }
        }
        .background { Backdrop(tint: tint) }
        .overlay(alignment: .bottom) { selectionBar }
        .safeAreaInset(edge: .top, spacing: 0) {
            if let problem = document.problem {
                Text(problem)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.white)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                    .background(theme.error.color, in: .rect(cornerRadius: 14))
                    .padding(.horizontal, 12)
                    .padding(.bottom, 6)
            }
        }
        .navigationTitle(document.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { toolbar }
        .toolbar { insertBar }
        .environment(\.openURL, OpenURLAction { follow($0.absoluteString); return .handled })
        .sheet(item: $outline) { note in
            OutlineView(note: note) { heading in
                outline = nil
                if reading == nil { editor.scroll(to: heading.utf16Start) } else { target = heading.utf16Start }
            }
        }
        .sheet(isPresented: $isMoving) { MoveSheet(items: [document.path]) }
        .alert("重新命名", isPresented: $isRenaming) {
            RenameFields(name: Vault.stem(of: document.path)) { library.rename(document.path, to: $0) }
        }
        .photosPicker(
            isPresented: $isPickingPhotos, selection: $photos, maxSelectionCount: 10, matching: .images)
        .onChange(of: photos) { insertPhotos() }
        .onChange(of: document.revision) {
            if reading != nil { reading = readingNote }
        }
        .onChange(of: state.isEditing) { updateTitle() }
        .onChange(of: document.path) { updateTitle() }
        .onChange(of: state.isSelecting) { if !state.isSelecting { showsFormat = false } }
        .onAppear {
            updateTitle()
            editor.onOpenLink = { follow($0) }
            editor.onPasteImages = { images in if acceptsPhotos() { images.forEach(insert) } }
            editor.onNotice = { text, undo in library.notice = .init(text: text, undo: undo) }
            editor.textView.onPickPhoto = { if acceptsPhotos() { isPickingPhotos = true } }
        }
        .onDisappear { document.save() }
    }

    private func updateTitle() {
        guard !state.isEditing else { return }
        repeatsName = document.isBlank || document.suggestedName == Vault.stem(of: document.path)
    }

    // MARK: Bars

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .principal) {
            Text(title)
                .font(.headline)
                .foregroundStyle(theme.text.color)
                .lineLimit(1)
                .contentTransition(.numericText())
        }
        if state.isSelecting {
            ToolbarItem(placement: .topBarTrailing) {
                Button("全選") { editor.blocks.toggleAll() }
            }
            ToolbarItem(placement: .topBarTrailing) {
                DoneButton { editor.blocks.endSelection() }
            }
        } else if state.isEditing {
            ToolbarItem(placement: .topBarTrailing) {
                DoneButton { editor.textView.resignFirstResponder() }
            }
        } else {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if document.isLocal {
                    Button("匯入") { library.addOpenFile() }
                }
                Button(reading == nil ? "閱讀" : "編輯", systemImage: reading == nil ? "book" : "pencil") {
                    toggleReading()
                }
                .contentTransition(.symbolEffect(.replace))
                Menu("更多", systemImage: "ellipsis") { menu }
            }
        }
    }

    /// Undo and the button to add something, while nothing else is going on.
    @ToolbarContentBuilder private var insertBar: some ToolbarContent {
        if isIdle, reading == nil, document.problem == nil {
            ToolbarItemGroup(placement: .bottomBar) {
                Button("復原", systemImage: "arrow.uturn.backward") { editor.textView.undoManager?.undo() }
                    .disabled(!state.canUndo)
                Button("重做", systemImage: "arrow.uturn.forward") { editor.textView.undoManager?.redo() }
                    .disabled(!state.canRedo)
            }
            flexibleSpace
            if #available(iOS 26.0, *) {
                // Menus do not get the filled glass of buttons, so this one brings its own.
                ToolbarItem(placement: .bottomBar) { insertMenu }.sharedBackgroundVisibility(.hidden)
            } else {
                ToolbarItem(placement: .bottomBar) { insertMenu }
            }
        }
    }

    @ToolbarContentBuilder private var flexibleSpace: some ToolbarContent {
        if #available(iOS 26.0, *) {
            ToolbarSpacer(.flexible, placement: .bottomBar)
        } else {
            ToolbarItem(placement: .bottomBar) { Spacer() }
        }
    }

    private var insertMenu: some View {
        Menu {
            ForEach(Insertion.groups, id: \.self) { group in
                Section {
                    ForEach(group, id: \.self) { block in
                        Button(block.title, systemImage: block.symbol) { append(block) }
                    }
                }
            }
        } label: {
            Image(systemName: "plus")
                .font(.system(size: 20, weight: .semibold))
                .foregroundStyle(theme.onInk)
                .frame(width: 46, height: 46)
                .background(theme.ink, in: .circle)
                .shadow(color: .black.opacity(0.18), radius: 10, y: 5)
                .contentShape(.circle)
        }
        .accessibilityLabel("新增")
    }

    private func append(_ block: Insertion) {
        if block == .photo {
            guard acceptsPhotos() else { return }
            let end = NSRange(location: editor.text.utf16.count, length: 0)
            editor.textView.selectedRange = end
            isPickingPhotos = true
        } else {
            editor.insertBlock(block.template, atEnd: true)
            editor.textView.becomeFirstResponder()
        }
    }

    @ViewBuilder private var selectionBar: some View {
        if state.isSelecting {
            VStack(spacing: 10) {
                if showsFormat {
                    FormatPanel(state: state, showsInline: false) { editor.blocks.format($0) }
                        .transition(
                            reduceMotion ? .opacity : .scale(scale: 0.92, anchor: .bottom).combined(with: .opacity))
                }
                HStack(spacing: 7) {
                    ActionTile(title: "樣式", symbol: "textformat", color: .purple, isOn: showsFormat) {
                        withAnimation(.glide) { showsFormat.toggle() }
                    }
                    ActionTile(title: "拷貝", symbol: "doc.on.doc.fill", color: .blue) { editor.blocks.copySelection() }
                    ActionTile(title: "剪下", symbol: "scissors", color: .orange) { editor.blocks.cutSelection() }
                    ActionTile(title: "重複", symbol: "plus.square.fill.on.square.fill", color: .green) {
                        editor.blocks.duplicateSelection()
                    }
                    ActionTile(title: "刪除", symbol: "trash.fill", color: .red) { editor.blocks.deleteSelection() }
                }
            }
            .disabled(state.selectedCount == 0)
            .padding(9)
            .floating(theme, radius: 24)
            .padding(.horizontal, 12)
            .padding(.bottom, 4)
            .frame(maxWidth: 520)
            .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
        }
    }

    @ViewBuilder private var menu: some View {
        Section {
            if reading == nil {
                Button("選取區塊", systemImage: "checkmark.circle") { editor.blocks.beginSelection() }
            }
            Button("大綱", systemImage: "list.bullet.indent") { outline = PlinthCore.parse(editor.text) }
            if reading == nil {
                Button("在筆記中尋找", systemImage: "magnifyingglass") {
                    editor.textView.findInteraction?.presentFindNavigator(showingReplace: false)
                }
            }
            ShareLink("分享", item: Vault.url(document.path))
        }
        if !document.isLocal {
            Section {
                NoteActions(path: document.path, rename: { isRenaming = true }, move: { isMoving = true })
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
            let note = readingNote
            withAnimation(.easeInOut(duration: 0.22)) { reading = note }
        } else {
            withAnimation(.easeInOut(duration: 0.22)) { reading = nil }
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
            editor.insertBlock("![](\(try Photo.store(image, for: document.path)))\n\n¦")
        } catch {
            library.notice = .init(text: "無法儲存照片")
        }
    }
}

extension ParsedNote: Identifiable {
    var id: Int { headings.hashValue }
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
                        .listRowBackground(theme.popupBg.color)
                        .listRowSeparatorTint(theme.border.color)
                    }
                    .scrollContentBackground(.hidden)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(theme.frameBg.color)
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
