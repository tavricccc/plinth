import SwiftUI

extension ParsedNote: Identifiable {
    var id: Int { headings.hashValue }
}

/// Headings of a note, and the notes that link to it.
struct OutlineView: View {
    let note: ParsedNote
    let mentions: [Note]
    let select: (ParsedNote.Heading) -> Void
    let open: (String) -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        NavigationStack {
            Group {
                if note.headings.isEmpty, mentions.isEmpty {
                    EmptyMessage("還沒有標題", symbol: "list.bullet.indent")
                } else {
                    List {
                        Section {
                            ForEach(note.headings, id: \.utf16Start) { heading in
                                Button { select(heading) } label: {
                                    Text(heading.text)
                                        .fontWeight(heading.level == 1 ? .semibold : .regular)
                                        .foregroundStyle(theme.text.color)
                                        .padding(.leading, CGFloat(heading.level - 1) * 16)
                                        .frame(maxWidth: .infinity, minHeight: 28, alignment: .leading)
                                }
                            }
                        } footer: {
                            Text("\(note.wordCount.formatted()) 字").font(.interface(12, style: .footnote))
                        }
                        .listRowBackground(theme.popupBg.color)
                        .listRowSeparatorTint(theme.border.color)
                        if !mentions.isEmpty {
                            Section("連到這裡的筆記") {
                                ForEach(mentions) { note in
                                    Button { open(note.id) } label: { NoteRow(note: note, showsFolder: true) }
                                        .accessibilityLabel(note.name)
                                }
                            }
                            .listRowBackground(theme.popupBg.color)
                            .listRowSeparatorTint(theme.border.color)
                        }
                    }
                    .contentMargins(.top, 8, for: .scrollContent)
                    .softTopEdge()
                    .font(.interface(15, style: .subheadline))
                    .scrollContentBackground(.hidden)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(theme.frameBg.color)
            .navigationTitle("大綱")
            .navigationBarTitleDisplayMode(.inline)
        }
        .presentationDetents([.medium, .large])
    }
}
