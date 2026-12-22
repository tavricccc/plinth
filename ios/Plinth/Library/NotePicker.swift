import SwiftUI

/// Chooses one of the notes.
struct NotePicker: View {
    let title: String
    /// Path of a note that is left out.
    var excluded = ""
    /// Paths of the notes to choose from; all if there are none.
    var candidates: [String]?
    let pick: (Note) -> Void

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""

    private var notes: [Note] {
        library.notes.filter { note in
            note.id != excluded && note.isMarkdown && candidates?.contains(note.id) != false
                && (query.isEmpty || note.name.localizedStandardContains(query))
        }
    }

    var body: some View {
        NavigationStack {
            List(notes) { note in
                Button {
                    dismiss()
                    pick(note)
                } label: {
                    NoteRow(note: note, showsFolder: true)
                }
                .accessibilityLabel(note.name)
                .listRowBackground(theme.popupBg.color)
            }
            .softTopEdge()
            .contentMargins(.top, 8, for: .scrollContent)
            .scrollContentBackground(.hidden)
            .background(theme.frameBg.color.ignoresSafeArea())
            .overlay {
                if notes.isEmpty { EmptyMessage("沒有符合的筆記", symbol: "magnifyingglass") }
            }
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "搜尋")
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("取消", systemImage: "xmark") { dismiss() }
                }
            }
        }
        .tint(theme.ink)
        .presentationDetents([.medium, .large])
        .formSized()
    }
}
