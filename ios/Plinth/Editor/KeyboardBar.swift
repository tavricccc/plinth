import UIKit

/// Row of formatting buttons above the keyboard.
final class KeyboardBar: UIInputView {
    enum Action {
        case format(Command)
        case photo, undo, redo, dismiss
    }

    var theme = Theme.all[0] {
        didSet { updateColors() }
    }

    private let run: (Action) -> Void
    private var toggles: [(button: UIButton, kinds: Set<Span.Kind>)] = []
    private let undo: UIButton
    private let redo: UIButton
    private let line = UIView()

    init(run: @escaping (Action) -> Void) {
        self.run = run
        undo = Self.button("arrow.uturn.backward", "復原") { run(.undo) }
        redo = Self.button("arrow.uturn.forward", "重做") { run(.redo) }
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 46), inputViewStyle: .keyboard)
        allowsSelfSizing = true

        let heading = Self.button("textformat.size", "標題") {}
        heading.showsMenuAsPrimaryAction = true
        let levels: [(String, Command)] = [
            ("標題 1", .heading1), ("標題 2", .heading2), ("標題 3", .heading3), ("內文", .body),
        ]
        heading.menu = UIMenu(
            children: levels.map { title, command in
                UIAction(title: title) { _ in run(.format(command)) }
            })

        func format(_ symbol: String, _ label: String, _ command: Command, _ kinds: Set<Span.Kind> = [])
            -> UIButton
        {
            let button = Self.button(symbol, label) { run(.format(command)) }
            if !kinds.isEmpty { toggles.append((button, kinds)) }
            return button
        }
        toggles.append((heading, [.heading]))
        let buttons = [
            heading,
            format("bold", "粗體", .bold, [.strong]),
            format("checklist", "待辦", .task, [.task]),
            format("list.bullet", "項目清單", .bullet, [.bullet]),
            format("list.number", "編號清單", .ordered, [.ordered]),
            format("decrease.indent", "減少縮排", .outdent),
            format("increase.indent", "縮排", .indent),
            Self.button("photo", "插入照片") { run(.photo) },
            format("link", "連結", .link, [.link]),
            format("text.quote", "引用", .quote, [.quote]),
            format("italic", "斜體", .italic, [.emphasis]),
            format("strikethrough", "刪除線", .strike, [.strike]),
            format("highlighter", "螢光標記", .highlight, [.highlight]),
            format("chevron.left.forwardslash.chevron.right", "程式碼", .code, [.code, .codeBlock]),
            undo,
            redo,
        ]

        let row = UIStackView(arrangedSubviews: buttons)
        let scroll = UIScrollView()
        scroll.showsHorizontalScrollIndicator = false
        scroll.addSubview(row)
        let dismiss = Self.button("keyboard.chevron.compact.down", "收起鍵盤") { run(.dismiss) }
        for view in [scroll, dismiss, line] { addSubview(view) }
        for view in [scroll, row, dismiss, line] {
            view.translatesAutoresizingMaskIntoConstraints = false
        }
        NSLayoutConstraint.activate([
            heightAnchor.constraint(equalToConstant: 46),
            scroll.leadingAnchor.constraint(equalTo: safeAreaLayoutGuide.leadingAnchor),
            scroll.topAnchor.constraint(equalTo: topAnchor),
            scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
            scroll.trailingAnchor.constraint(equalTo: line.leadingAnchor),
            row.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor, constant: 6),
            row.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor, constant: -6),
            row.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            row.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            row.heightAnchor.constraint(equalTo: scroll.frameLayoutGuide.heightAnchor),
            line.widthAnchor.constraint(equalToConstant: 1),
            line.heightAnchor.constraint(equalToConstant: 22),
            line.centerYAnchor.constraint(equalTo: centerYAnchor),
            line.trailingAnchor.constraint(equalTo: dismiss.leadingAnchor),
            dismiss.trailingAnchor.constraint(equalTo: safeAreaLayoutGuide.trailingAnchor, constant: -4),
            dismiss.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
        updateColors()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// Shows what applies at the caret.
    func update(active: Set<Span.Kind>, undoManager: UndoManager?) {
        for (button, kinds) in toggles {
            let isOn = !active.isDisjoint(with: kinds)
            button.tintColor = isOn ? theme.accent.ui : theme.text.ui
            button.accessibilityTraits = isOn ? [.button, .selected] : .button
        }
        undo.isEnabled = undoManager?.canUndo ?? false
        redo.isEnabled = undoManager?.canRedo ?? false
    }

    private func updateColors() {
        tintColor = theme.text.ui
        line.backgroundColor = theme.border.ui
        for (button, _) in toggles { button.tintColor = theme.text.ui }
    }

    private static func button(
        _ symbol: String, _ label: String, _ action: @escaping () -> Void
    ) -> UIButton {
        let button = UIButton(type: .system, primaryAction: UIAction { _ in action() })
        button.setImage(
            UIImage(
                systemName: symbol,
                withConfiguration: UIImage.SymbolConfiguration(pointSize: 17, weight: .regular)),
            for: .normal)
        button.accessibilityLabel = label
        button.widthAnchor.constraint(equalToConstant: 44).isActive = true
        button.heightAnchor.constraint(equalToConstant: 44).isActive = true
        return button
    }
}
