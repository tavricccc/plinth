import PhotosUI
import SwiftUI

/// Notes with the same name, to choose from.
private struct Namesakes: Identifiable {
    let paths: [String]
    var id: [String] { paths }
}

/// One note: writing, reading, and what can be done with it.
struct NoteScreen: View {
    let document: NoteDocument
    /// Set where this is the diary on the first screen of 今天, which goes from day to day.
    var day: Date?

    @Environment(Library.self) private var library
    @Environment(Appearance.self) private var appearance
    @Environment(Capture.self) private var capture
    @Environment(Bars.self) private var bars
    @Environment(Desk.self) private var desk
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL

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
    @State private var headHeight: CGFloat = 0
    @State private var width: CGFloat = 0
    /// Picture on the whole screen.
    @State private var picture: URL?
    /// The name in the bar would only repeat the first line.
    @State private var repeatsName = true

    /// From here on there is room for the tasks and thoughts of a day beside its diary.
    private static let roomBeside: CGFloat = 700

    private var editor: NoteEditor { document.editor }
    private var state: EditorState { editor.state }
    private var isIdle: Bool { !state.isEditing && !state.isSelecting && !state.isFinding }

    private var title: String {
        if state.isSelecting { return state.selectedCount == 0 ? "選取區塊" : "已選 \(state.selectedCount) 項" }
        return repeatsName ? "" : document.name
    }

    /// Where new notes go; a file from outside has no place next to it.
    private var folder: String { document.isLocal ? "" : Vault.folder(of: document.path) }

    private var isBeside: Bool { day != nil && width >= Self.roomBeside }
    /// The entry line floats over the end of the text.
    private var hasEntryLine: Bool { day != nil && !isBeside && isIdle && !capture.isOpen }
    /// A day has a file once something is written.
    private var hasFile: Bool { day == nil || library.notes.contains { $0.id == document.path } }

    private var hint: String? {
        day.map { Day.isSame($0, .now) ? "今天過得怎麼樣？" : "這天還沒寫日記" }
    }

    /// The tasks and thoughts of the day, below its diary. The text view is not part of the hierarchy,
    /// so what they need comes along.
    private var footer: AnyView? {
        guard let day, !isBeside else { return nil }
        return AnyView(
            DayPanel(day: day)
                .padding(.vertical, 8)
                .background(theme.panel, in: Leaf.panel)
                .environment(library).environment(capture).environment(appearance).environment(\.theme, theme)
                .environment(\.openURL, OpenURLAction { follow($0.absoluteString); return .handled }))
    }

    private var bottomInset: CGFloat {
        guard day != nil else { return PageMetrics.bottom }
        return hasEntryLine ? bars[.entry] + 8 : 40
    }

    /// The note as it is read leaves its YAML out.
    private var readingHeader: AnyView? {
        let fields = DayleafCore.properties(editor.text).fields
        guard !fields.isEmpty else { return nil }
        return AnyView(PropertySummary(fields: fields) { showsProperties = true })
    }

    var body: some View {
        asking
            .photosPicker(
                isPresented: $isPickingPhotos, selection: $photos, maxSelectionCount: 10, matching: .images)
            .onChange(of: photos) { insertPhotos() }
            .onChange(of: bars[state.showsFormat ? .format : .blocks], initial: true) { editor.blocks.barHeight = $1 }
            .onChange(of: document.revision) {
                if reading != nil { reading = readingNote }
            }
            .onChange(of: library.notes.map(\.id)) { editor.embedsChanged() }
            .onChange(of: state.isEditing) { updateTitle() }
            .onChange(of: desk.noteAction) { perform() }
            .onChange(of: desk.isWide) { outline = nil }
            .onChange(of: document.id) {
                // Another day in the same place.
                (reading, outline, versions, target) = (nil, nil, nil, nil)
                updateTitle()
                connect()
            }
            .onChange(of: document.path) { updateTitle() }
            .onAppear {
                updateTitle()
                connect()
            }
            .onDisappear { document.save() }
    }

    /// The note with what stands above it, and beside it if there is room.
    private var page: some View {
        HStack(spacing: 0) {
            paper
            if let day, isBeside { DaySide(day: day).frame(width: max(300, width * 0.4)) }
        }
        .safeAreaInset(edge: .top, spacing: 0) {
            VStack(spacing: 0) {
                if let day {
                    head(of: day)
                    WeekStrip(day: day, isWide: isBeside)
                }
                NoteBanner(document: document) { versions = $0 }
            }
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { headHeight = $0 }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }

    private var paper: some View {
        ZStack {
            EditorView(
                editor: editor, theme: theme, textSize: appearance.textSize, topInset: headHeight,
                bottomInset: bottomInset, hint: hint, footer: footer, sharesKeyboard: hasEntryLine && capture.isTyping
            )
            .id(document.id)
            .ignoresSafeArea()
            .opacity(reading == nil ? 1 : 0)
            .accessibilityHidden(reading != nil)
            if reading == nil, day == nil { TopFade() }
            if let reading {
                ReadingView(
                    note: reading, folder: Vault.url(Vault.folder(of: document.path)),
                    target: $target, header: readingHeader, footer: footer, bottomInset: bottomInset, toggle: toggleTask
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
        .background { theme.editorBg.color.ignoresSafeArea() }
        .overlay(alignment: .bottom) { if day == nil { bar } }
        .overlay(alignment: .bottom) {
            ZStack {
                if let day, hasEntryLine { EntryDock(day: day).transition(.opacity) }
            }
            .animation(.quick, value: hasEntryLine)
        }
        .overlay(alignment: .bottom) {
            BlockBar(editor: editor, linksNotes: !document.isLocal, extract: extract) { isSending = true }
        }
    }

    /// The page with its bars, and the sheets that they open.
    private var asking: some View {
        page
            .modifier(NoteInspector(
                document: document, isShown: desk.hasOutline && day == nil, select: show, open: { library.open($0) }))
            .navigationTitle(document.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { toolbar }
            .environment(\.openPicture, { picture = $0 })
            .showsPicture($picture)
            .environment(\.openURL, OpenURLAction { follow($0.absoluteString); return .handled })
            .sheet(item: $outline) { note in
                OutlineView(note: note, mentions: library.mentions(of: document.path)) { heading in
                    outline = nil
                    show(heading)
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
    }

    /// What happens in the text reaches beyond it.
    private func connect() {
        editor.onOpenLink = { follow($0) }
        editor.embed = { embed($0) }
        editor.embedsChanged()
        editor.onPasteImages = { pictures in
            guard acceptsPhotos() else { return }
            Task { for picture in pictures { await insert(picture) } }
        }
        editor.onNotice = { text, undo in library.notice = .init(text: text, undo: undo) }
        editor.suggestions.notes = { library.notes.filter { $0.id != document.path && $0.isMarkdown } }
        editor.suggestions.link = { Links.markdown(to: $0, in: library.notes.map(\.id)) }
        editor.suggestions.create = { name in
            library.makeNote("# \(name)\n", named: name, in: folder)?.path
        }
        editor.textView.onOpenPicture = { picture = $0 }
        editor.textView.onKeepPicture = document.isLocal ? nil : { keep($0) }
        editor.textView.onPickPhoto = { if acceptsPhotos() { isPickingPhotos = true } }
    }

    private func updateTitle() {
        guard !state.isEditing else { return }
        // A note without a name of its own gets that of its first line when it is closed.
        repeatsName = day != nil || document.isBlank || Vault.isUntitled(document.path)
            || document.suggestedName == Vault.stem(of: document.path)
    }

    private func show(_ heading: ParsedNote.Heading) {
        if reading == nil { editor.scroll(to: heading.utf16Start) } else { target = heading.utf16Start }
    }

    /// Does what a shortcut asked for. Other notes may be below this one.
    private func perform() {
        guard let action = desk.noteAction, library.current === document else { return }
        desk.noteAction = nil
        if reading != nil { toggleReading() }
        editor.textView.findInteraction?.presentFindNavigator(showingReplace: action == .replace)
    }

    // MARK: Bars

    /// The head of a day, which has no bar of the system.
    private func head(of day: Date) -> some View {
        ScreenHead {
            if state.isSelecting { HeadTitle(name: title) } else { DayTitle(day: day) }
        } buttons: {
            if state.isSelecting {
                if !state.isFormattingFromKeyboard {
                    Button { editor.blocks.toggleAll() } label: {
                        Text("全選").interfaceFont(15, style: .subheadline).foregroundStyle(theme.text.color)
                            .frame(minWidth: 44, minHeight: 44)
                            .contentShape(.rect)
                    }
                    .padding(.trailing, 10)
                }
                LeafDoneButton { editor.blocks.endSelection() }.padding(.trailing, 6)
            } else if state.isEditing {
                if state.canUndo { HeadButton("復原", "arrow.uturn.backward") { editor.textView.undoManager?.undo() } }
                if state.canRedo { HeadButton("重做", "arrow.uturn.forward") { editor.textView.undoManager?.redo() } }
                LeafDoneButton { editor.textView.resignFirstResponder() }.padding(.horizontal, 6)
            } else {
                if reading != nil {
                    HeadButton("編輯", "pencil") { toggleReading() }
                } else if state.canUndo {
                    HeadButton("復原", "arrow.uturn.backward") { editor.textView.undoManager?.undo() }
                }
                PlaceButtons()
                if hasFile {
                    Menu { menu } label: { HeadLabel(symbol: "ellipsis") }.accessibilityLabel("更多")
                }
            }
        }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .principal) {
            Text(title)
                .interfaceFont(15, bold: true, style: .subheadline)
                .foregroundStyle(theme.text.color)
                .lineLimit(1)
                .contentTransition(.numericText())
        }
        if state.isSelecting {
            if !state.isFormattingFromKeyboard {
                ToolbarItem(placement: .topBarTrailing) {
                    BarButton("全選") { editor.blocks.toggleAll() }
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
            // There is room for these, and with a keyboard on the desk one is always writing.
            if desk.isWide {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    outlineButton
                    ShareMenu(path: document.path) { editor.text }
                    Menu("更多", systemImage: "ellipsis") { menu }
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                DoneButton { editor.textView.resignFirstResponder() }
            }
        } else {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if desk.isWide { outlineButton }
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

    private var outlineButton: some View {
        Button("大綱", systemImage: "list.bullet.indent") { desk.toggleOutline() }
            .foregroundStyle(desk.hasOutline ? theme.accent.text.color : theme.ink)
            .accessibilityAddTraits(desk.hasOutline ? .isSelected : [])
    }

    /// Undo and the button to add something, while nothing else is going on.
    private var bar: some View {
        ZStack(alignment: .bottom) {
            if isIdle, !capture.isOpen, document.problem == nil, reading == nil {
                FloatingBar(maxWidth: PageMetrics.widest) {
                    if state.canUndo || state.canRedo { UndoButtons(editor: editor).transition(.opacity) }
                } trailing: {
                    Menu { insertions } label: { InsertLabel() }.accessibilityLabel("新增")
                }
                .transition(.opacity)
            }
        }
        .animation(.quick, value: isIdle)
        .animation(.quick, value: capture.isOpen)
        .ignoresSafeArea(.keyboard)
    }

    private var insertions: some View {
        ForEach(Insertion.groups, id: \.self) { group in
            Section {
                ForEach(group, id: \.self) { block in
                    Button(block.title, systemImage: block.symbol) { append(block) }
                }
            }
        }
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

    @ViewBuilder private var menu: some View {
        Section {
            if reading == nil {
                Button("選取區塊", systemImage: "checkmark.circle") { editor.blocks.beginSelection() }
                Button("尋找與取代", systemImage: "magnifyingglass") {
                    editor.textView.findInteraction?.presentFindNavigator(showingReplace: true)
                }
                Button("閱讀", systemImage: "book") { toggleReading() }
                if day != nil { Menu("新增", systemImage: "plus") { insertions } }
            }
            if reading != nil || day != nil { ShareMenu(path: document.path) { editor.text } }
        }
        Section {
            if !desk.isWide || day != nil {
                Button("大綱", systemImage: "list.bullet.indent") { outline = DayleafCore.parse(editor.text) }
            }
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
        var note = DayleafCore.parse(editor.text, images: editor.spans.filter { $0.kind == .image })
        // The YAML is the first block; its properties are shown instead.
        if !DayleafCore.properties(editor.text).fields.isEmpty, case .code = note.blocks.first {
            note.blocks.removeFirst()
        }
        return note
    }

    private func toggleReading() {
        if reading == nil {
            editor.textView.findInteraction?.dismissFindNavigator()
            editor.textView.resignFirstResponder()
            let note = readingNote
            withAnimation(.quick) { reading = note }
        } else {
            withAnimation(.quick) { reading = nil }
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
                if let data = try? await item.loadTransferable(type: Data.self) {
                    await insert(data)
                } else {
                    library.notice = .init(text: "無法讀取照片")
                }
            }
        }
    }

    private func insert(_ picture: Data) async {
        do {
            editor.insertBlock("![](\(try await Photo.store(picture, for: document.path)))\n\n¦")
        } catch {
            library.notice = .init(text: "無法儲存照片")
        }
    }

    /// Saves the picture on the web at `span` in the vault, and links to that.
    private func keep(_ span: Span) {
        guard let link = editor.imageLink(span), let file = RemotePicture.file(link) else { return }
        Task {
            do {
                let name = file.deletingPathExtension().lastPathComponent
                let kept = try await Photo.store(Data(contentsOf: file), named: name, for: document.path)
                // The text may have changed in the meantime.
                guard editor.imageLink(span) == link else { return }
                editor.relinkImage(span, to: kept)
                library.notice = .init(text: "已存入筆記庫")
            } catch {
                library.notice = .init(text: "無法儲存圖片")
            }
        }
    }
}
