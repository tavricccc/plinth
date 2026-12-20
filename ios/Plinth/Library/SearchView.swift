import SwiftUI

/// Finds notes by what is in them: all of them, or those in the folder it was opened from.
struct SearchView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @State private var query = ""
    @State private var results: [Note]?
    @FocusState private var isWriting: Bool

    private var folder: String? { library.tab == .home ? library.folder : nil }

    var body: some View {
        List(results ?? []) { note in
            Button { library.open(note.id) } label: { NoteRow(note: note, showsFolder: true) }
                .accessibilityLabel(note.name)
                .listRowBackground(theme.popupBg.color)
                .listRowSeparatorTint(theme.border.color)
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .scrollDismissesKeyboard(.immediately)
        .background { theme.frameBg.color.ignoresSafeArea() }
        .overlay {
            if results?.isEmpty == true {
                Text("沒有符合「\(query)」的筆記").foregroundStyle(theme.textMuted.color).padding()
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) { field }
        }
        .task(id: query) { await search() }
        .onChange(of: library.notes) { Task { await search() } }
        .onAppear { if query.isEmpty { isWriting = true } }
    }

    private var field: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").foregroundStyle(theme.textMuted.color)
            TextField("搜尋", text: $query)
                .focused($isWriting)
                .submitLabel(.search)
                .tint(theme.accent.fill.color)
                .foregroundStyle(theme.text.color)
            if !query.isEmpty {
                Button { query = ""; isWriting = true } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(theme.textDim.color)
                        .contentShape(.rect.inset(by: -12))
                }
                .accessibilityLabel("清除")
            }
        }
        .font(.body)
        .padding(.horizontal, 14)
        .frame(height: 40)
        .frame(minWidth: 200, maxWidth: .infinity)
        .background(theme.ink.opacity(theme.dark ? 0.12 : 0.06), in: .capsule)
    }

    private func search() async {
        let words = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return results = nil }
        let found = await library.search(words)
        guard !Task.isCancelled else { return }
        results = found.filter { note in folder.map { Vault.contains($0, note.id) } ?? true }
    }
}
