import SwiftUI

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

    private enum Sheet: Identifiable {
        case settings, trash
        var id: Self { self }
    }

    var body: some View {
        List(selection: Binding { library.document?.path } set: { library.open($0) }) {
            if let results {
                ForEach(results) { row($0) }
            } else {
                ForEach(NoteGroup.groups(of: library.visibleNotes, pinned: library.pinned)) { group in
                    Section {
                        ForEach(group.notes) { row($0) }
                    } header: {
                        Text(group.title)
                            .font(.footnote.weight(.semibold))
                            .foregroundStyle(theme.textMuted.color)
                    }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(theme.editorBg.color.ignoresSafeArea())
        .overlay { emptyState }
        .navigationTitle(library.folder ?? "筆記")
        .searchable(text: $query, prompt: "搜尋")
        .task(id: query) { await search() }
        .onChange(of: library.notes) { Task { await search() } }
        .refreshable {
            await library.reload()
            await sync.sync()
        }
        .toolbar {
            ToolbarItem(placement: .topBarLeading) { folderMenu }
            ToolbarItem(placement: .topBarTrailing) {
                Menu("更多", systemImage: "ellipsis") {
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
        } else if results == nil, library.isLoaded, library.visibleNotes.isEmpty {
            VStack(spacing: 16) {
                Text("還沒有筆記").foregroundStyle(theme.textMuted.color)
                Button("新增筆記") { library.create() }
                    .font(.body.weight(.semibold))
                    .foregroundStyle(theme.textOnAccent.color)
                    .padding(.horizontal, 20)
                    .frame(minHeight: 44)
                    .background(theme.accentFill.color, in: .rect(cornerRadius: 12))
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
