import PhotosUI
import QuickLook
import SwiftUI

/// Notes with the same name, to choose from.
private struct Namesakes: Identifiable {
    let paths: [String]
    var id: [String] { paths }
}

/// One note: writing, reading, and what can be done with it.
struct NoteScreen: View {
    let document: NoteDocument

    @Environment(Library.self) private var library
    @Environment(Appearance.self) private var appearance
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    @State private var reading: ParsedNote?
    @State private var outline: ParsedNote?
    @State private var isRenaming = false
    @State private var isMoving = false
    /// Choosing the note that the chosen blocks go to.
    @State private var isSending = false
    /// The notes that share the name of a tapped card.
    @State private var namesakes: Namesakes?
    @State private var isPickingPhotos = false
    @State private var photos: [PhotosPickerItem] = []
    @State private var target: Int?
    /// The versions of this note to choose from.
    @State private var versions: Vault.Versions?
    @State private var showsHistory = false
    @State private var showsProperties = false
    /// The text view does not know about what SwiftUI puts above it.
    @State private var bannerHeight: CGFloat = 0
    /// Picture on the whole screen.
    @State private var picture: URL?
    /// The name in the bar would only repeat the first line.
    @State private var repeatsName = true

    private var editor: NoteEditor { document.editor }
    private var state: EditorState { editor.state }
    private var isIdle: Bool { !state.isEditing && !state.isSelecting && !state.isFinding }

    private var title: String {
        if state.isSelecting { return state.selectedCount == 0 ? "選取區塊" : "已選 \(state.selectedCount) 項" }
        return repeatsName ? "" : document.name
    }

    /// Where new notes go; a file from outside has no place next to it.
    private var folder: String { document.isLocal ? "" : Vault.folder(of: document.path) }

    /// Set for the notes of the diary.
    private var day: Date? { Day.date(of: document.path) }
    /// What was jotted down is on screen instead of the diary.
    private var showsThoughts: Bool { day != nil && library.dayPart == .thoughts }
    /// The text view is not part of the hierarchy, so what it needs comes along.
    private var header: AnyView? {
        day.map { AnyView(DayHeader(day: $0).environment(library).environment(capture).environment(\.theme, theme)) }
    }

    /// The note as it is read leaves its YAML out.
    private var readingHeader: AnyView? {
        let fields = PlinthCore.properties(editor.text).fields
        guard !fields.isEmpty else { return header }
        return AnyView(
            VStack(spacing: 0) {
                header
                PropertySummary(fields: fields) { showsProperties = true }
            })
    }

    var body: some View {
        ZStack {
            EditorView(
                editor: editor, theme: theme, textSize: appearance.textSize,
                topInset: (day != nil ? WeekStrip.height + WeekStrip.gap : 0) + bannerHeight, header: header
            )
            .ignoresSafeArea()
            .opacity(reading == nil && !showsThoughts ? 1 : 0)
            .accessibilityHidden(reading != nil || showsThoughts)
            if let day, showsThoughts {
                ThoughtsView(day: day, header: header).transition(.opacity)
            } else if let reading {
                ReadingView(
                    note: reading, folder: Vault.url(Vault.folder(of: document.path)),
                    target: $target, header: readingHeader, toggle: toggleTask
                )
                .environment(\.removePicture, { span in
                    editor.removeImage(span)
                    self.reading = readingNote
                })
                .environment(\.keepPicture, document.isLocal ? nil : { span in
                    keep(span)
                    self.reading = readingNote
                })
                .transition(.opacity)
            }
        }
        .background { theme.frameBg.color.ignoresSafeArea() }
        .animation(.easeInOut(duration: 0.18), value: showsThoughts)
        .overlay(alignment: .bottom) { bar }
        .overlay(alignment: .bottom) { selectionBar }
        .safeAreaInset(edge: .top, spacing: 0) {
            if let day {
                WeekStrip(day: day).transition(reduceMotion ? .opacity : .move(edge: .top).combined(with: .opacity))
            }
        }
        .safeAreaInset(edge: .top, spacing: 0) {
            VStack(spacing: 0) { banner }
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { bannerHeight = $0 }
        }
        .navigationTitle(document.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { toolbar }
        .environment(\.openPicture, { picture = $0 })
        .quickLookPreview($picture)
        .environment(\.openURL, OpenURLAction { follow($0.absoluteString); return .handled })
        .sheet(item: $outline) { note in
            OutlineView(note: note, mentions: library.mentions(of: document.path)) { heading in
                outline = nil
                if reading == nil { editor.scroll(to: heading.utf16Start) } else { target = heading.utf16Start }
            } open: { path in
                outline = nil
                library.open(path)
            }
        }
        .sheet(isPresented: $isSending) {
            NotePicker(title: "移到哪則筆記", excluded: document.path, pick: send)
        }
        .sheet(item: $namesakes) { found in
            NotePicker(title: "選擇筆記", candidates: found.paths) { library.open($0.id) }
        }
        .sheet(item: $versions) { VersionsView(versions: $0, shown: document.path) }
        .sheet(isPresented: $showsProperties) {
            if reading != nil { reading = readingNote }
        } content: {
            PropertiesView(document: document)
        }
        .sheet(isPresented: $showsHistory) { HistoryView(document: document, restore: restore) }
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
        .onChange(of: library.notes.map(\.id)) { editor.embedsChanged() }
        .onChange(of: state.isEditing) { updateTitle() }
        .onChange(of: showsThoughts) {
            editor.textView.resignFirstResponder()
            editor.blocks.endSelection()
        }
        .onChange(of: document.path) { updateTitle() }
        .onAppear {
            updateTitle()
            editor.onOpenLink = { follow($0) }
            editor.embed = { embed($0) }
            editor.embedsChanged()
            editor.onPasteImages = { images in if acceptsPhotos() { images.forEach(insert) } }
            editor.onNotice = { text, undo in library.notice = .init(text: text, undo: undo) }
            editor.suggestions.notes = { library.notes.filter { $0.id != document.path && !$0.isPage } }
            editor.suggestions.link = { Links.markdown(to: $0, in: library.notes.map(\.id)) }
            editor.suggestions.create = { name in
                library.makeNote("# \(name)\n", named: name, in: folder)?.path
            }
            editor.textView.onOpenPicture = { picture = $0 }
            editor.textView.onKeepPicture = document.isLocal ? nil : { keep($0) }
            editor.textView.onPickPhoto = { if acceptsPhotos() { isPickingPhotos = true } }
        }
        .onDisappear { document.save() }
    }

    private func updateTitle() {
        guard !state.isEditing else { return }
        // A note without a name of its own gets that of its first line when it is closed.
        repeatsName = day != nil || document.isBlank || Vault.isUntitled(document.path)
            || document.suggestedName == Vault.stem(of: document.path)
    }

    // MARK: Bars

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .principal) {
            Text(title)
                .font(.interface(15, bold: true, style: .subheadline))
                .foregroundStyle(theme.text.color)
                .lineLimit(1)
                .contentTransition(.numericText())
        }
        if state.isSelecting {
            if !state.isFormattingFromKeyboard {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("全選") { editor.blocks.toggleAll() }
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                DoneButton { editor.blocks.endSelection() }
            }
        } else if state.isEditing {
            if state.canUndo || state.canRedo {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button("復原", systemImage: "arrow.uturn.backward") { editor.textView.undoManager?.undo() }
                        .disabled(!state.canUndo)
                    if state.canRedo {
                        Button("重做", systemImage: "arrow.uturn.forward") { editor.textView.undoManager?.redo() }
                    }
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                DoneButton { editor.textView.resignFirstResponder() }
            }
        } else {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if let day { DayPickerButton(day: day) }
                if !showsThoughts {
                    if document.isLocal {
                        Button("匯入", systemImage: "square.and.arrow.down") { library.addOpenFile() }
                    }
                    if reading == nil {
                        ShareMenu(path: document.path) { editor.text }
                    } else {
                        Button("編輯", systemImage: "pencil") { toggleReading() }
                    }
                    Menu("更多", systemImage: "ellipsis") { menu }
                }
            }
        }
    }

    /// Undo and the button to add something, while nothing else is going on.
    private var bar: some View {
        ZStack(alignment: .bottom) {
            if isIdle, !capture.isOpen, document.problem == nil, showsThoughts || reading == nil {
                FloatingBar(maxWidth: 740) {
                    if !showsThoughts, state.canUndo || state.canRedo { history.transition(.opacity) }
                } trailing: {
                    if let day, showsThoughts {
                        Button { capture.openThought(for: day) } label: { InsertLabel() }
                            .buttonStyle(PressStyle(scale: 0.92))
                            .accessibilityLabel("新增")
                    } else {
                        insertMenu
                    }
                }
                .transition(.opacity)
            }
        }
        .animation(.quick, value: isIdle)
        .animation(.quick, value: capture.isOpen)
        .ignoresSafeArea(.keyboard)
    }

    private var history: some View {
        HStack(spacing: 0) {
            historyButton("復原", "arrow.uturn.backward", isOn: state.canUndo) { editor.textView.undoManager?.undo() }
            historyButton("重做", "arrow.uturn.forward", isOn: state.canRedo) { editor.textView.undoManager?.redo() }
        }
        .padding(4)
        .floating(theme, radius: InsertLabel.side / 2)
    }

    private func historyButton(
        _ title: String, _ symbol: String, isOn: Bool, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 17, weight: .medium))
                .foregroundStyle(isOn ? theme.ink : theme.textDim.color)
                .frame(width: 48, height: InsertLabel.side - 8)
                .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.92))
        .disabled(!isOn)
        .accessibilityLabel(title)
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
            InsertLabel()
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
            editor.textView.becomeFirstResponder()
            editor.insertBlock(block.template, atEnd: true)
        }
    }

    /// What there is to know about the note, above its sheet.
    @ViewBuilder private var banner: some View {
        if let problem = document.problem {
            Text(problem)
                .font(.interface(13, bold: true, style: .footnote))
                .foregroundStyle(.white)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 10)
                .background(theme.error.color, in: .rect(cornerRadius: 14))
                .padding(.horizontal, 12)
                .padding(.bottom, 6)
        } else if let found = library.versions(of: document.path), !state.isEditing {
            HStack {
                Label("這則筆記有兩個版本", systemImage: "doc.on.doc")
                    .foregroundStyle(theme.text.color)
                Spacer()
                Button("選擇") {
                    if document.save() { versions = found }
                }
                .fontWeight(.semibold)
                .foregroundStyle(theme.ink)
                .frame(minWidth: 44, minHeight: 44)
            }
            .font(.interface(15, style: .subheadline))
            .padding(.horizontal, 16)
            .background(theme.popupBg.color, in: .rect(cornerRadius: 14))
            .padding(.horizontal, 12)
            .padding(.bottom, 6)
        }
    }

    @ViewBuilder private var selectionBar: some View {
        if state.isSelecting {
            ZStack(alignment: .bottom) {
                if state.showsFormat {
                    FormatPanel(state: state) { editor.blocks.format($0) } close: { editor.blocks.endFormatting() }
                        .transition(barTransition)
                } else {
                    blockActions.transition(barTransition)
                }
            }
            .padding(.horizontal, 10)
            .padding(.bottom, 4)
            .frame(maxWidth: 520)
            .transition(barTransition)
        }
    }

    private var barTransition: AnyTransition {
        reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity)
    }

    /// What can be done with the chosen blocks.
    private var blockActions: some View {
        HStack(spacing: 7) {
            Button { editor.blocks.toggleFormat() } label: { ActionLabel(title: "格式") { LetterSymbol() } }
                .buttonStyle(PressStyle(scale: 0.94))
            // Links and pictures need a place in the library.
            if !document.isLocal {
                ActionTile(title: "變成筆記", symbol: "doc.badge.plus", action: extract)
                ActionTile(title: "移到筆記", symbol: "arrow.turn.up.right") { isSending = true }
            }
            Menu {
                Button("拷貝", systemImage: "doc.on.doc") { editor.blocks.copySelection() }
                Button("剪下", systemImage: "scissors") { editor.blocks.cutSelection() }
                Button("製作副本", systemImage: "plus.square.on.square") { editor.blocks.duplicateSelection() }
            } label: {
                ActionLabel(title: "更多", symbol: "ellipsis")
            }
            ActionTile(title: "刪除", symbol: "trash", isDestructive: true) { editor.blocks.deleteSelection() }
        }
        .disabled(state.selectedCount == 0)
        .padding(9)
        .floating(theme, radius: 24)
    }

    @ViewBuilder private var menu: some View {
        Section {
            if reading == nil {
                Button("選取區塊", systemImage: "checkmark.circle") { editor.blocks.beginSelection() }
                Button("尋找與取代", systemImage: "magnifyingglass") {
                    editor.textView.findInteraction?.presentFindNavigator(showingReplace: true)
                }
                Button("閱讀", systemImage: "book") { toggleReading() }
            } else {
                ShareMenu(path: document.path) { editor.text }
            }
        }
        Section {
            Button("大綱", systemImage: "list.bullet.indent") { outline = PlinthCore.parse(editor.text) }
            Button("屬性", systemImage: "tag") { showsProperties = true }
            if !document.isLocal {
                Button("版本紀錄", systemImage: "clock.arrow.circlepath") {
                    if document.save() { showsHistory = true }
                }
            }
        }
        if !document.isLocal {
            Section {
                NoteActions(path: document.path, rename: { isRenaming = true }, move: { isMoving = true })
            }
        }
    }

    private func restore(_ text: String) {
        guard document.restore(text) else { return library.notice = .init(text: "無法還原這個版本") }
        library.notice = .init(text: "已還原") { editor.textView.undoManager?.undo() }
    }

    /// The chosen blocks become a note of their own, with a link to it where they were.
    private func extract() {
        guard let text = editor.blocks.selectedText,
            let made = library.makeNote(text, in: folder)
        else { return }
        editor.blocks.take(
            leaving: Links.markdown(to: made.path, in: library.notes.map(\.id)),
            notice: "已放進「\(Vault.displayName(of: made.path))」", undo: made.undo)
    }

    private func send(to note: Note) {
        guard let text = editor.blocks.selectedText,
            let undo = library.append(
                Links.adjusted(text, from: Vault.folder(of: document.path), to: note.folder), to: note.id)
        else { return }
        editor.blocks.take(notice: "已移到「\(note.name)」", undo: undo)
    }

    /// Photos are stored next to the note, which is not allowed outside of the app's own folder.
    private func acceptsPhotos() -> Bool {
        if document.isLocal { library.notice = .init(text: "匯入這個檔案後才能加照片") }
        return !document.isLocal
    }

    private var readingNote: ParsedNote {
        var note = PlinthCore.parse(editor.text, images: editor.spans.filter { $0.kind == .image })
        // The YAML is the first block; its properties are shown instead.
        if !PlinthCore.properties(editor.text).fields.isEmpty, case .code = note.blocks.first {
            note.blocks.removeFirst()
        }
        return note
    }

    private func toggleReading() {
        if reading == nil {
            editor.textView.findInteraction?.dismissFindNavigator()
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

    private func embed(_ target: String) -> NoteEmbed {
        Links.embed(target, in: Vault.folder(of: document.path), of: library.notes.map(\.id))
    }

    private func follow(_ link: String) {
        if let target = NoteLink.embed(of: link) {
            switch embed(target) {
            case .found(let path): library.open(path)
            case .missing: library.notice = .init(text: "找不到「\(Links.name(of: target))」")
            case .ambiguous(let paths): namesakes = Namesakes(paths: paths)
            }
            return
        }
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

    /// Saves the picture on the web at `span` in the vault, and links to that.
    private func keep(_ span: Span) {
        guard let file = editor.imageLink(span).flatMap(RemotePicture.file) else { return }
        do {
            editor.relinkImage(span, to: try Photo.keep(file, for: document.path))
            library.notice = .init(text: "已存入筆記庫")
        } catch {
            library.notice = .init(text: "無法儲存圖片")
        }
    }
}

extension ParsedNote: Identifiable {
    var id: Int { headings.hashValue }
}

/// Headings of a note, and the notes that link to it.
struct OutlineView: View {
    let note: ParsedNote
    let mentions: [Note]
    let select: (ParsedNote.Heading) -> Void
    let open: (String) -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        NavigationStack {
            Group {
                if note.headings.isEmpty, mentions.isEmpty {
                    EmptyMessage("還沒有標題", symbol: "list.bullet.indent")
                } else {
                    List {
                        Section {
                            ForEach(note.headings, id: \.utf16Start) { heading in
                                Button { select(heading) } label: {
                                    Text(heading.text)
                                        .fontWeight(heading.level == 1 ? .semibold : .regular)
                                        .foregroundStyle(theme.text.color)
                                        .padding(.leading, CGFloat(heading.level - 1) * 16)
                                        .frame(maxWidth: .infinity, minHeight: 28, alignment: .leading)
                                }
                            }
                        } footer: {
                            Text("\(note.wordCount.formatted()) 字").font(.interface(12, style: .footnote))
                        }
                        .listRowBackground(theme.popupBg.color)
                        .listRowSeparatorTint(theme.border.color)
                        if !mentions.isEmpty {
                            Section("連到這裡的筆記") {
                                ForEach(mentions) { note in
                                    Button { open(note.id) } label: { NoteRow(note: note, showsFolder: true) }
                                        .accessibilityLabel(note.name)
                                }
                            }
                            .listRowBackground(theme.popupBg.color)
                            .listRowSeparatorTint(theme.border.color)
                        }
                    }
                    .contentMargins(.top, 8, for: .scrollContent)
                    .softTopEdge()
                    .font(.interface(15, style: .subheadline))
                    .scrollContentBackground(.hidden)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(theme.frameBg.color)
            .navigationTitle("大綱")
            .navigationBarTitleDisplayMode(.inline)
        }
        .presentationDetents([.medium, .large])
    }
}

/// Pictures of the notes, all in one folder that the desktop app uses as well.
enum Photo {
    static let folder = "assets"
    /// Small enough to sync without a storage bucket.
    private static let longestSide: CGFloat = 2000
    private static let limit = 1_300_000

    /// Saves `image` and returns the link to it in the note.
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
            let path = Vault.freePath(formatter.string(from: .now), extension: "jpg", in: folder)
            try Vault.write(data, to: path)
            return Links.picture(path, from: Vault.folder(of: note))
        }
    }

    /// Copies the picture at `file`, which is not in the vault, and returns the link to it in the note.
    @MainActor
    static func keep(_ file: URL, for note: String) throws -> String {
        let data = try Data(contentsOf: file)
        guard data.count <= limit else {
            guard let image = UIImage(data: data) else { throw CocoaError(.fileReadCorruptFile) }
            return try store(image, for: note)
        }
        return try Vault.locked {
            let name = file.deletingPathExtension().lastPathComponent
            let path = Vault.freePath(name, extension: file.pathExtension, in: folder)
            try Vault.write(data, to: path)
            return Links.picture(path, from: Vault.folder(of: note))
        }
    }
}
