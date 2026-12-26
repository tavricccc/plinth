import UIKit

/// The tools above the keyboard for the source of a Typst document: a row to scroll with what is hard to
/// reach on the keyboard, and the formatting of the desktop app.
final class TypstBar: UIView, EditorBar {
    /// What brackets and marks close with. They go around what is selected.
    private static let closing = [
        "$": "$", "(": ")", "[": "]", "{": "}", "\"": "\"", "*": "*", "_": "_", "<": ">",
    ]
    private static let first = ["#", "$"]
    private static let symbols = ["=", "[", "]", "(", ")", "{", "}", "\"", "*", "_", "-", "+", "\\", "@", "<", ">"]

    var theme = Theme.all[0] {
        didSet { updateColors() }
    }

    private weak var editor: NoteEditor?
    private let line = UIView()
    private let scroll = UIScrollView()
    private let row = UIStackView()
    private let dismiss: UIButton
    private var marks: [(command: Command, button: UIButton)] = []
    private var letters: [(symbol: String, button: UIButton)] = []

    init(editor: NoteEditor, pickPhoto: @escaping () -> Void) {
        self.editor = editor
        dismiss = KeyboardBar.button(KeyboardBar.image("keyboard.chevron.compact.down"), "收起鍵盤") { [weak editor] in
            editor?.textView.resignFirstResponder()
        }
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: KeyboardBar.height))
        accessibilityIdentifier = "keyboard-bar"
        for symbol in Self.first { add(symbol) }
        add(.bold, "bold", "粗體")
        add(.italic, "italic", "斜體")
        row.addArrangedSubview(headings)
        add(.bullet, "list.bullet", "項目清單")
        add(.ordered, "list.number", "編號清單")
        row.addArrangedSubview(KeyboardBar.button(KeyboardBar.image("photo"), "圖片", pickPhoto))
        for symbol in Self.symbols { add(symbol) }

        scroll.showsHorizontalScrollIndicator = false
        scroll.contentInset = UIEdgeInsets(top: 0, left: 8, bottom: 0, right: 8)
        // The keyboard would take a vertical pull on the row for one of its own.
        scroll.alwaysBounceVertical = false
        scroll.addSubview(row)
        for view in [scroll, dismiss, line] { addSubview(view) }
        for view in [scroll, dismiss, row] { view.translatesAutoresizingMaskIntoConstraints = false }
        let safe = safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            dismiss.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: -8),
            dismiss.widthAnchor.constraint(equalToConstant: 46),
            scroll.leadingAnchor.constraint(equalTo: safe.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: dismiss.leadingAnchor),
            row.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            row.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            row.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            row.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
        ])
        for view in [scroll, dismiss, row] {
            NSLayoutConstraint.activate([
                view.topAnchor.constraint(equalTo: topAnchor), view.heightAnchor.constraint(equalToConstant: KeyboardBar.height),
            ])
        }
        for view in row.arrangedSubviews { view.widthAnchor.constraint(equalToConstant: 42).isActive = true }
        updateColors()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        line.frame = CGRect(x: 0, y: 0, width: bounds.width, height: 1 / max(traitCollection.displayScale, 1))
    }

    func update(_ state: EditorState) {
        for (command, button) in marks { KeyboardBar.mark(button, isOn: state.isOn(command)) }
    }

    func reset() { scroll.contentOffset.x = -scroll.contentInset.left }

    // MARK: Buttons

    private func add(_ symbol: String) {
        let button = KeyboardBar.button(nil, symbol) { [weak self] in self?.insert(symbol) }
        letters.append((symbol, button))
        row.addArrangedSubview(button)
    }

    private func add(_ command: Command, _ symbol: String, _ title: String) {
        let button = KeyboardBar.button(KeyboardBar.image(symbol), title) { [weak editor] in editor?.perform(command) }
        marks.append((command, button))
        row.addArrangedSubview(button)
    }

    private lazy var headings: UIButton = {
        let button = KeyboardBar.button(
            // In Chinese this symbol is two characters, which are too wide.
            KeyboardBar.image("textformat.size")?.applyingSymbolConfiguration(UIImage.SymbolConfiguration(locale: Locale(identifier: "en"))),
            "標題") {}
        button.showsMenuAsPrimaryAction = true
        button.preferredMenuElementOrder = .fixed
        let levels: [(String, Command)] = [("標題 1", .heading1), ("標題 2", .heading2), ("標題 3", .heading3), ("內文", .body)]
        button.menu = UIMenu(
            children: levels.map { title, command in
                UIAction(title: title) { [weak self] _ in self?.editor?.perform(command) }
            })
        return button
    }()

    /// Types `symbol`, or puts it and what closes it around the selected text.
    private func insert(_ symbol: String) {
        guard let editor else { return }
        let text = editor.textView
        text.unmarkText()
        let range = editor.selection
        guard range.length > 0, let end = Self.closing[symbol] else { return text.insertText(symbol) }
        let selected = (editor.text as NSString).substring(with: range)
        editor.replace(range, with: symbol + selected + end)
        text.selectedRange = NSRange(location: range.location + symbol.utf16.count, length: range.length)
    }

    private func updateColors() {
        backgroundColor = theme.editorBg.ui
        line.backgroundColor = theme.border.ui
        tintColor = theme.text.ui
        let font = UIFont.monospacedSystemFont(ofSize: 19, weight: .medium)
        for (symbol, button) in letters {
            button.configuration?.attributedTitle = AttributedString(symbol, attributes: AttributeContainer([.font: font]))
        }
        for view in row.arrangedSubviews + [dismiss] {
            if let button = view as? UIButton { KeyboardBar.color(button, theme) }
        }
    }
}
