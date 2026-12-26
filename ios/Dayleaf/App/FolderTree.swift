import SwiftUI

/// The folders of the library, each with those in it once it is unfolded. Notes can be dropped on them.
struct FolderTree: View {
    /// The folder on screen, or that of the open note.
    let current: String?
    /// It is on screen itself, not only something in it.
    let isOnScreen: Bool
    @Binding var dialogs: ItemDialogs
    let jump: (() -> Void) -> Void

    @Environment(Library.self) private var library
    /// Paths of the folders that are unfolded, one on each line.
    @AppStorage("openFolders") private var stored = ""
    @State private var dropTarget: String?

    private var unfolded: Set<String> { Set(stored.split(separator: "\n").map(String.init)) }

    /// The folders that are to be seen, each below the one it is in.
    private func visible(_ children: [String: [String]], in folder: String = "") -> [String] {
        (children[folder] ?? []).flatMap { path in
            [path] + (unfolded.contains(path) ? visible(children, in: path) : [])
        }
    }

    var body: some View {
        let children = Dictionary(grouping: library.folders) { Vault.folder(of: $0) }
        ForEach(visible(children), id: \.self) { path in
            row(path, isOpen: children[path] == nil ? nil : unfolded.contains(path))
                .transition(.opacity)
        }
        .onChange(of: current, initial: true) { reveal() }
        .sensoryFeedback(.impact(weight: .light), trigger: dropTarget) { $1 != nil }
    }

    private func row(_ path: String, isOpen: Bool?) -> some View {
        SidebarRow(
            title: (path as NSString).lastPathComponent, symbol: library.icon(of: path).symbol,
            depth: path.count { $0 == "/" }, isOpen: isOpen, isOn: isOnScreen && current == path,
            isTarget: dropTarget == path, disclose: { toggle(path) }
        ) {
            jump { library.open(folder: path) }
        }
        .contextMenu { FolderActions(path: path, dialogs: $dialogs) {} }
        .dropDestination(for: String.self) { items, _ in
            library.take(items, into: path)
        } isTargeted: { isTargeted in
            if isTargeted { dropTarget = path } else if dropTarget == path { dropTarget = nil }
        }
    }

    private func toggle(_ path: String) {
        withAnimation(.glide) { store(unfolded.symmetricDifference([path])) }
    }

    /// Unfolds what the folder on screen is in.
    private func reveal() {
        guard var folder = current.map(Vault.folder), !folder.isEmpty else { return }
        var open = unfolded
        while !folder.isEmpty {
            open.insert(folder)
            folder = Vault.folder(of: folder)
        }
        if open != unfolded { store(open) }
    }

    private func store(_ folders: Set<String>) { stored = folders.sorted().joined(separator: "\n") }
}
