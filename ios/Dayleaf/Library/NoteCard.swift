import SwiftUI

/// A note as a card: its name, how it begins, and when it was changed.
struct NoteCard: View {
    let note: Note
    var isPinned = false
    /// Set while things are being chosen.
    var isChosen: Bool?
    var zoom: Namespace.ID?
    @Environment(\.theme) private var theme
    /// Grows with the text, so that as much of it fits.
    @ScaledMetric(relativeTo: .subheadline) private var height: CGFloat = 164

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(note.name).interfaceFont(16, bold: true, style: .headline).foregroundStyle(theme.text.color)
                .lineLimit(2)
            Text(note.excerpt).interfaceFont(13, style: .footnote).lineSpacing(3)
                .foregroundStyle(theme.textMuted.color)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .clipped()
                .mask {
                    LinearGradient(
                        stops: [.init(color: .black, location: 0.65), .init(color: .clear, location: 1)],
                        startPoint: .top, endPoint: .bottom)
                }
            HStack(spacing: 6) {
                Text(note.modified.listLabel).lineLimit(1)
                Spacer(minLength: 0)
                if let isChosen {
                    SelectionDot(isOn: isChosen).transition(.scale.combined(with: .opacity))
                } else if isPinned {
                    Image(systemName: "pin.fill").imageScale(.small)
                        .accessibilityLabel("已釘選")
                        .transition(.scale.combined(with: .opacity))
                }
            }
            .interfaceFont(13, style: .footnote)
            .foregroundStyle(theme.textMuted.color)
            .frame(minHeight: 18)
        }
        .multilineTextAlignment(.leading)
        .padding(16)
        .frame(height: height)
        .background(isChosen == true ? theme.accent.soft.color : theme.panel, in: Leaf.card)
        .zoomSource(note.id, in: zoom)
        .contentShape(Leaf.card)
    }
}

/// A folder above the cards.
struct FolderChip: View {
    let name: String
    let symbol: String
    let count: Int
    /// Set while things are being chosen.
    var isChosen: Bool?
    /// Something is about to be dropped on it.
    var isTarget = false
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 8) {
            if let isChosen {
                SelectionDot(isOn: isChosen).transition(.scale.combined(with: .opacity))
            } else {
                Image(systemName: symbol).font(.system(size: 15, weight: .regular))
            }
            Text(name).lineLimit(1)
            if count > 0 { Text(count.formatted()).interfaceFont(13, style: .footnote).opacity(0.7) }
        }
        .interfaceFont(15, style: .subheadline)
        .foregroundStyle(isTarget ? theme.accent.onFill.color : theme.accent.text.color)
        .padding(.horizontal, 14)
        .frame(minHeight: 42)
        .frame(maxWidth: 260)
        .fixedSize(horizontal: true, vertical: false)
        .background(isTarget ? theme.accent.fill.color : theme.accent.soft.color, in: Leaf.row)
        .contentShape(.rect.inset(by: -2))
        .animation(.quick, value: isTarget)
    }
}
