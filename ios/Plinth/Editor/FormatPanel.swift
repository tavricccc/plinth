import SwiftUI

/// All the formatting at a glance; what applies is filled.
struct FormatPanel: View {
    let state: EditorState
    /// Formatting of single words, which needs a caret.
    var showsInline = true
    let run: (Command) -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(spacing: 8) {
            row {
                tile(.heading1, "標題 1") { Text("標題").font(.document(20, bold: true)) }
                tile(.heading2, "標題 2") { Text("標題").font(.document(17.5, bold: true)) }
                tile(.heading3, "標題 3") { Text("標題").font(.document(15.5, bold: true)) }
                tile(.body, "內文") { Text("內文").font(.document(14.5)) }
            }
            row {
                tile(.task, "待辦", "checklist")
                tile(.bullet, "項目清單", "list.bullet")
                tile(.ordered, "編號清單", "list.number")
                tile(.outdent, "減少縮排", "decrease.indent")
                tile(.indent, "縮排", "increase.indent")
            }
            row {
                labeled(.quote, "引用", "text.quote")
                labeled(.callout, "提示框", "lightbulb")
                labeled(.codeBlock, "程式碼", "chevron.left.forwardslash.chevron.right")
            }
            if showsInline {
                row {
                    tile(.bold, "粗體", "bold")
                    tile(.italic, "斜體", "italic")
                    tile(.strike, "刪除線", "strikethrough")
                    tile(.highlight, "螢光標記", "highlighter")
                    tile(.code, "行內程式碼", "curlybraces")
                    tile(.link, "連結", "link")
                }
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }

    private func row(@ViewBuilder _ content: () -> some View) -> some View {
        HStack(spacing: 8) { content() }
    }

    private func tile(_ command: Command, _ title: String, _ symbol: String) -> some View {
        tile(command, title) { Image(systemName: symbol).font(.system(size: 18, weight: .medium)) }
    }

    private func labeled(_ command: Command, _ title: String, _ symbol: String) -> some View {
        tile(command, title) {
            HStack(spacing: 7) {
                Image(systemName: symbol).font(.system(size: 15, weight: .semibold))
                Text(title).font(.subheadline.weight(.medium)).lineLimit(1).minimumScaleFactor(0.8)
            }
        }
    }

    private func tile(_ command: Command, _ title: String, @ViewBuilder _ label: () -> some View) -> some View {
        let isOn = state.isOn(command)
        return Button { run(command) } label: {
            label()
                .foregroundStyle(isOn ? theme.accent.text.color : theme.ink)
                .frame(maxWidth: .infinity, minHeight: 50)
                .background(isOn ? theme.accent.soft.color : theme.ink.opacity(theme.dark ? 0.11 : 0.06), in: .rect(cornerRadius: 13))
                .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.94))
        .animation(.quick, value: isOn)
        .accessibilityLabel(title)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The panel in the place of the keyboard.
final class FormatInputView: UIInputView {
    var theme = Theme.all[0] {
        didSet { update() }
    }

    private let state: EditorState?
    private let run: (Command) -> Void
    private let host = UIHostingController(rootView: AnyView(EmptyView()))

    init(state: EditorState?, run: @escaping (Command) -> Void) {
        self.state = state
        self.run = run
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 300), inputViewStyle: .keyboard)
        allowsSelfSizing = true
        host.view.backgroundColor = .clear
        host.view.translatesAutoresizingMaskIntoConstraints = false
        addSubview(host.view)
        NSLayoutConstraint.activate([
            host.view.topAnchor.constraint(equalTo: topAnchor, constant: 12),
            host.view.centerXAnchor.constraint(equalTo: safeAreaLayoutGuide.centerXAnchor),
            host.view.widthAnchor.constraint(lessThanOrEqualTo: safeAreaLayoutGuide.widthAnchor, constant: -24),
            host.view.widthAnchor.constraint(lessThanOrEqualToConstant: 620),
            safeAreaLayoutGuide.bottomAnchor.constraint(greaterThanOrEqualTo: host.view.bottomAnchor, constant: 10),
            heightAnchor.constraint(greaterThanOrEqualToConstant: 300),
        ])
        let wide = host.view.widthAnchor.constraint(equalToConstant: 620)
        wide.priority = .defaultHigh
        wide.isActive = true
        update()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    private func update() {
        guard let state else { return }
        host.rootView = AnyView(FormatPanel(state: state, run: run).environment(\.theme, theme))
    }
}
