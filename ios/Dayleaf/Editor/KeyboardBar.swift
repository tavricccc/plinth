import UIKit
import UniformTypeIdentifiers

/// Tools above the keyboard, as the view around the editor needs them.
@MainActor
protocol EditorBar: AnyObject {
    var theme: Theme { get set }
    /// Shows what applies at the caret.
    func update(_ state: EditorState)
    /// Starts over when writing begins.
    func reset()
}

/// The tools above the keyboard: a strip of the paper that the keyboard stands on. It belongs to the
/// editor instead of the keyboard, so that it is there whenever something is being written.
///
/// While words are selected it changes them; otherwise it changes the block and puts things in.
final class KeyboardBar: UIView, EditorBar {
    enum Action {
        case format(Command)
        case insert(Insertion)
        /// Opens the panel with everything a block can be.
        case styles
        case dismiss
    }

    static let height: CGFloat = 48

    var theme = Theme.all[0] {
        didSet { updateColors() }
    }

    /// Takes what is pasted.
    var onPaste: ([NSItemProvider]) -> Void = { _ in }

    private let run: (Action) -> Void
    private let line = UIView()
    private let row = UIStackView()
    private let words = UIStackView()
    private let task: UIButton
    private let rule: UIButton
    /// In a list they take the place of the divider, which means nothing there.
    private let indents: [UIButton]
    private let styles: UIButton
    /// Leads from the tools for words to the others, unless words are selected.
    private let back: UIButton
    private var isForWords = false
    private var marks: [(command: Command, button: UIButton)] = []
    private let target = PasteTarget()
    private var paste: UIPasteControl?

    init(run: @escaping (Action) -> Void) {
        self.run = run
        func button(_ symbol: String, _ label: String, _ action: Action) -> UIButton {
            Self.button(Self.image(symbol), label) { run(action) }
        }
        styles = Self.button(nil, "格式") { run(.styles) }
        task = button("checklist", "待辦", .format(.task))
        rule = button("minus", "分隔線", .insert(.rule))
        indents = [
            button("decrease.indent", "減少縮排", .format(.outdent)), button("increase.indent", "縮排", .format(.indent)),
        ]
        back = Self.button(nil, "") {}
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: Self.height))
        accessibilityIdentifier = "keyboard-bar"

        let inline = Self.button(Self.image("ellipsis")?.turned, "文字樣式") { [weak self] in self?.show(words: true) }
        back.configuration?.image = Self.image("chevron.left")
        back.accessibilityLabel = "返回"
        back.addAction(UIAction { [weak self] _ in self?.show(words: false) }, for: .primaryActionTriggered)
        words.addArrangedSubview(back)
        let add = Self.button(Self.image("plus"), "插入") {}
        add.showsMenuAsPrimaryAction = true
        add.preferredMenuElementOrder = .fixed
        add.menu = UIMenu(
            children: Insertion.groups.map { group in
                UIMenu(
                    options: .displayInline,
                    // What a line can become is chosen under 格式, and the divider has a button.
                    children: group.filter { ![.text, .heading, .task, .rule].contains($0) }.map { block in
                        UIAction(title: block.title, image: UIImage(systemName: block.symbol)) { _ in run(.insert(block)) }
                    })
            })
        for view in [styles, inline, task, rule] + indents + [add] { row.addArrangedSubview(view) }
        row.addArrangedSubview(button("keyboard.chevron.compact.down", "收起鍵盤", .dismiss))
        for command in Command.inline {
            let button = button(command.symbol, command.title, .format(command))
            marks.append((command, button))
            words.addArrangedSubview(button)
        }
        words.addArrangedSubview(button("keyboard.chevron.compact.down", "收起鍵盤", .dismiss))
        for button in indents { button.isHidden = true }
        words.isHidden = true
        target.receive = { [weak self] in self?.onPaste($0) }
        addSubview(target)
        addSubview(line)
        for stack in [row, words] {
            stack.distribution = .fillEqually
            stack.translatesAutoresizingMaskIntoConstraints = false
            addSubview(stack)
            let wide = stack.widthAnchor.constraint(equalTo: safeAreaLayoutGuide.widthAnchor, constant: -20)
            wide.priority = .defaultHigh
            NSLayoutConstraint.activate([
                wide, stack.widthAnchor.constraint(lessThanOrEqualToConstant: 700),
                stack.centerXAnchor.constraint(equalTo: safeAreaLayoutGuide.centerXAnchor),
                stack.topAnchor.constraint(equalTo: topAnchor), stack.heightAnchor.constraint(equalToConstant: Self.height),
            ])
        }
        updateColors()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        let width = 1 / max(traitCollection.displayScale, 1)
        line.frame = CGRect(x: 0, y: 0, width: bounds.width, height: width)
    }

    /// Shows what applies at the caret.
    func update(_ state: EditorState) {
        Self.mark(task, isOn: state.isOn(.task))
        for (command, button) in marks { Self.mark(button, isOn: state.isOn(command)) }
        let isInList = !state.kinds.isDisjoint(with: [.bullet, .ordered, .task])
        if indents[0].isHidden == isInList {
            for button in indents { button.isHidden = !isInList }
            rule.isHidden = isInList
        }
        hasSelection = state.hasSelection
    }

    private var hasSelection = false {
        didSet {
            guard hasSelection != oldValue else { return }
            isForWords = false
            showRow()
        }
    }

    private func show(words isOn: Bool) {
        isForWords = isOn
        UIView.transition(with: self, duration: 0.18, options: [.transitionCrossDissolve, .allowUserInteraction]) {
            self.showRow()
        }
    }

    private func showRow() {
        back.isHidden = hasSelection
        words.isHidden = !(hasSelection || isForWords)
        row.isHidden = !words.isHidden
    }

    /// Starts over with the tools for blocks.
    func reset() {
        isForWords = false
        showRow()
    }

    static func mark(_ button: UIButton, isOn: Bool) {
        guard button.isSelected != isOn else { return }
        button.isSelected = isOn
        button.accessibilityTraits = isOn ? [.button, .selected] : .button
        button.setNeedsUpdateConfiguration()
    }

    private func updateColors() {
        backgroundColor = theme.editorBg.ui
        line.backgroundColor = theme.border.ui
        tintColor = theme.text.ui
        styles.configuration?.attributedTitle = AttributedString(
            "格式", attributes: AttributeContainer([.font: UIFont.document(17, bold: true)]))
        for view in row.arrangedSubviews + words.arrangedSubviews {
            guard let button = view as? UIButton else { continue }
            Self.color(button, theme)
        }
        makePaste()
    }

    static func color(_ button: UIButton, _ theme: Theme) {
        button.configurationUpdateHandler = { button in
            let isOn = button.isSelected
            button.configuration?.baseForegroundColor = isOn ? theme.accent.text : theme.text.ui
            (button.configuration?.background.customView as? LeafView)?.fill = isOn
                ? theme.accent.soft : button.isHighlighted ? theme.text.ui.withAlphaComponent(0.08) : .clear
        }
        button.setNeedsUpdateConfiguration()
    }

    /// The button of the system may read the clipboard without asking. Its colors are fixed once it
    /// is made.
    private func makePaste() {
        paste?.removeFromSuperview()
        let look = UIPasteControl.Configuration()
        look.displayMode = .iconOnly
        look.baseBackgroundColor = theme.editorBg.ui
        look.baseForegroundColor = theme.text.ui
        look.cornerRadius = Leaf.small.large
        look.cornerStyle = .fixed
        let control = UIPasteControl(configuration: look)
        control.target = target
        // The system paints over its icon when that no longer fits.
        control.maximumContentSizeCategory = .extraExtraLarge
        paste = control
        row.insertArrangedSubview(control, at: row.arrangedSubviews.count - 1)
    }

    static func button(_ image: UIImage?, _ label: String, _ action: @escaping () -> Void) -> UIButton {
        var look = UIButton.Configuration.plain()
        look.image = image
        look.contentInsets = .zero
        look.background.customView = LeafView(.small)
        look.background.backgroundInsets = NSDirectionalEdgeInsets(top: 5, leading: 2, bottom: 5, trailing: 2)
        look.titleLineBreakMode = .byClipping
        let button = UIButton(configuration: look, primaryAction: UIAction { _ in action() })
        button.accessibilityLabel = label
        return button
    }

    static func image(_ symbol: String) -> UIImage? {
        UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 18, weight: .medium))
    }
}

/// Receives what the paste button hands over.
private final class PasteTarget: UIView {
    var receive: ([NSItemProvider]) -> Void = { _ in }

    init() {
        super.init(frame: .zero)
        isHidden = true
        pasteConfiguration = UIPasteConfiguration(
            acceptableTypeIdentifiers: [UTType.image, .url, .plainText].map(\.identifier))
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func paste(itemProviders: [NSItemProvider]) { receive(itemProviders) }
}

private extension UIImage {
    /// Standing instead of lying.
    var turned: UIImage {
        let side = CGSize(width: size.height, height: size.width)
        return UIGraphicsImageRenderer(size: side).image { context in
            context.cgContext.translateBy(x: side.width / 2, y: side.height / 2)
            context.cgContext.rotate(by: .pi / 2)
            draw(in: CGRect(x: -size.width / 2, y: -size.height / 2, width: size.width, height: size.height))
        }.withRenderingMode(.alwaysTemplate)
    }
}

extension Command {
    /// Formatting of single words.
    static let inline: [Command] = [.bold, .italic, .strike, .highlight, .code, .link]

    var title: String {
        switch self {
        case .bold: "粗體"
        case .italic: "斜體"
        case .strike: "刪除線"
        case .highlight: "螢光標記"
        case .code: "行內程式碼"
        case .link: "連結"
        default: ""
        }
    }

    var symbol: String {
        switch self {
        case .bold: "bold"
        case .italic: "italic"
        case .strike: "strikethrough"
        case .highlight: "highlighter"
        case .code: "curlybraces"
        case .link: "link"
        default: ""
        }
    }
}
