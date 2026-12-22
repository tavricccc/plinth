import SwiftUI

/// Everything a block can be, in front of the note: the kinds of text on top, lists and how deep they
/// are, and what stands out. What applies is filled.
struct FormatPanel: View {
    let state: EditorState
    let run: (Command) -> Void
    let close: () -> Void
    @Environment(\.theme) private var theme
    @State private var pull: CGFloat = 0

    var body: some View {
        VStack(spacing: 8) {
            Capsule().fill(theme.ink.opacity(0.18)).frame(width: 36, height: 4)
                .frame(maxWidth: .infinity, minHeight: 18)
                .contentShape(.rect)
                .onTapGesture(perform: close)
                .accessibilityElement()
                .accessibilityLabel("關閉格式")
                .accessibilityAddTraits(.isButton)
            HStack(spacing: 0) {
                kind(.heading1, "標題 1", 19)
                kind(.heading2, "標題 2", 17)
                kind(.heading3, "標題 3", 15)
                divider
                kind(.body, "內文", 15.5, isBold: false)
            }
            HStack(spacing: 6) {
                tile(.task, "待辦") { symbol("checkmark.square") }
                tile(.bullet, "項目清單") { symbol("list.bullet") }
                tile(.ordered, "編號清單") { symbol("list.number") }
                tile(.outdent, "減少縮排") { symbol("decrease.indent") }.padding(.leading, 6)
                tile(.indent, "縮排") { symbol("increase.indent") }
            }
            HStack(spacing: 6) {
                tile(.quote, "引用") {
                    named("引用") { Capsule().frame(width: ListMetrics.quoteBar, height: 20) }
                }
                tile(.callout, "提示框") { named("提示框") { symbol("lightbulb") } }
                tile(.codeBlock, "程式碼") { named("程式碼") { symbol("chevron.left.forwardslash.chevron.right", 14) } }
            }
        }
        .padding([.horizontal, .bottom], 12)
        .padding(.top, 2)
        .floating(theme, radius: 26)
        .offset(y: max(0, pull))
        .gesture(
            DragGesture().onChanged { pull = $0.translation.height }.onEnded { drag in
                if drag.predictedEndTranslation.height > 90 { close() }
                withAnimation(.glide) { pull = 0 }
            })
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("format")
    }

    private var divider: some View {
        Rectangle().fill(theme.ink.opacity(0.14)).frame(width: 1, height: 26)
    }

    private func symbol(_ name: String, _ size: CGFloat = 18) -> some View {
        Image(systemName: name).font(.system(size: size, weight: .medium))
    }

    private func named(_ title: String, @ViewBuilder _ icon: () -> some View) -> some View {
        HStack(spacing: 8) {
            icon()
            Text(title).font(.interface(15, style: .subheadline)).lineLimit(1).minimumScaleFactor(0.8)
        }
    }

    /// A kind of text, written the way it looks.
    private func kind(_ command: Command, _ title: String, _ size: CGFloat, isBold: Bool = true) -> some View {
        button(command, title, radius: 14) { isOn in
            Text(title).font(.document(size, bold: isBold))
                .frame(maxWidth: .infinity, minHeight: 48)
                .background(isOn ? theme.accent.soft.color : .clear, in: .rect(cornerRadius: 14))
                .overlay {
                    if isOn { RoundedRectangle(cornerRadius: 14).strokeBorder(theme.accent.fill.color, lineWidth: 1.5) }
                }
        }
    }

    private func tile(_ command: Command, _ title: String, @ViewBuilder _ label: () -> some View) -> some View {
        let label = label()
        return button(command, title, radius: 14) { isOn in
            label.frame(maxWidth: .infinity, minHeight: 48)
                .background(
                    isOn ? theme.accent.soft.color : theme.ink.opacity(theme.dark ? 0.11 : 0.06), in: .rect(cornerRadius: 14))
        }
    }

    private func button(
        _ command: Command, _ title: String, radius: CGFloat, @ViewBuilder _ label: @escaping (Bool) -> some View
    ) -> some View {
        let isOn = state.isOn(command)
        return Button { run(command) } label: {
            label(isOn)
                .foregroundStyle(isOn ? theme.accent.text.color : theme.ink)
                .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.94))
        .animation(.quick, value: isOn)
        .accessibilityLabel(title)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}
