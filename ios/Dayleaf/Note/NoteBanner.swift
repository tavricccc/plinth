import SwiftUI

/// What there is to know about a note, above its sheet: that it cannot be saved, or has two versions.
struct NoteBanner: View {
    let document: NoteDocument
    let choose: (Vault.Versions) -> Void

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        if let problem = document.problem {
            Text(problem)
                .interfaceFont(13, bold: true, style: .footnote)
                .foregroundStyle(.white)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 10)
                .background(theme.error.color, in: .rect(cornerRadius: 14))
                .modifier(BannerPlace())
        } else if let found = library.versions(of: document.path), !document.editor.state.isEditing {
            HStack {
                Label("這則筆記有兩個版本", systemImage: "doc.on.doc")
                    .foregroundStyle(theme.text.color)
                Spacer()
                Button("選擇") {
                    if document.save() { choose(found) }
                }
                .fontWeight(.semibold)
                .foregroundStyle(theme.ink)
                .frame(minWidth: 44, minHeight: 44)
            }
            .interfaceFont(15, style: .subheadline)
            .padding(.horizontal, 16)
            .background(theme.popupBg.color, in: .rect(cornerRadius: 14))
            .modifier(BannerPlace())
        }
    }
}

/// As wide as the sheet below it, and clear of the buttons above.
private struct BannerPlace: ViewModifier {
    func body(content: Content) -> some View {
        content.frame(maxWidth: PageMetrics.widest).padding(.horizontal, PageMetrics.margin).padding(.vertical, 6)
    }
}
