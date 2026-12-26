import PhotosUI
import SwiftUI

/// A Typst document: its source, its pages, or in a wide window both of them.
struct TypstScreen: View {
    let document: NoteDocument

    @Environment(Library.self) private var library
    @Environment(Appearance.self) private var appearance
    @Environment(Capture.self) private var capture
    @Environment(Desk.self) private var desk
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL

    /// The pages take the place of the source where there is room for one of them.
    @State private var showsPages = false
    @State private var outline: ParsedNote?
    @State private var isRenaming = false
    @State private var isMoving = false
    @State private var isPickingPhotos = false
    @State private var photos: [PhotosPickerItem] = []
    @State private var versions: Vault.Versions?
    @State private var showsHistory = false
    @State private var bannerHeight: CGFloat = 0
    /// The problem at the caret.
    @State private var problem: Int?

    private var editor: NoteEditor { document.editor }
    private var host: TypstHost { document.typst }
    private var state: EditorState { editor.state }
    private var view: Desk.TypstView { desk.isWide ? desk.typst : showsPages ? .pages : .source }

    var body: some View {
        asking
            .photosPicker(
                isPresented: $isPickingPhotos, selection: $photos, maxSelectionCount: 10, matching: .images)
            .onChange(of: photos) { insertPhotos() }
            .onChange(of: view, initial: true) { switched(from: $0, to: $1) }
            .onChange(of: state.edits) { if view != .source { host.typeset(editor.text, isBeingWritten: true) } }
            .onChange(of: document.revision) { typeset() }
            .onChange(of: document.path) { typeset() }
            .onChange(of: library.reloads) { if host.usesFiles { typeset() } }
            .onChange(of: desk.isWide) { was, _ in
                // The same thing stays on screen when the window gets narrow.
                if was { showsPages = desk.typst == .pages }
                outline = nil
            }
            .onChange(of: desk.noteAction) { perform() }
            .onAppear { connect() }
            .onDisappear {
                document.save()
                disconnect()
            }
    }

    // MARK: Layout

    private var page: some View {
        GeometryReader { geometry in
            let half = (geometry.size.width / 2).rounded()
            let isSplit = view == .split
            ZStack(alignment: .topLeading) {
                source
                    .frame(width: isSplit ? half : geometry.size.width)
                    .opacity(view == .pages ? 0 : 1)
                    .accessibilityHidden(view == .pages)
                pages
                    .frame(width: isSplit ? geometry.size.width - half : geometry.size.width)
                    .overlay(alignment: .leading) {
                        if isSplit { Rectangle().fill(theme.border.color).frame(width: 0.75).ignoresSafeArea() }
                    }
                    .offset(x: isSplit ? half : 0)
                    .opacity(view == .source ? 0 : 1)
                    .accessibilityHidden(view == .source)
            }
        }
        .background { theme.frameBg.color.ignoresSafeArea() }
        .safeAreaInset(edge: .top, spacing: 0) {
            VStack(spacing: 0) { NoteBanner(document: document) { versions = $0 } }
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { bannerHeight = $0 }
        }
    }

    private var source: some View {
        EditorView(editor: editor, theme: theme, textSize: appearance.textSize, topInset: bannerHeight)
            .ignoresSafeArea()
            .overlay { TopFade() }
            .overlay(alignment: .bottom) { undo }
            .overlay(alignment: .bottom) {
                if view == .source, state.isEditing, let problem, host.messages.indices.contains(problem) {
                    messageBar(problem).padding(.bottom, KeyboardBar.height + 8).transition(.opacity)
                }
            }
            .animation(.quick, value: problem)
    }

    private var pages: some View {
        ZStack {
            PagesScroll(host: host, theme: theme, isShown: view != .source, topInset: bannerHeight).ignoresSafeArea()
            if host.pages.isEmpty {
                if host.isReady { EmptyMessage("還沒有頁面", symbol: "doc.richtext") } else { ProgressView() }
            }
        }
        .overlay { TopFade() }
        .overlay(alignment: .bottom) {
            ZStack {
                if view != .source, let first = important { messageBar(first).padding(.bottom, 8).transition(.opacity) }
            }
            .animation(.quick, value: important == nil)
        }
    }

    private var undo: some View {
        ZStack(alignment: .bottom) {
            if view != .pages, !state.isEditing, !state.isFinding, !capture.isOpen, document.problem == nil {
                FloatingBar(maxWidth: 740) {
                    if state.canUndo || state.canRedo { UndoButtons(editor: editor).transition(.opacity) }
                } trailing: {
                }
                .transition(.opacity)
            }
        }
        .animation(.quick, value: state.isEditing)
        .ignoresSafeArea(.keyboard)
    }

    private func messageBar(_ first: Int) -> some View {
        MessageBar(messages: host.messages, first: first, line: line) { index in
            if let range = place(of: index) { go(to: range.location) }
        }
    }

    /// The message about the line that is being written, or else the first one; errors come before warnings.
    private var important: Int? {
        if let problem, host.messages.indices.contains(problem) { return problem }
        return host.messages.indices.first
    }

    private func place(of message: Int) -> NSRange? {
        // The text may have changed since.
        editor.problems.first { $0.message == message }?.range
    }

    private func line(of message: Int) -> Int? {
        place(of: message).map { range in
            (editor.text as NSString).substring(to: range.location).utf8.reduce(1) { $1 == 10 ? $0 + 1 : $0 }
        }
    }

    private var asking: some View {
        page
            .modifier(NoteInspector(
                document: document, isShown: desk.hasOutline, select: show, open: { library.open($0) }))
            .navigationTitle(document.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { toolbar }
            .sheet(item: $outline) { note in
                OutlineView(note: note, mentions: library.mentions(of: document.path)) { heading in
                    outline = nil
                    show(heading)
                } open: { path in
                    outline = nil
                    library.open(path)
                }
            }
            .sheet(item: $versions) { VersionsView(versions: $0, shown: document.path) }
            .sheet(isPresented: $showsHistory) { HistoryView(document: document, restore: restore) }
            .sheet(isPresented: $isMoving) { MoveSheet(items: [document.path]) }
            .alert("重新命名", isPresented: $isRenaming) {
                RenameFields(name: Vault.stem(of: document.path)) { library.rename(document.path, to: $0) }
            }
    }

    // MARK: Between source and pages

    private func connect() {
        editor.onOpenLink = { if let url = URL(string: $0) { openURL(url) } }
        editor.onPasteImages = { pictures in
            guard acceptsPhotos() else { return }
            Task { for picture in pictures { await insert(picture) } }
        }
        editor.textView.onPickPhoto = { if acceptsPhotos() { isPickingPhotos = true } }
        editor.onCaret = {
            let now = editor.problemAtCaret?.message
            if problem != now { problem = now }
            if view == .split, state.isEditing { host.show(editor.selection.location) }
        }
        host.onMessages = { messages, text in
            // Another run is on its way if the text is a different one by now.
            guard text == editor.text else { return }
            editor.show(problems: messages.enumerated().compactMap { index, message in
                message.range.map { Problem(message: index, range: $0, isError: message.error) }
            })
        }
        host.onTarget = follow
    }

    /// What was connected holds on to the document.
    private func disconnect() {
        editor.onOpenLink = { _ in }
        editor.onPasteImages = { _ in }
        editor.textView.onPickPhoto = {}
        editor.onCaret = {}
        host.onMessages = { _, _ in }
        host.onTarget = { _ in }
    }

    private func typeset() {
        if view != .source { host.typeset(editor.text) }
    }

    private func switched(from old: Desk.TypstView, to new: Desk.TypstView) {
        if new == .source {
            guard old == .pages, host.view.wasMoved else { return }
            return host.locate { editor.reveal($0) }
        }
        typeset()
        guard old == .source, old != new else { return }
        let place = editor.attention
        if place > 0 || !host.pages.isEmpty { host.show(place, always: true) }
    }

    private func follow(_ target: TypstTarget) {
        switch target {
        case .text(let at): go(to: at)
        case .file(let path, let at): if Vault.isNote(path) { library.open(path, at: at) }
        case .page(let spot): host.view.show(spot, always: true)
        case .url(let link):
            let scheme = URL(string: link)?.scheme?.lowercased()
            if let scheme, ["http", "https", "mailto", "tel"].contains(scheme), let url = URL(string: link) { openURL(url) }
        }
    }

    private func go(to location: Int) {
        if view == .pages { show(.source) }
        editor.write(at: location)
    }

    private func show(_ new: Desk.TypstView) {
        if new == .pages {
            editor.textView.findInteraction?.dismissFindNavigator()
        }
        if desk.isWide { desk.show(new) } else { withAnimation(.quick) { showsPages = new == .pages } }
        if new == .pages { editor.textView.resignFirstResponder() }
    }

    private func show(_ heading: ParsedNote.Heading) {
        if view != .pages { editor.scroll(to: heading.utf16Start) }
        if view != .source { host.show(heading.utf16Start, always: true) }
    }

    private func perform() {
        guard let action = desk.noteAction, library.document === document else { return }
        desk.noteAction = nil
        find(replacing: action == .replace)
    }

    private func find(replacing: Bool) {
        if view == .pages { show(.source) }
        editor.textView.findInteraction?.presentFindNavigator(showingReplace: replacing)
    }

    // MARK: Bars

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .principal) {
            Text(state.isEditing && !desk.isWide ? "" : document.name)
                .interfaceFont(15, bold: true, style: .subheadline)
                .foregroundStyle(theme.text.color)
                .lineLimit(1)
        }
        if state.isEditing, state.canUndo || state.canRedo {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button("復原", systemImage: "arrow.uturn.backward") { editor.textView.undoManager?.undo() }
                    .disabled(!state.canUndo)
                if state.canRedo {
                    Button("重做", systemImage: "arrow.uturn.forward") { editor.textView.undoManager?.redo() }
                }
            }
        }
        if desk.isWide {
            ToolbarItem(placement: .topBarTrailing) { views }
        } else {
            ToolbarItem(placement: .topBarTrailing) {
                Button(
                    showsPages ? "原始碼" : "頁面",
                    systemImage: showsPages ? "chevron.left.forwardslash.chevron.right" : "doc.richtext"
                ) { show(showsPages ? .source : .pages) }
                    .contentTransition(.symbolEffect(.replace))
            }
        }
        if desk.isWide || !state.isEditing {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if desk.isWide {
                    Button("大綱", systemImage: "list.bullet.indent") { desk.toggleOutline() }
                        .foregroundStyle(desk.hasOutline ? theme.accent.text.color : theme.ink)
                        .accessibilityAddTraits(desk.hasOutline ? .isSelected : [])
                }
                if document.isLocal {
                    Button("匯入", systemImage: "square.and.arrow.down") { library.addOpenFile() }
                }
                ShareMenu(path: document.path) { editor.text }
                Menu("更多", systemImage: "ellipsis") { menu }
            }
        }
        if state.isEditing {
            ToolbarItem(placement: .topBarTrailing) {
                DoneButton { editor.textView.resignFirstResponder() }
            }
        }
    }

    /// What is seen of the document.
    private var views: some View {
        Picker("顯示", selection: Binding { view } set: { show($0) }) {
            Image(systemName: "chevron.left.forwardslash.chevron.right").accessibilityLabel("原始碼")
                .tag(Desk.TypstView.source)
            Image(systemName: "rectangle.split.2x1").accessibilityLabel("並排").tag(Desk.TypstView.split)
            Image(systemName: "doc.richtext").accessibilityLabel("頁面").tag(Desk.TypstView.pages)
        }
        .pickerStyle(.segmented)
        .frame(width: 150)
    }

    @ViewBuilder private var menu: some View {
        Section {
            Button("尋找與取代", systemImage: "magnifyingglass") { find(replacing: true) }
            if !desk.isWide {
                Button("大綱", systemImage: "list.bullet.indent") { outline = DayleafCore.parse(typst: editor.text) }
            }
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

    // MARK: Pictures

    /// Photos go into the library, of which a file outside may use nothing.
    private func acceptsPhotos() -> Bool {
        if document.isLocal { library.notice = .init(text: "匯入這個檔案後才能加照片") }
        return !document.isLocal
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
            // From the top of the library, so that the document can be moved.
            editor.insertBlock("#image(\"/\(try await Photo.save(picture))\")\n¦")
        } catch {
            library.notice = .init(text: "無法儲存照片")
        }
    }
}
