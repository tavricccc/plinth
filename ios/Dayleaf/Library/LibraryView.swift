import SwiftUI
import UniformTypeIdentifiers

/// The first screen of 筆記 or one folder: folders on top, and the notes right here as cards.
struct LibraryView: View {
    /// `nil` is the first screen.
    let folder: String?
    /// Links cards to the screens that grow out of them.
    var zoom: Namespace.ID?

    @Environment(Library.self) private var library
    @Environment(SyncService.self) private var sync
    @Environment(Bars.self) private var bars
    @Environment(Desk.self) private var desk
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// Chosen notes and folders; `nil` while nothing is being chosen.
    @State private var selection: Set<String>?
    @State private var dialogs = ItemDialogs()
    @State private var dropTarget: String?
    @State private var isPickingFiles = false
    @State private var importsFiles = false
    @AppStorage("listMode") private var listMode = false

    private var isRoot: Bool { folder == nil }
    private var isSelecting: Bool { selection != nil }
    private var all: [Note] { library.notes(below: folder).filter(\.isOwn) }

    /// Those of the diary have nothing to show here, unless other notes were put there.
    private var folders: [String] {
        library.folders(in: folder).filter { path in
            !Day.Part.allCases.contains { $0.folder == path } || library.notes(below: path).contains(where: \.isOwn)
        }
    }

    /// Notes of the cards: those right here, pinned ones first.
    private var notes: [Note] {
        let here = all.filter { $0.folder == folder ?? "" }
        return here.filter { library.pinned.contains($0.id) } + here.filter { !library.pinned.contains($0.id) }
    }

    private var title: String {
        if let selection { return selection.isEmpty ? "選取項目" : "已選 \(selection.count) 項" }
        return folder.map { ($0 as NSString).lastPathComponent } ?? Library.Tab.notes.title
    }

    var body: some View {
        VStack(spacing: 0) {
            if isRoot { head }
            content.scrollContentBackground(.hidden)
        }
            .background { theme.editorBg.color.ignoresSafeArea() }
            .overlay { emptyState }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .navigationBarBackButtonHidden(isSelecting)
            .toolbar { toolbar }
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if isSelecting { selectionBar } else { Color.clear.frame(height: desk.isWide ? 12 : TabBar.height) }
            }
            .onChange(of: isSelecting) { withAnimation(.glide) { library.isChoosing = isSelecting } }
            .fileImporter(
                isPresented: $isPickingFiles, allowedContentTypes: Self.fileTypes,
                allowsMultipleSelection: importsFiles
            ) { result in
                guard let urls = try? result.get(), let first = urls.first else { return }
                if importsFiles { library.add(urls) } else { library.open(file: first) }
            }
            .itemDialogs($dialogs) { withAnimation(.glide) { selection = nil } }
            .sensoryFeedback(.selection, trigger: selection)
            .sensoryFeedback(.impact(weight: .light), trigger: dropTarget) { $1 != nil }
    }

    @ViewBuilder private var content: some View {
        if listMode {
            rows.transition(.opacity)
        } else {
            cards.transition(.opacity)
        }
    }

    // MARK: Cards

    private var appearing: AnyTransition {
        reduceMotion ? .opacity : .scale(scale: 0.86).combined(with: .opacity)
    }

    private var cards: some View {
        let columns = [
            GridItem(.adaptive(minimum: desk.isWide ? 210 : 150, maximum: desk.isWide ? 300 : 260), spacing: 12)
        ]
        let (folders, notes) = (folders, notes)
        return ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                syncProblem
                if !folders.isEmpty { chips(folders) }
                LazyVGrid(columns: columns, spacing: 12) {
                    ForEach(notes) { noteCard($0).transition(appearing) }
                }
                if isRoot, library.isLoaded, !library.localFiles.isEmpty { localFiles }
            }
            .padding(.horizontal, PageMetrics.padding)
            .padding(.top, 8)
            .padding(.bottom, 24)
            .animation(.glide, value: folders)
            .animation(.glide, value: notes.map(\.id))
            .animation(.glide, value: library.pinned)
            .animation(.quick, value: isSelecting)
        }
        .modifier(SoftTopEdge(isOn: !isRoot))
        .refreshes(isRoot) { await refresh() }
    }

    private func chips(_ folders: [String]) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) { ForEach(folders, id: \.self) { folderChip($0).transition(appearing) } }
                .padding(.horizontal, PageMetrics.padding)
        }
        .padding(.horizontal, -PageMetrics.padding)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("folders")
    }

    private func folderChip(_ path: String) -> some View {
        let count = library.notes(below: path).count(where: \.isOwn)
        let name = (path as NSString).lastPathComponent
        return Button { tap(path) { library.folder = path } } label: {
            FolderChip(
                name: name, symbol: library.icon(of: path).symbol, count: count,
                isChosen: selection?.contains(path), isTarget: dropTarget == path)
        }
        .buttonStyle(PressStyle())
        .lifts(.row)
        .contentShape(.contextMenuPreview, Leaf.row)
        .contextMenu {
            if !isSelecting { FolderActions(path: path, dialogs: $dialogs) { selectButton(path) } }
        }
        .dropDestination(for: String.self) { items, _ in
            library.take(items, into: path)
        } isTargeted: { isTargeted in
            if isTargeted { dropTarget = path } else if dropTarget == path { dropTarget = nil }
        }
        .accessibilityLabel(name)
        .accessibilityHint("資料夾，\(count) 篇筆記")
        .accessibilityAddTraits(selection?.contains(path) == true ? .isSelected : [])
    }

    private func noteCard(_ note: Note) -> some View {
        let isPinned = library.pinned.contains(note.id)
        return Button { tap(note.id) { library.open(note.id) } } label: {
            NoteCard(note: note, isPinned: isPinned, isChosen: selection?.contains(note.id), zoom: zoom)
        }
        .buttonStyle(PressStyle())
        .lifts()
        .contentShape(.contextMenuPreview, Leaf.card)
        .contextMenu { if !isSelecting { noteActions(note) } }
        .draggable(note.id) {
            NoteCard(note: note).frame(width: 170).environment(\.theme, theme)
        }
        .accessibilityLabel(note.name)
        .accessibilityAddTraits(selection?.contains(note.id) == true ? .isSelected : [])
    }

    private var localFiles: some View {
        VStack(alignment: .leading, spacing: 10) {
            header("未同步的檔案").padding(.leading, 4)
            VStack(spacing: 0) {
                ForEach(library.localFiles) { file in
                    Button { library.open(file.id) } label: {
                        LocalFileRow(file: file)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 16)
                            .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .contextMenu { fileActions(file) }
                    .accessibilityLabel(file.name)
                    if file != library.localFiles.last { Divider().padding(.leading, 16) }
                }
            }
            .padding(.vertical, 4)
            .background(theme.panel, in: Leaf.card)
        }
    }

    // MARK: List

    private var rows: some View {
        List {
            if !folders.isEmpty {
                Section { ForEach(folders, id: \.self) { folderRow($0) } }
                    .listRowBackground(theme.panel)
            }
            if isRoot, library.isLoaded, !library.localFiles.isEmpty {
                Section {
                    ForEach(library.localFiles) { file in
                        Button { library.open(file.id) } label: { LocalFileRow(file: file) }
                            .contextMenu { fileActions(file) }
                            .swipeActions(edge: .trailing) {
                                Button("移除", systemImage: "minus.circle") { library.forget(file) }
                                    .tint(Color(uiColor: .systemGray))
                            }
                            .swipeActions(edge: .leading) {
                                Button("匯入", systemImage: "square.and.arrow.down") { library.add(file) }
                                    .tint(Color(uiColor: .darkGray))
                            }
                            .accessibilityLabel(file.name)
                    }
                } header: {
                    header("未同步的檔案")
                }
                .listRowBackground(theme.panel)
            }
            ForEach(NoteGroup.groups(of: all, pinned: library.pinned)) { group in
                Section {
                    ForEach(group.notes) { row($0) }
                } header: {
                    header(group.title)
                }
                .listRowBackground(theme.panel)
            }
        }
        .modifier(SoftTopEdge(isOn: !isRoot))
        .listStyle(.insetGrouped)
        .listSectionSpacing(14)
        .contentMargins(.top, 4, for: .scrollContent)
        .refreshes(isRoot) { await refresh() }
    }

    private func folderRow(_ path: String) -> some View {
        let count = library.notes(below: path).count(where: \.isOwn)
        return Button { tap(path) { library.folder = path } } label: {
            HStack(spacing: 14) {
                if let selection { SelectionDot(isOn: selection.contains(path)).transition(.scale) }
                FolderLabel(
                    name: (path as NSString).lastPathComponent, symbol: library.icon(of: path).symbol,
                    color: theme.textMuted.color, count: count)
            }
        }
        .contextMenu {
            if !isSelecting { FolderActions(path: path, dialogs: $dialogs) { selectButton(path) } }
        }
        .swipeActions {
            Button("刪除", systemImage: "trash", role: .destructive) { library.delete(notes: [], folders: [path]) }
        }
        .accessibilityLabel((path as NSString).lastPathComponent)
    }

    private func row(_ note: Note) -> some View {
        let isPinned = library.pinned.contains(note.id)
        return Button { tap(note.id) { library.open(note.id) } } label: {
            HStack(spacing: 14) {
                if let selection { SelectionDot(isOn: selection.contains(note.id)).transition(.scale) }
                NoteRow(note: note, showsFolder: isRoot)
            }
        }
        .swipeActions(edge: .trailing) {
            Button("刪除", systemImage: "trash", role: .destructive) { library.delete(note.id) }
        }
        .swipeActions(edge: .leading) {
            Button(isPinned ? "取消釘選" : "釘選", systemImage: isPinned ? "pin.slash" : "pin") {
                library.togglePin(note.id)
            }
            .tint(Color(uiColor: .darkGray))
        }
        .contextMenu { if !isSelecting { noteActions(note) } }
        .accessibilityLabel(note.name)
    }

    private func header(_ title: String) -> some View {
        Text(title).interfaceFont(12, bold: true, style: .caption).foregroundStyle(theme.textMuted.color).textCase(nil)
    }

    // MARK: Actions

    private func tap(_ item: String, open: () -> Void) {
        guard let chosen = selection else { return open() }
        withAnimation(.quick) { selection = chosen.symmetricDifference([item]) }
    }

    @ViewBuilder private func noteActions(_ note: Note) -> some View {
        NoteActions(path: note.id, rename: { dialogs.renaming = note.id }, move: { dialogs.moving = [note.id] })
        Section {
            ShareMenu(path: note.id) { Vault.text(of: note.id) }
            selectButton(note.id)
        }
    }

    @ViewBuilder private func fileActions(_ file: LocalFile) -> some View {
        Button("匯入", systemImage: "square.and.arrow.down") { library.add(file) }
        Button("從列表移除", systemImage: "minus.circle") { library.forget(file) }
    }

    private func selectButton(_ item: String) -> some View {
        Button("選取", systemImage: "checkmark.circle") { withAnimation(.glide) { selection = [item] } }
    }

    private func refresh() async {
        await library.reload()
        await sync.sync()
    }

    private var everything: Set<String> { Set(folders + (listMode ? all : notes).map(\.id)) }

    private func toggleAll() {
        withAnimation(.quick) { selection = selection == everything ? [] : everything }
    }

    // MARK: Bars

    /// The head of the first screen, which has no bar of the system.
    private var head: some View {
        ScreenHead(title) {
            if isSelecting {
                Button(action: toggleAll) {
                    Text(selection == everything ? "取消全選" : "全選")
                        .interfaceFont(15, style: .subheadline).foregroundStyle(theme.text.color)
                        .frame(minWidth: 44, minHeight: 44)
                        .contentShape(.rect)
                }
                .padding(.trailing, 10)
                LeafDoneButton { withAnimation(.glide) { selection = nil } }.padding(.trailing, 6)
            } else {
                if !desk.hasSidebar { HeadButton("搜尋", "magnifyingglass") { library.search() } }
                HeadButton("新增筆記", "plus") { capture.open(.note) }
                Menu { menu } label: { HeadLabel(symbol: "ellipsis") }.accessibilityLabel("更多")
            }
        }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        if let selection {
            ToolbarItem(placement: .topBarLeading) {
                BarButton(selection == everything ? "取消全選" : "全選", action: toggleAll)
            }
            ToolbarItem(placement: .topBarTrailing) {
                DoneButton { withAnimation(.glide) { self.selection = nil } }
            }
        } else {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if !desk.hasSidebar { Button("搜尋", systemImage: "magnifyingglass") { library.search() } }
                Button("新增筆記", systemImage: "plus") { capture.open(.note) }
                Menu("更多", systemImage: "ellipsis") { menu }
            }
        }
    }

    @ViewBuilder private var menu: some View {
        Section {
            Picker("顯示方式", selection: $listMode.animation(.glide)) {
                Label("卡片", systemImage: "square.grid.2x2").tag(false)
                Label("列表", systemImage: "list.bullet").tag(true)
            }
            .pickerStyle(.inline)
            .labelsHidden()
        }
        Section {
            Button("選取", systemImage: "checkmark.circle") { withAnimation(.glide) { selection = [] } }
            Button("新增資料夾", systemImage: "folder.badge.plus") { dialogs.naming = folder ?? "" }
        }
        if isRoot {
            Section {
                Button("打開檔案", systemImage: "doc") { pickFiles(importing: false) }
                Button("匯入檔案", systemImage: "square.and.arrow.down") { pickFiles(importing: true) }
            }
            Section { Button("最近刪除", systemImage: "trash") { desk.sheet = .trash } }
        } else {
            Button("匯入檔案", systemImage: "square.and.arrow.down") { pickFiles(importing: true) }
        }
    }

    @ViewBuilder private var selectionBar: some View {
        if let selection {
            HStack(spacing: 8) {
                ActionTile(title: "移到", symbol: "arrow.turn.up.right") { dialogs.moving = Array(selection) }
                ActionTile(title: "釘選", symbol: "pin") {
                    let chosen = notesIn(selection)
                    let pins = !chosen.allSatisfy(library.pinned.contains)
                    for path in chosen where library.pinned.contains(path) != pins { library.togglePin(path) }
                    withAnimation(.glide) { self.selection = nil }
                }
                .disabled(notesIn(selection).isEmpty)
                ActionTile(title: "刪除", symbol: "trash", isDestructive: true) {
                    library.delete(
                        notes: notesIn(selection), folders: library.folders.filter(selection.contains))
                    withAnimation(.glide) { self.selection = nil }
                }
            }
            .disabled(selection.isEmpty)
            .padding(8)
            .floating(theme, .card)
            .padding(.horizontal, 16)
            .padding(.bottom, 4)
            .frame(maxWidth: 480)
            .measured(as: .choice, in: bars)
            .frame(maxWidth: .infinity)
            .padding(.top, 34)
            .fadesOutBelow(theme)
            .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
        }
    }

    private func notesIn(_ items: Set<String>) -> [String] { library.notes.map(\.id).filter(items.contains) }

    @ViewBuilder private var syncProblem: some View {
        if isRoot, case .failed = sync.state {
            Button { desk.sheet = .settings } label: {
                Label("無法同步", systemImage: "exclamationmark.icloud.fill")
                    .interfaceFont(13, bold: true, style: .footnote)
                    .foregroundStyle(theme.error.color)
                    .frame(maxWidth: .infinity, minHeight: 44)
                    .background(theme.error.color.opacity(0.12), in: Leaf.row)
            }
            .buttonStyle(PressStyle())
        }
    }

    private static let fileTypes = [UTType("net.daringfireball.markdown"), UTType(filenameExtension: Vault.typst), .plainText, .html].compactMap { $0 }

    private func pickFiles(importing: Bool) {
        importsFiles = importing
        isPickingFiles = true
    }

    @ViewBuilder private var emptyState: some View {
        if library.isLoaded, folders.isEmpty, all.isEmpty, !isRoot || library.localFiles.isEmpty {
            VStack(spacing: 18) {
                EmptyMessage("這裡還沒有筆記")
                Button("新增筆記") { library.create(in: folder) }.buttonStyle(MainButtonStyle())
                if isRoot, sync.state == .off {
                    Button("連接同步伺服器") { desk.sheet = .settings }.frame(minHeight: 44)
                }
            }
        }
    }
}

/// Below a bar of the system; there is none under a `ScreenHead`.
private struct SoftTopEdge: ViewModifier {
    let isOn: Bool

    func body(content: Content) -> some View {
        if isOn { content.softTopEdge() } else { content }
    }
}

private extension View {
    /// Pulling down refreshes; only where `isOn`, because a folder closes that way.
    @ViewBuilder
    func refreshes(_ isOn: Bool, _ action: @escaping @Sendable () async -> Void) -> some View {
        if isOn { refreshable(action: action) } else { self }
    }
}
