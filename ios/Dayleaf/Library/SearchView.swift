import SwiftUI

/// Finds notes by what is in them: all of them, or those in the folder it was opened from.
struct SearchView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @State private var query = ""
    @State private var results: [Note]?
    @State private var width: CGFloat = 0

    private var folder: String? { library.tab == .home ? library.folder : nil }

    var body: some View {
        List(results ?? []) { note in
            Button { library.open(note.id) } label: { NoteRow(note: note, showsFolder: true) }
                .accessibilityLabel(note.name)
                .listRowBackground(theme.popupBg.color)
                .listRowSeparatorTint(theme.border.color)
        }
        .softTopEdge()
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .scrollDismissesKeyboard(.immediately)
        .background { theme.frameBg.color.ignoresSafeArea() }
        .overlay {
            if results?.isEmpty == true {
                EmptyMessage("沒有符合「\(query)」的筆記", symbol: "magnifyingglass").padding()
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) { field }
        }
        .task(id: query) { await search() }
        .onChange(of: library.notes) { Task { await search() } }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }

    private var field: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").foregroundStyle(theme.textMuted.color)
            SearchField(text: $query, theme: theme)
            if !query.isEmpty {
                Button { query = "" } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(theme.textDim.color)
                        .contentShape(.rect.inset(by: -12))
                }
                .accessibilityLabel("清除")
            }
        }
        .padding(.horizontal, 14)
        // All of the bar that the back button leaves.
        .frame(idealWidth: width, maxWidth: .infinity, minHeight: 40)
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

/// Can be written in as soon as it is on screen; the focus of SwiftUI does not reach into the bar.
private struct SearchField: UIViewRepresentable {
    @Binding var text: String
    let theme: Theme

    final class Field: UITextField {
        override func didMoveToWindow() {
            super.didMoveToWindow()
            // Back from a note that was found, the results matter more.
            if window != nil, text?.isEmpty != false { becomeFirstResponder() }
        }
    }

    final class Coordinator: NSObject, UITextFieldDelegate {
        var text: Binding<String>

        init(text: Binding<String>) { self.text = text }

        @objc func changed(_ field: UITextField) { text.wrappedValue = field.text ?? "" }

        func textFieldShouldReturn(_ field: UITextField) -> Bool {
            field.resignFirstResponder()
            return true
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator(text: $text) }

    func makeUIView(context: Context) -> Field {
        let field = Field()
        field.placeholder = "搜尋"
        field.accessibilityLabel = "搜尋"
        field.returnKeyType = .search
        field.font = .preferredFont(forTextStyle: .body)
        field.adjustsFontForContentSizeCategory = true
        field.delegate = context.coordinator
        field.addTarget(context.coordinator, action: #selector(Coordinator.changed), for: .editingChanged)
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        return field
    }

    func updateUIView(_ field: Field, context: Context) {
        context.coordinator.text = $text
        field.textColor = theme.text.ui
        field.tintColor = theme.accent.fill
        guard field.text != text, field.markedTextRange == nil else { return }
        field.text = text
        // Only the button that clears it changes it from outside.
        if text.isEmpty { field.becomeFirstResponder() }
    }
}
