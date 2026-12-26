import SwiftUI

/// The outline of a note beside it, where the window is wide.
struct NoteInspector: ViewModifier {
    let document: NoteDocument
    let isShown: Bool
    let select: (ParsedNote.Heading) -> Void
    let open: (String) -> Void

    @Environment(Desk.self) private var desk
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .padding(.trailing, isShown ? desk.outline : 0)
            .overlay(alignment: .trailing) {
                if isShown {
                    OutlinePanel(document: document, select: select, open: open)
                        .frame(width: desk.outline)
                        .overlay(alignment: .leading) {
                            Rectangle().fill(theme.border.color).frame(width: 0.75).ignoresSafeArea()
                        }
                        .transition(reduceMotion ? .opacity : .move(edge: .trailing))
                }
            }
            .background { theme.frameBg.color.ignoresSafeArea() }
    }
}

/// Headings of the note as it is being written, and the notes that link to it.
private struct OutlinePanel: View {
    let document: NoteDocument
    let select: (ParsedNote.Heading) -> Void
    let open: (String) -> Void

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @State private var note: ParsedNote?

    private struct Version: Equatable {
        var edits: Int
        var revision: Int
    }

    var body: some View {
        let mentions = library.mentions(of: document.path)
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if let note {
                    ForEach(note.headings, id: \.utf16Start) { heading in
                        row { select(heading) } label: {
                            Text(heading.text).interfaceFont(14, bold: heading.level == 1, style: .subheadline)
                                .foregroundStyle(heading.level > 2 ? theme.textMuted.color : theme.text.color)
                                .padding(.leading, CGFloat(heading.level - 1) * 14)
                        }
                    }
                    if !note.headings.isEmpty {
                        Text("\(note.wordCount.formatted()) 字").interfaceFont(12, style: .footnote)
                            .foregroundStyle(theme.textMuted.color).padding(.horizontal, 10).padding(.top, 8)
                    }
                }
                if !mentions.isEmpty {
                    SidebarHeading(title: "連到這裡的筆記")
                    ForEach(mentions) { mention in
                        row { open(mention.id) } label: {
                            Text(mention.name).interfaceFont(14, style: .subheadline).foregroundStyle(theme.text.color)
                        }
                    }
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .softTopEdge()
        .overlay {
            if note?.headings.isEmpty == true, mentions.isEmpty {
                EmptyMessage("還沒有標題", symbol: "list.bullet.indent")
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("outline")
        .task(id: Version(edits: document.editor.state.edits, revision: document.revision)) {
            // Not on every letter.
            if note != nil { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return }
            let (text, path) = (document.editor.text, document.path)
            let parsed = await Task.detached { DayleafCore.outline(of: text, at: path) }.value
            if !Task.isCancelled { note = parsed }
        }
    }

    private func row(action: @escaping () -> Void, @ViewBuilder label: () -> some View) -> some View {
        Button(action: action) {
            label()
                .lineLimit(2)
                .multilineTextAlignment(.leading)
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                .contentShape(.rect(cornerRadius: 11))
                .hoverEffect(.highlight)
        }
        .buttonStyle(PressStyle(scale: 0.98))
    }
}
