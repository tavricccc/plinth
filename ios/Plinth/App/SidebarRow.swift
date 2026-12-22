import SwiftUI

/// One place to go to.
struct SidebarRow: View {
    let title: String
    let symbol: String
    var depth = 0
    /// `nil` for what has nothing in it to show.
    var isOpen: Bool?
    var isOn = false
    /// Something is about to be dropped on it.
    var isTarget = false
    var disclose: () -> Void = {}
    let open: () -> Void

    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 0) {
            Button(action: open) {
                HStack(spacing: 11) {
                    Image(systemName: symbol).font(.system(size: 15, weight: .medium)).frame(width: 22)
                        .foregroundStyle(isOn ? theme.accent.text.color : theme.textMuted.color)
                    Text(title).interfaceFont(15, bold: isOn, style: .subheadline)
                        .foregroundStyle(isOn ? theme.accent.text.color : theme.text.color)
                        .lineLimit(1)
                    Spacer(minLength: 0)
                }
                .padding(.leading, 10 + CGFloat(depth) * 16)
                .frame(minHeight: 44)
                .contentShape(.rect)
            }
            .accessibilityLabel(title)
            .accessibilityAddTraits(isOn ? .isSelected : [])
            if let isOpen {
                Button(action: disclose) {
                    Image(systemName: "chevron.right").font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(theme.textDim.color)
                        .rotationEffect(.degrees(isOpen ? 90 : 0))
                        .frame(width: 44, height: 44)
                        .contentShape(.rect)
                }
                .accessibilityLabel(isOpen ? "收合\(title)" : "展開\(title)")
            }
        }
        .buttonStyle(RowStyle())
        .background(isOn || isTarget ? theme.accent.soft.color : .clear, in: .rect(cornerRadius: 11))
        .contentShape([.hoverEffect, .contextMenuPreview, .dragPreview], .rect(cornerRadius: 11))
        .hoverEffect(.highlight)
        .animation(.quick, value: isTarget)
    }
}

/// A row that dims under the finger.
private struct RowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.55 : 1)
    }
}

/// What the rows below have in common, and a button that adds one.
struct SidebarHeading: View {
    let title: String
    var symbol: String?
    var action = ""
    var run: () -> Void = {}
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 0) {
            Text(title).interfaceFont(12, bold: true, style: .caption).foregroundStyle(theme.textMuted.color)
                .accessibilityAddTraits(.isHeader)
            Spacer(minLength: 0)
            if let symbol {
                Button(action: run) {
                    Image(systemName: symbol).font(.system(size: 13, weight: .medium)).foregroundStyle(theme.textMuted.color)
                        .frame(width: 44, height: 32)
                        .contentShape(.rect.inset(by: -6))
                        .hoverEffect(.highlight)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(action)
            }
        }
        .padding(.leading, 10)
        .frame(minHeight: 32)
        .padding(.top, 12)
    }
}
