import SwiftUI

/// Actions that a note has in the list as well as when it is open.
struct NoteActions: View {
    let path: String
    let rename: () -> Void
    let move: () -> Void
    @Environment(Library.self) private var library

    var body: some View {
        let isPinned = library.pinned.contains(path)
        Button(isPinned ? "取消釘選" : "釘選", systemImage: isPinned ? "pin.slash" : "pin") {
            library.togglePin(path)
        }
        Button("重新命名", systemImage: "character.cursor.ibeam", action: rename)
        Button("移到⋯", systemImage: "arrow.turn.up.right", action: move)
        Button("刪除", systemImage: "trash", role: .destructive) { library.delete(path) }
    }
}

/// Actions of a folder, wherever it is shown.
struct FolderActions<More: View>: View {
    let path: String
    @Binding var dialogs: ItemDialogs
    @ViewBuilder let more: More
    @Environment(Library.self) private var library

    var body: some View {
        Section {
            Menu("圖示", systemImage: "square.on.circle") {
                Picker("圖示", selection: Binding {
                    library.icon(of: path)
                } set: { icon in
                    withAnimation(.quick) { library.setIcon(icon, of: path) }
                }) {
                    ForEach(FolderIcon.allCases) { Label($0.name, systemImage: $0.symbol).tag($0) }
                }
                .pickerStyle(.inline)
                .labelsHidden()
            }
        }
        Button(path == Day.Part.diary.folder ? "寫今天的日記" : "在此新增筆記", systemImage: "square.and.pencil") {
            if library.document != nil || library.tab != .home { library.open(folder: path) } else { library.folder = path }
            library.create(in: path)
        }
        Button("新增子資料夾", systemImage: "folder.badge.plus") { dialogs.naming = path }
        Button("重新命名", systemImage: "character.cursor.ibeam") { dialogs.renaming = path }
        Button("移到⋯", systemImage: "arrow.turn.up.right") { dialogs.moving = [path] }
        more
        Section {
            Button("刪除", systemImage: "trash", role: .destructive) { library.delete(notes: [], folders: [path]) }
        }
    }
}

/// What the actions of notes and folders ask for before they are done.
struct ItemDialogs {
    var renaming: String?
    var moving: [String]?
    /// Where a new folder is being named.
    var naming: String?
}

extension View {
    func itemDialogs(_ dialogs: Binding<ItemDialogs>, moved: @escaping () -> Void = {}) -> some View {
        modifier(ItemDialogsModifier(dialogs: dialogs, moved: moved))
    }
}

private struct ItemDialogsModifier: ViewModifier {
    @Binding var dialogs: ItemDialogs
    let moved: () -> Void
    @Environment(Library.self) private var library

    func body(content: Content) -> some View {
        content
            .sheet(isPresented: Binding { dialogs.moving != nil } set: { if !$0 { dialogs.moving = nil } }) {
                MoveSheet(items: dialogs.moving ?? [], done: moved)
            }
            .alert("重新命名", isPresented: Binding { dialogs.renaming != nil } set: { if !$0 { dialogs.renaming = nil } }) {
                if let path = dialogs.renaming {
                    let isFolder = library.folders.contains(path)
                    RenameFields(name: isFolder ? (path as NSString).lastPathComponent : Vault.stem(of: path)) { name in
                        if isFolder { library.renameFolder(path, to: name) } else { library.rename(path, to: name) }
                    }
                }
            }
            .alert("新增資料夾", isPresented: Binding { dialogs.naming != nil } set: { if !$0 { dialogs.naming = nil } }) {
                NewFolderFields { [naming = dialogs.naming] in library.createFolder($0, in: naming) }
            }
    }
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

struct NewFolderFields: View {
    @State private var name = ""
    let create: (String) -> Void

    var body: some View {
        TextField("名稱", text: $name)
        Button("新增") { create(name) }
        Button("取消", role: .cancel) {}
    }
}

/// Every folder as a place to move notes and folders to.
struct MoveSheet: View {
    let items: [String]
    var done: () -> Void = {}

    @Environment(Library.self) private var library

    private var folders: [String] { items.filter(library.folders.contains) }
    private var notes: [String] { items.filter { !library.folders.contains($0) } }

    /// Whether anything would change its place.
    private func accepts(_ target: String) -> Bool {
        folders.allSatisfy { $0 != target && !Vault.contains($0, target) }
            && (notes.contains { Vault.folder(of: $0) != target }
                || folders.contains { library.canMove(folder: $0, to: target) })
    }

    var body: some View {
        FolderSheet(title: items.count == 1 ? "移到" : "移動 \(items.count) 個項目", accepts: accepts) { target in
            library.move(notes: notes, folders: folders, to: target)
            done()
        }
    }
}

/// Every folder, to choose one of them or a new one.
struct FolderSheet: View {
    let title: String
    /// The folder that is chosen already, if there is one.
    var current: String?
    var accepts: (String) -> Bool = { _ in true }
    let pick: (String) -> Void

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var isNaming = false

    var body: some View {
        NavigationStack {
            List {
                Section {
                    place("", name: "主頁", depth: 0)
                    ForEach(library.folders, id: \.self) { path in
                        place(
                            path, name: (path as NSString).lastPathComponent,
                            depth: path.filter { $0 == "/" }.count + 1)
                    }
                }
                .listRowBackground(theme.popupBg.color)
            }
            .softTopEdge()
            .contentMargins(.top, 8, for: .scrollContent)
            .scrollContentBackground(.hidden)
            .background(theme.frameBg.color.ignoresSafeArea())
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("取消", systemImage: "xmark") { dismiss() }
                }
                ToolbarItem(placement: .primaryAction) {
                    Button("新增資料夾", systemImage: "folder.badge.plus") { isNaming = true }
                }
            }
            .alert("新增資料夾", isPresented: $isNaming) {
                NewFolderFields { name in
                    if let path = library.createFolder(name) { choose(path) }
                }
            }
        }
        .tint(theme.ink)
        .presentationDetents([.medium, .large])
        .formSized()
    }

    private func place(_ path: String, name: String, depth: Int) -> some View {
        Button { choose(path) } label: {
            HStack(spacing: 12) {
                Image(systemName: path.isEmpty ? "house" : library.icon(of: path).symbol)
                    .foregroundStyle(path.isEmpty ? theme.ink : Hue.gray.symbol)
                    .frame(width: 26)
                Text(name).foregroundStyle(theme.text.color).lineLimit(1)
                Spacer()
                if path == current {
                    Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(theme.accent.text.color)
                }
            }
            .interfaceFont(15, style: .subheadline)
            .padding(.leading, CGFloat(max(0, depth - 1)) * 20)
            .frame(minHeight: 32)
        }
        .disabled(!accepts(path))
        .opacity(accepts(path) ? 1 : 0.4)
        .accessibilityAddTraits(path == current ? .isSelected : [])
    }

    private func choose(_ path: String) {
        pick(path)
        dismiss()
    }
}
