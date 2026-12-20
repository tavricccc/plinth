import SwiftUI
import UniformTypeIdentifiers

/// The home screen or one folder: its folders and notes.
struct LibraryView: View {
    /// `nil` is the home screen.
    let folder: String?
    /// Links cards to the screens that grow out of them.
    var zoom: Namespace.ID?

    @Environment(Library.self) private var library
    @Environment(SyncService.self) private var sync
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    @State private var query = ""
    @State private var results: [Note]?
    /// Chosen notes and folders; `nil` while nothing is being chosen.
    @State private var selection: Set<String>?
    @State private var renaming: String?
    @State private var moving: [String]?
    /// Where a new folder is being named.
    @State private var naming: String?
    @State private var dropTarget: String?
    @State private var sheet: Sheet?
    @State private var isPickingFiles = false
    @State private var importsFiles = false
    @AppStorage("listMode") private var listMode = false

    private enum Sheet: Identifiable {
        case settings, trash
        var id: Self { self }
    }

    private var isHome: Bool { folder == nil }
    private var folders: [String] { library.folders(in: folder) }
    private var isSelecting: Bool { selection != nil }

    /// Notes of the cards: those right here, pinned ones first.
    private var notes: [Note] {
        let here = library.notes.filter { $0.folder == folder ?? "" }
        return here.filter { library.pinned.contains($0.id) } + here.filter { !library.pinned.contains($0.id) }
    }

    private var title: String {
        if let selection { return selection.isEmpty ? "選取項目" : "已選 \(selection.count) 項" }
        return folder.map { ($0 as NSString).lastPathComponent } ?? "主頁"
    }

    var body: some View {
        content
            .scrollContentBackground(.hidden)
            .background { Backdrop(tint: folder.map { library.color(of: $0).color }) }
            .overlay { emptyState }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(isSelecting ? .inline : .large)
            .navigationBarBackButtonHidden(isSelecting)
            .searchable(text: $query, prompt: "搜尋")
            .task(id: query) { await search() }
            .onChange(of: library.notes) { Task { await search() } }
            .toolbar { toolbar }
            .toolbar(isSelecting ? .hidden : .automatic, for: .bottomBar)
            .modifier(BottomBar(isHidden: isSelecting) { library.create(in: folder) })
            .safeAreaInset(edge: .bottom) { selectionBar }
            .fileImporter(
                isPresented: $isPickingFiles, allowedContentTypes: Self.fileTypes,
                allowsMultipleSelection: importsFiles
            ) { result in
                guard let urls = try? result.get(), let first = urls.first else { return }
                if importsFiles { library.add(urls) } else { library.open(file: first) }
            }
            .sheet(item: $sheet) { sheet in
                switch sheet {
                case .settings: SettingsView()
                case .trash: TrashView()
                }
            }
            .sheet(isPresented: Binding { moving != nil } set: { if !$0 { moving = nil } }) {
                MoveSheet(items: moving ?? []) { withAnimation(.glide) { selection = nil } }
            }
            .alert("重新命名", isPresented: Binding { renaming != nil } set: { if !$0 { renaming = nil } }) {
                if let renaming {
                    let isFolder = library.folders.contains(renaming)
                    RenameFields(
                        name: isFolder ? (renaming as NSString).lastPathComponent : Vault.stem(of: renaming)
                    ) { name in
                        if isFolder {
                            library.renameFolder(renaming, to: name)
                        } else {
                            library.rename(renaming, to: name)
                        }
                    }
                }
            }
            .alert("新增資料夾", isPresented: Binding { naming != nil } set: { if !$0 { naming = nil } }) {
                NewFolderFields { [naming] in library.createFolder($0, in: naming) }
            }
            .sensoryFeedback(.selection, trigger: selection)
            .sensoryFeedback(.impact(weight: .light), trigger: dropTarget) { $1 != nil }
    }

    @ViewBuilder private var content: some View {
        if listMode || results != nil {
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
        let columns = [GridItem(.adaptive(minimum: 148, maximum: 220), spacing: 16)]
        return ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                syncProblem
                if !folders.isEmpty {
                    LazyVGrid(columns: columns, spacing: 20) {
                        ForEach(folders, id: \.self) { folderCard($0).transition(appearing) }
                    }
                }
                LazyVGrid(columns: columns, spacing: 16) {
                    ForEach(notes) { noteCard($0).transition(appearing) }
                }
                if isHome, !library.localFiles.isEmpty { localFiles }
            }
            .padding(.horizontal, 18)
            .padding(.top, 14)
            .padding(.bottom, 24)
            .animation(.glide, value: folders)
            .animation(.glide, value: notes.map(\.id))
            .animation(.glide, value: library.pinned)
            .animation(.quick, value: isSelecting)
        }
        .refreshes(isHome) { await refresh() }
    }

    private func folderCard(_ path: String) -> some View {
        let contents = library.notes(below: path)
        let name = (path as NSString).lastPathComponent
        return Button { tap(path) { library.folder = path } } label: { Text(name) }
            .buttonStyle(FolderButtonStyle { isPressed in
                FolderCard(
                    name: name, notes: Array(contents.prefix(3)), count: contents.count,
                    color: library.color(of: path), isOpen: isPressed && !isSelecting,
                    isTarget: dropTarget == path, path: path, zoom: zoom)
            })
            .modifier(Selectable(isOn: selection?.contains(path), inset: 34))
            .contextMenu { if !isSelecting { folderActions(path) } }
            .dropDestination(for: String.self) { items, _ in
                drop(items, into: path)
            } isTargeted: { isTargeted in
                if isTargeted { dropTarget = path } else if dropTarget == path { dropTarget = nil }
            }
            .accessibilityLabel(name)
            .accessibilityHint("資料夾，\(contents.count) 篇筆記")
    }

    private func noteCard(_ note: Note) -> some View {
        Button { tap(note.id) { library.open(note.id) } } label: {
            NoteCard(note: note, isPinned: library.pinned.contains(note.id))
                .zoomSource(note.id, in: zoom)
                .paperShadow(theme)
        }
        .buttonStyle(PressStyle())
        .modifier(Selectable(isOn: selection?.contains(note.id)))
        .contentShape(.contextMenuPreview, .rect(cornerRadius: 18))
        .contextMenu { if !isSelecting { noteActions(note) } }
        .modifier(DraggableNote(note: note))
        .accessibilityLabel(note.name)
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
            .paper(theme)
        }
    }

    // MARK: List

    private var rows: some View {
        List {
            if let results {
                Section { ForEach(results) { row($0) } }.listRowBackground(theme.popupBg.color)
            } else {
                if !folders.isEmpty {
                    Section { ForEach(folders, id: \.self) { folderRow($0) } }
                        .listRowBackground(theme.popupBg.color)
                }
                if isHome, !library.localFiles.isEmpty {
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
                                        .tint(.blue)
                                }
                                .accessibilityLabel(file.name)
                        }
                    } header: {
                        header("未同步的檔案")
                    }
                    .listRowBackground(theme.popupBg.color)
                }
                ForEach(NoteGroup.groups(of: library.notes(below: folder), pinned: library.pinned)) { group in
                    Section {
                        ForEach(group.notes) { row($0) }
                    } header: {
                        header(group.title)
                    }
                    .listRowBackground(theme.popupBg.color)
                }
            }
        }
        .listStyle(.insetGrouped)
        .listSectionSpacing(14)
        .refreshes(isHome) { await refresh() }
    }

    private func folderRow(_ path: String) -> some View {
        let count = library.notes(below: path).count
        return Button { tap(path) { library.folder = path } } label: {
            HStack(spacing: 14) {
                if let selection { SelectionDot(isOn: selection.contains(path)).transition(.scale) }
                Image(systemName: "folder.fill")
                    .font(.system(size: 21))
                    .foregroundStyle(library.color(of: path).color)
                Text((path as NSString).lastPathComponent)
                    .font(.interface(17, bold: true)).foregroundStyle(theme.text.color).lineLimit(1)
                Spacer()
                Text(count.formatted()).foregroundStyle(theme.textMuted.color)
                Image(systemName: "chevron.right")
                    .font(.footnote.weight(.semibold)).foregroundStyle(theme.textDim.color)
            }
            .frame(minHeight: 36)
        }
        .contextMenu { if !isSelecting { folderActions(path) } }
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
                NoteRow(note: note, showsFolder: isHome)
            }
        }
        .swipeActions(edge: .trailing) {
            Button("刪除", systemImage: "trash", role: .destructive) { library.delete(note.id) }
        }
        .swipeActions(edge: .leading) {
            Button(isPinned ? "取消釘選" : "釘選", systemImage: isPinned ? "pin.slash" : "pin") {
                library.togglePin(note.id)
            }
            .tint(.orange)
        }
        .contextMenu { if !isSelecting { noteActions(note) } }
        .accessibilityLabel(note.name)
    }

    private func header(_ title: String) -> some View {
        Text(title).font(.footnote.weight(.semibold)).foregroundStyle(theme.textMuted.color).textCase(nil)
    }

    // MARK: Actions

    private func tap(_ item: String, open: () -> Void) {
        guard let chosen = selection else { return open() }
        withAnimation(.quick) { selection = chosen.symmetricDifference([item]) }
    }

    @ViewBuilder private func noteActions(_ note: Note) -> some View {
        NoteActions(path: note.id, rename: { renaming = note.id }, move: { moving = [note.id] })
        Section {
            ShareLink("分享", item: Vault.url(note.id))
            selectButton(note.id)
        }
    }

    @ViewBuilder private func folderActions(_ path: String) -> some View {
        Section {
            Picker("顏色", selection: Binding {
                library.color(of: path)
            } set: { color in
                withAnimation(.quick) { library.setColor(color, of: path) }
            }) {
                ForEach(FolderColor.allCases) { color in
                    Label(color.name, systemImage: "circle.fill").tint(color.color).tag(color)
                }
            }
            .pickerStyle(.palette)
            .paletteSelectionEffect(.symbolVariant(.slash))
        }
        Button("在此新增筆記", systemImage: "square.and.pencil") {
            library.folder = path
            library.create(in: path)
        }
        Button("新增子資料夾", systemImage: "folder.badge.plus") { naming = path }
        Button("重新命名", systemImage: "character.cursor.ibeam") { renaming = path }
        Button("移到⋯", systemImage: "folder") { moving = [path] }
        selectButton(path)
        Section {
            Button("刪除", systemImage: "trash", role: .destructive) { library.delete(notes: [], folders: [path]) }
        }
    }

    @ViewBuilder private func fileActions(_ file: LocalFile) -> some View {
        Button("匯入", systemImage: "square.and.arrow.down") { library.add(file) }
        Button("從列表移除", systemImage: "minus.circle") { library.forget(file) }
    }

    private func selectButton(_ item: String) -> some View {
        Button("選取", systemImage: "checkmark.circle") { withAnimation(.glide) { selection = [item] } }
    }

    private func drop(_ items: [String], into target: String) -> Bool {
        let moved = items.filter { item in library.notes.contains { $0.id == item } && Vault.folder(of: item) != target }
        library.move(notes: moved, folders: [], to: target)
        return !moved.isEmpty
    }

    private func refresh() async {
        await library.reload()
        await sync.sync()
    }

    // MARK: Bars

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        if let selection {
            ToolbarItem(placement: .topBarLeading) {
                let all = Set(listMode ? folders + library.notes(below: folder).map(\.id) : folders + notes.map(\.id))
                Button(selection == all ? "取消全選" : "全選") {
                    withAnimation(.quick) { self.selection = selection == all ? [] : all }
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                DoneButton { withAnimation(.glide) { self.selection = nil } }
            }
        } else {
            ToolbarItem(placement: .topBarTrailing) {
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
            Button("新增資料夾", systemImage: "folder.badge.plus") { naming = folder ?? "" }
        }
        if isHome {
            Section {
                Button("打開檔案", systemImage: "doc") { pickFiles(importing: false) }
                Button("匯入檔案", systemImage: "square.and.arrow.down") { pickFiles(importing: true) }
            }
            Section {
                Button("最近刪除", systemImage: "trash") { sheet = .trash }
                Button("設定", systemImage: "gearshape") { sheet = .settings }
            }
        } else {
            Button("匯入檔案", systemImage: "square.and.arrow.down") { pickFiles(importing: true) }
        }
    }

    @ViewBuilder private var selectionBar: some View {
        if let selection {
            HStack(spacing: 8) {
                ActionTile(title: "移到", symbol: "folder.fill", color: .blue) { moving = Array(selection) }
                ActionTile(title: "釘選", symbol: "pin.fill", color: .orange) {
                    let chosen = notesIn(selection)
                    let pins = !chosen.allSatisfy(library.pinned.contains)
                    for path in chosen where library.pinned.contains(path) != pins { library.togglePin(path) }
                    withAnimation(.glide) { self.selection = nil }
                }
                .disabled(notesIn(selection).isEmpty)
                ActionTile(title: "刪除", symbol: "trash.fill", color: .red) {
                    library.delete(
                        notes: notesIn(selection), folders: library.folders.filter(selection.contains))
                    withAnimation(.glide) { self.selection = nil }
                }
            }
            .disabled(selection.isEmpty)
            .padding(8)
            .floating(theme, radius: 24)
            .padding(.horizontal, 16)
            .padding(.bottom, 4)
            .frame(maxWidth: 480)
            .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
        }
    }

    private func notesIn(_ items: Set<String>) -> [String] { library.notes.map(\.id).filter(items.contains) }

    @ViewBuilder private var syncProblem: some View {
        if isHome, case .failed = sync.state {
            Button { sheet = .settings } label: {
                Label("無法同步", systemImage: "exclamationmark.icloud.fill")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(theme.error.color)
                    .frame(maxWidth: .infinity, minHeight: 44)
                    .background(theme.error.color.opacity(0.12), in: .rect(cornerRadius: 14))
            }
            .buttonStyle(PressStyle())
        }
    }

    private static let fileTypes = [UTType("net.daringfireball.markdown"), .plainText].compactMap { $0 }

    private func pickFiles(importing: Bool) {
        importsFiles = importing
        isPickingFiles = true
    }

    @ViewBuilder private var emptyState: some View {
        if let results {
            if results.isEmpty {
                Text("沒有符合「\(query)」的筆記").foregroundStyle(theme.textMuted.color)
            }
        } else if library.isLoaded, folders.isEmpty, library.notes(below: folder).isEmpty,
            !isHome || library.localFiles.isEmpty
        {
            VStack(spacing: 18) {
                Text("還沒有筆記").foregroundStyle(theme.textMuted.color)
                Button { library.create(in: folder) } label: {
                    Text("新增筆記")
                        .font(.body.weight(.semibold))
                        .foregroundStyle(theme.onInk)
                        .padding(.horizontal, 24)
                        .frame(minHeight: 50)
                        .background(theme.ink, in: .capsule)
                }
                .buttonStyle(PressStyle())
                if isHome, sync.state == .off {
                    Button("連接同步伺服器") { sheet = .settings }.frame(minHeight: 44)
                }
            }
        }
    }

    private func search() async {
        let query = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !query.isEmpty else {
            if results != nil { withAnimation(.quick) { results = nil } }
            return
        }
        let found = await library.search(query)
        guard !Task.isCancelled else { return }
        let matches = found.filter { note in folder.map { Vault.contains($0, note.id) } ?? true }
        withAnimation(.quick) { results = matches }
    }
}

/// Search and the button for a new note, next to each other within reach of the thumb.
private struct BottomBar: ViewModifier {
    let isHidden: Bool
    let create: () -> Void
    @Environment(\.theme) private var theme

    func body(content: Content) -> some View {
        if #available(iOS 26.0, *) {
            content.toolbar {
                if !isHidden {
                    DefaultToolbarItem(kind: .search, placement: .bottomBar)
                    ToolbarSpacer(.fixed, placement: .bottomBar)
                    ToolbarItem(placement: .bottomBar) {
                        Button(action: create) {
                            Image(systemName: "square.and.pencil").foregroundStyle(theme.onInk)
                        }
                        .buttonStyle(.glassProminent)
                        .tint(theme.ink)
                        .accessibilityLabel("新增筆記")
                    }
                }
            }
        } else {
            content.toolbar {
                ToolbarItemGroup(placement: .bottomBar) {
                    if !isHidden {
                        Spacer()
                        Button("新增筆記", systemImage: "square.and.pencil", action: create)
                    }
                }
            }
        }
    }
}

/// Mark on a card while things are being chosen.
private struct Selectable: ViewModifier {
    /// `nil` while nothing is being chosen.
    let isOn: Bool?
    var inset: CGFloat = 0

    func body(content: Content) -> some View {
        content
            .scaleEffect(isOn == true ? 0.95 : 1)
            .overlay(alignment: .bottomTrailing) {
                if let isOn {
                    SelectionDot(isOn: isOn).padding(10).padding(.bottom, inset)
                        .transition(.scale.combined(with: .opacity))
                }
            }
            .accessibilityAddTraits(isOn == true ? .isSelected : [])
    }
}

/// Drags a card, to drop it on a folder.
private struct DraggableNote: ViewModifier {
    let note: Note
    @Environment(\.theme) private var theme

    func body(content: Content) -> some View {
        if ProcessInfo.processInfo.arguments.contains("--no-drag") {
            content
        } else {
            content.draggable(note.id) {
                NoteCard(note: note).frame(width: 130).environment(\.theme, theme)
            }
        }
    }
}

private extension View {
    /// Pulling down refreshes; only where `isOn`, because a folder closes that way.
    @ViewBuilder
    func refreshes(_ isOn: Bool, _ action: @escaping @Sendable () async -> Void) -> some View {
        if isOn { refreshable(action: action) } else { self }
    }
}
