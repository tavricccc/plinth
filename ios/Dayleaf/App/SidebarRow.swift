import SwiftUI

/// One place to go to. The one on screen is a piece of the paper beside it.
struct SidebarRow: View {
    let title: String
    /// Only the places have one; notes are known by their names.
    var symbol: String?
    /// How much there is to do; nothing is said about none.
    var count = 0
    var isOn = false
    let open: () -> Void

    @Environment(\.theme) private var theme

    var body: some View {
        Button(action: open) {
            HStack(spacing: 11) {
                if let symbol {
                    Image(systemName: symbol).font(.system(size: 16, weight: .regular)).frame(width: 22)
                        .foregroundStyle(isOn ? theme.accent.text.color : theme.textMuted.color)
                }
                Text(title).interfaceFont(15, bold: isOn, style: .subheadline)
                    .foregroundStyle(theme.text.color)
                    .lineLimit(1)
                Spacer(minLength: 0)
                if count > 0 {
                    Text(count.formatted()).interfaceFont(13, style: .footnote).foregroundStyle(theme.textMuted.color)
                }
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 44)
            .background {
                if isOn {
                    Leaf.row.fill(theme.editorBg.color)
                        .shadow(color: .black.opacity(theme.dark ? 0.25 : 0.06), radius: 2, y: 1)
                }
            }
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.98))
        .contentShape([.hoverEffect, .contextMenuPreview, .dragPreview], Leaf.row)
        .hoverEffect(.highlight)
        .accessibilityLabel(title)
        .accessibilityValue(count > 0 ? count.formatted() : "")
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// What the rows below have in common.
struct SidebarHeading: View {
    let title: String
    @Environment(\.theme) private var theme

    var body: some View {
        Text(title).interfaceFont(13, style: .footnote).foregroundStyle(theme.textMuted.color)
            .padding(.leading, 12)
            .frame(minHeight: 32)
            .padding(.top, 14)
            .accessibilityAddTraits(.isHeader)
    }
}
