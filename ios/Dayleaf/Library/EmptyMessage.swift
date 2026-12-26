import SwiftUI

/// What there is to say when there is nothing to show.
struct EmptyMessage: View {
    let text: String
    @Environment(\.theme) private var theme

    init(_ text: String) { self.text = text }

    var body: some View {
        Text(text).interfaceFont(15).foregroundStyle(theme.textMuted.color).multilineTextAlignment(.center)
    }
}
