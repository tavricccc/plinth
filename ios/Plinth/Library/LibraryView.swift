import SwiftUI
import UniformTypeIdentifiers

/// The list of notes.
struct LibraryView: View {
    @Environment(Library.self) private var library
    @Environment(SyncService.self) private var sync
    @Environment(\.theme) private var theme

    @State private var query = ""
    @State private var results: [Note]?
    @State private var renaming: Note?
    @State private var isNamingFolder = false
    @State private var folderName = ""
    @State private var sheet: Sheet?
    @State private var isPickingFiles = false
    @State private var importsFiles = false

    private enum Sheet: Identifiable {
        case settings, trash
        var id: Self { self }
    }

    @AppStorage("listMode") private var listMode = false

    private var rows: some View {
        List(selection: Binding { library.document?.path } set: { library.open($0) }) {
            if let results {
                ForEach(results) { row($0) }
            } else {
                if library.folder == nil, !library.localFiles.isEmpty {
                    Section {
                        ForEach(library.localFiles) { row($0) }
                    } header: {
                        header("未同步的檔案")
                    }
                }
                ForEach(NoteGroup.groups(of: library.visibleNotes, pinned: library.pinned)) { group in
                    Section {
                        ForEach(group.notes) { row($0) }
                    } header: {
                        header(group.title)
                    }
                }
            }
        }
        .listStyle(.plain)
    }

    var body: some View {
        Group {
            if listMode || results != nil { rows } else { cards }
        }
        .scrollContentBackground(.hidden)
        .background(theme.editorBg.color.ignoresSafeArea())
        .overlay { emptyState }
        .navigationTitle(library.folder ?? "主頁")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, prompt: "搜尋")
        .task(id: query) { await search() }
        .onChange(of: library.folder) { Task { await search() } }
        .onChange(of: library.notes) { Task { await search() } }
        .refreshable {
            await library.reload()
            await sync.sync()
        }
        .toolbar {
            ToolbarItem(placement: .topBarLeading) { folderMenu }
            ToolbarItem(placement: .topBarTrailing) {
                Button(listMode ? "卡片" : "列表", systemImage: listMode ? "square.grid.2x2" : "list.bullet") {
                    listMode.toggle()
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                Menu("更多", systemImage: "ellipsis") {
                    Button("打開檔案", systemImage: "doc") { pickFiles(importing: false) }
                    Button("匯入檔案", systemImage: "square.and.arrow.down") { pickFiles(importing: true) }
                    Divider()
                    Button("最近刪除", systemImage: "trash") { sheet = .trash }
                    Button("設定", systemImage: "gearshape") { sheet = .settings }
                }
            }
            ToolbarItemGroup(placement: .bottomBar) {
                if case .failed = sync.state {
                    Button("無法同步") { sheet = .settings }
                        .font(.subheadline)
                        .tint(theme.error.color)
                }
                Spacer()
                Button("新增筆記", systemImage: "square.and.pencil") { library.create() }
            }
        }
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
        .alert("重新命名", isPresented: Binding { renaming != nil } set: { if !$0 { renaming = nil } }) {
            if let renaming {
                RenameFields(name: Vault.stem(of: renaming.id)) { library.rename(renaming.id, to: $0) }
            }
        }
        .alert("新增資料夾", isPresented: $isNamingFolder) {
            TextField("名稱", text: $folderName)
            Button("新增") { library.createFolder(folderName) }
            Button("取消", role: .cancel) {}
        }
    }

    private var childFolders: [String] {
        library.folders.filter { Vault.folder(of: $0) == (library.folder ?? "") }
    }

    private var cards: some View {
        let current = library.folder ?? ""
        let notes = library.visibleNotes.filter { $0.folder == current }
        let pinned = library.pinned
        let ordered = notes.filter { pinned.contains($0.id) } + notes.filter { !pinned.contains($0.id) }
        return ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if library.folder != nil {
                    Button("上一層", systemImage: "chevron.left") {
                        let parent = Vault.folder(of: current)
                        library.folder = parent.isEmpty ? nil : parent
                    }
                }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 145), spacing: 14)], spacing: 18) {
                    ForEach(childFolders, id: \.self) { path in
                        let contents = library.visibleNotes.filter { $0.folder == path || $0.folder.hasPrefix(path + "/") }
                        Button { library.folder = path } label: {
                            FolderCard(path: path, notes: contents)
                        }
                    }
                    ForEach(ordered) { note in
                        Button { library.open(note.id) } label: {
                            PageCard(note: note, pinned: pinned.contains(note.id))
                                .contentShape(Rectangle())
                        }
                        .contentShape(.contextMenuPreview, RoundedRectangle(cornerRadius: 14))
                        .accessibilityLabel(note.name)
                        .contextMenu {
                            NoteActions(path: note.id) { renaming = note }
                            ShareLink("分享", item: Vault.url(note.id))
                        }
                    }
                }
                .buttonStyle(.plain)
                if library.folder == nil, !library.localFiles.isEmpty {
                    header("未同步的檔案")
                    ForEach(library.localFiles) { file in
                        Button { library.open(file.id) } label: {
                            row(file).frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(file.name)
                    }
                }
            }
            .padding(16)
        }
        .id(current)
    }

    private static let fileTypes = [UTType("net.daringfireball.markdown"), .plainText].compactMap { $0 }

    private func pickFiles(importing: Bool) {
        importsFiles = importing
        isPickingFiles = true
    }

    private func header(_ title: String) -> some View {
        Text(title)
            .font(.footnote.weight(.semibold))
            .foregroundStyle(theme.textMuted.color)
    }

    private func row(_ file: LocalFile) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(file.name)
                .font(.body.weight(.semibold))
                .foregroundStyle(theme.text.color)
            Text(file.place)
                .font(.subheadline)
                .foregroundStyle(theme.textMuted.color)
        }
        .lineLimit(1)
        .padding(.vertical, 6)
        .accessibilityElement(children: .combine)
        .tag(file.id)
        .listRowBackground(library.document?.path == file.id ? theme.cardBg.color : Color.clear)
        .listRowSeparatorTint(theme.border.color)
        .swipeActions(edge: .trailing) {
            Button("移除", systemImage: "minus.circle") { library.forget(file) }
        }
        .swipeActions(edge: .leading) {
            Button("匯入", systemImage: "square.and.arrow.down") { library.add(file) }
                .tint(theme.accentFill.color)
        }
        .contextMenu {
            Button("匯入", systemImage: "square.and.arrow.down") { library.add(file) }
            Button("從列表移除", systemImage: "minus.circle") { library.forget(file) }
        }
    }

    private func row(_ note: Note) -> some View {
        NoteRow(note: note, showsFolder: library.folder == nil)
            .tag(note.id)
            .listRowBackground(
                library.document?.path == note.id ? theme.cardBg.color : Color.clear)
            .listRowSeparatorTint(theme.border.color)
            .swipeActions(edge: .trailing) {
                Button("刪除", systemImage: "trash", role: .destructive) { library.delete(note.id) }
            }
            .swipeActions(edge: .leading) {
                let isPinned = library.pinned.contains(note.id)
                Button(isPinned ? "取消釘選" : "釘選", systemImage: isPinned ? "pin.slash" : "pin") {
                    library.togglePin(note.id)
                }
                .tint(theme.accentFill.color)
            }
            .contextMenu {
                NoteActions(path: note.id) { renaming = note }
                ShareLink("分享", item: Vault.url(note.id))
            }
    }

    private var folderMenu: some View {
        Menu {
            Picker("資料夾", selection: Binding { library.folder } set: { library.folder = $0 }) {
                Text("所有筆記").tag(String?.none)
                ForEach(library.folders, id: \.self) { Text($0).tag(String?.some($0)) }
            }
            Divider()
            Button("新增資料夾", systemImage: "folder.badge.plus") {
                folderName = ""
                isNamingFolder = true
            }
        } label: {
            Label("資料夾", systemImage: "folder")
        }
    }

    @ViewBuilder private var emptyState: some View {
        if let results, results.isEmpty {
            Text("沒有符合「\(query)」的筆記").foregroundStyle(theme.textMuted.color)
        } else if results == nil, library.isLoaded, library.visibleNotes.isEmpty, listMode || childFolders.isEmpty,
            library.folder != nil || library.localFiles.isEmpty
        {
            VStack(spacing: 16) {
                Text("還沒有筆記").foregroundStyle(theme.textMuted.color)
                Button("新增筆記") { library.create() }
                    .font(.body.weight(.semibold))
                    .foregroundStyle(theme.textOnAccent.color)
                    .padding(.horizontal, 20)
                    .frame(minHeight: 44)
                    .background(theme.accentFill.color, in: .rect(cornerRadius: 12))
                if sync.state == .off {
                    Button("連接同步伺服器") { sheet = .settings }
                        .frame(minHeight: 44)
                }
            }
        }
    }

    private func search() async {
        let query = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !query.isEmpty else {
            results = nil
            return
        }
        let found = await library.search(query)
        guard !Task.isCancelled else { return }
        results = found.filter { note in
            library.folder.map { note.folder == $0 || note.folder.hasPrefix($0 + "/") } ?? true
        }
    }
}

private struct NoteRow: View {
    let note: Note
    let showsFolder: Bool
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(note.name)
                .font(.body.weight(.semibold))
                .foregroundStyle(theme.text.color)
                .lineLimit(1)
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(note.modified.listLabel).layoutPriority(1)
                Text(note.excerpt).lineLimit(1)
            }
            .font(.subheadline)
            .foregroundStyle(theme.textMuted.color)
            if showsFolder, !note.folder.isEmpty {
                Label(note.folder, systemImage: "folder")
                    .font(.footnote)
                    .labelStyle(FolderLabel())
                    .foregroundStyle(theme.textMuted.color)
                    .lineLimit(1)
            }
        }
        .padding(.vertical, 6)
        .accessibilityElement(children: .combine)
    }

    private struct FolderLabel: LabelStyle {
        func makeBody(configuration: Configuration) -> some View {
            HStack(spacing: 5) {
                configuration.icon.imageScale(.small)
                configuration.title
            }
        }
    }
}

private extension Date {
    /// Time for today, weekday for this week, otherwise the date.
    var listLabel: String {
        let calendar = Calendar.current
        if calendar.isDateInToday(self) { return formatted(date: .omitted, time: .shortened) }
        let days = calendar.dateComponents([.day], from: self, to: .now).day ?? 0
        if days < 7 { return formatted(.dateTime.weekday(.wide)) }
        if calendar.isDate(self, equalTo: .now, toGranularity: .year) {
            return formatted(.dateTime.month(.defaultDigits).day())
        }
        return formatted(.dateTime.year().month(.defaultDigits).day())
    }
}

/// Notes under one heading of the list.
struct NoteGroup: Identifiable {
    var title: String
    var notes: [Note]
    var id: String { title }

    static func groups(of notes: [Note], pinned: Set<String>, now: Date = .now) -> [NoteGroup] {
        var groups: [NoteGroup] = []
        let fixed = notes.filter { pinned.contains($0.id) }
        if !fixed.isEmpty { groups.append(NoteGroup(title: "已釘選", notes: fixed)) }
        for note in notes where !pinned.contains(note.id) {
            let title = title(for: note.modified, now: now)
            if groups.last?.title == title {
                groups[groups.count - 1].notes.append(note)
            } else {
                groups.append(NoteGroup(title: title, notes: [note]))
            }
        }
        return groups
    }

    private static func title(for date: Date, now: Date) -> String {
        let calendar = Calendar.current
        let days = calendar.dateComponents(
            [.day], from: calendar.startOfDay(for: date), to: calendar.startOfDay(for: now)
        ).day ?? 0
        let parts = calendar.dateComponents([.year, .month], from: date)
        return switch days {
        case ...0: "今天"
        case 1: "昨天"
        case ..<7: "過去 7 天"
        case ..<30: "過去 30 天"
        default:
            parts.year == calendar.component(.year, from: now)
                ? "\(parts.month ?? 1) 月" : "\(String(parts.year ?? 0)) 年"
        }
    }
}

private struct PageCard: View {
    let note: Note
    var pinned = false
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top) {
                Text(note.name).font(.custom("SweiInter-Bold", size: 17)).lineLimit(2)
                if pinned { Image(systemName: "pin.fill").font(.caption2).foregroundStyle(theme.textMuted.color) }
            }
            Text(note.excerpt).font(.custom("SweiInter-Regular", size: 12))
                .foregroundStyle(theme.textMuted.color).lineSpacing(3).lineLimit(8)
        }
        .foregroundStyle(theme.text.color)
        .padding(13)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(theme.editorBg.color)
        .clipShape(.rect(cornerRadius: 14))
        .overlay { RoundedRectangle(cornerRadius: 14).strokeBorder(theme.text.color.opacity(0.18)) }
        .aspectRatio(0.84, contentMode: .fit)
        .padding(.top, 13)
    }
}

private struct FolderShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        let x = rect.width * 0.3
        path.move(to: .zero)
        path.addLine(to: CGPoint(x: x, y: 0))
        path.addCurve(to: CGPoint(x: x + 32, y: 13),
                      control1: CGPoint(x: x + 16, y: 0), control2: CGPoint(x: x + 16, y: 13))
        path.addLine(to: CGPoint(x: rect.width - 14, y: 13))
        path.addQuadCurve(to: CGPoint(x: rect.width, y: 27), control: CGPoint(x: rect.width, y: 13))
        path.addLine(to: CGPoint(x: rect.width, y: rect.height))
        path.addLine(to: CGPoint(x: 0, y: rect.height))
        path.closeSubpath()
        return path
    }
}

private struct FolderCard: View {
    let path: String
    let notes: [Note]
    @Environment(\.theme) private var theme

    var body: some View {
        ZStack(alignment: .bottomLeading) {
            FolderShape().fill(theme.text.color.opacity(0.13))
            if let first = notes.first {
                PageCard(note: first)
                    .shadow(color: .black.opacity(0.13), radius: 4, y: 2)
                    .padding(.horizontal, 16)
                    .offset(y: 3)
            }
            FolderShape().fill(.ultraThinMaterial)
                .overlay {
                    FolderShape().fill(LinearGradient(
                        colors: [theme.editorBg.color.opacity(0.67), theme.frameBg.color],
                        startPoint: .top, endPoint: .bottom))
                }
                .frame(height: 108)
            VStack(alignment: .leading, spacing: 3) {
                Text((path as NSString).lastPathComponent).font(.custom("SweiInter-Bold", size: 17)).lineLimit(1)
                Text("\(notes.count) 篇").font(.caption).foregroundStyle(theme.textMuted.color)
            }.padding(13)
        }
        .foregroundStyle(theme.text.color)
        .clipShape(.rect(cornerRadius: 14))
        .aspectRatio(0.8, contentMode: .fit)
        .contentShape(Rectangle())
        .shadow(color: .black.opacity(0.06), radius: 6, y: 4)
    }
}
