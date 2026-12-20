import UIKit

/// Buttons above the keyboard: everything that is needed while writing, without scrolling.
final class KeyboardBar: UIInputView {
    enum Action {
        case format(Command)
        case insert(Insertion)
        case photo, togglePanel, undo, redo, dismiss
    }

    var theme = Theme.all[0] {
        didSet { updateColors() }
    }

    /// The panel with all the formatting is up instead of the keyboard.
    var showsPanel = false {
        didSet {
            panel.accessibilityLabel = showsPanel ? "鍵盤" : "格式"
            panel.setImage(Self.image(showsPanel ? "keyboard" : "paintbrush"), for: .normal)
        }
    }

    private static let height: CGFloat = 58
    private let task: UIButton
    private let panel: UIButton
    private let undo: UIButton
    /// Only there in a list, where they mean something.
    private let indents: [UIButton]
    private let surface: UIVisualEffectView

    init(run: @escaping (Action) -> Void) {
        func button(_ symbol: String, _ label: String, _ action: Action) -> UIButton {
            let button = UIButton(type: .system, primaryAction: UIAction { _ in run(action) })
            button.setImage(Self.image(symbol), for: .normal)
            button.accessibilityLabel = label
            return button
        }
        panel = button("paintbrush", "格式", .togglePanel)
        task = button("checklist", "待辦", .format(.task))
        undo = button("arrow.uturn.backward", "復原", .undo)
        undo.menu = UIMenu(children: [
            UIAction(title: "重做", image: UIImage(systemName: "arrow.uturn.forward")) { _ in run(.redo) }
        ])
        indents = [
            button("decrease.indent", "減少縮排", .format(.outdent)), button("increase.indent", "縮排", .format(.indent)),
        ]
        let add = button("plus", "插入", .insert(.text))
        add.showsMenuAsPrimaryAction = true
        add.menu = UIMenu(
            children: Insertion.groups.map { group in
                UIMenu(
                    options: .displayInline,
                    children: group.filter { $0 != .text && $0 != .photo }.map { block in
                        UIAction(title: block.title, image: UIImage(systemName: block.symbol)) { _ in
                            run(.insert(block))
                        }
                    })
            })
        if #available(iOS 26.0, *) {
            surface = UIVisualEffectView(effect: UIGlassEffect(style: .regular))
        } else {
            surface = UIVisualEffectView(effect: UIBlurEffect(style: .systemThickMaterial))
        }
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: Self.height), inputViewStyle: .keyboard)
        allowsSelfSizing = true

        surface.layer.cornerRadius = 23
        surface.layer.cornerCurve = .continuous
        surface.clipsToBounds = true
        let row = UIStackView(arrangedSubviews: [add, task] + indents + [
            button("photo", "照片", .photo),
            panel,
            undo,
            button("keyboard.chevron.compact.down", "收起鍵盤", .dismiss),
        ])
        for button in indents { button.isHidden = true }
        row.distribution = .fillEqually
        addSubview(surface)
        surface.contentView.addSubview(row)
        for view in [surface, row] { view.translatesAutoresizingMaskIntoConstraints = false }
        let width = surface.widthAnchor.constraint(equalTo: safeAreaLayoutGuide.widthAnchor, constant: -16)
        width.priority = .defaultHigh
        NSLayoutConstraint.activate([
            heightAnchor.constraint(equalToConstant: Self.height),
            width,
            surface.widthAnchor.constraint(lessThanOrEqualToConstant: 620),
            surface.centerXAnchor.constraint(equalTo: safeAreaLayoutGuide.centerXAnchor),
            surface.topAnchor.constraint(equalTo: topAnchor, constant: 4),
            surface.heightAnchor.constraint(equalToConstant: 46),
            row.leadingAnchor.constraint(equalTo: surface.contentView.leadingAnchor, constant: 4),
            row.trailingAnchor.constraint(equalTo: surface.contentView.trailingAnchor, constant: -4),
            row.topAnchor.constraint(equalTo: surface.contentView.topAnchor),
            row.bottomAnchor.constraint(equalTo: surface.contentView.bottomAnchor),
        ])
        updateColors()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// Shows what applies at the caret.
    func update(_ state: EditorState) {
        mark(task, isOn: state.isOn(.task))
        // Held down, it also takes back what was undone.
        undo.isEnabled = state.canUndo || state.canRedo
        let isInList = !state.kinds.isDisjoint(with: [.bullet, .ordered, .task])
        guard indents[0].isHidden == isInList else { return }
        let change = {
            for button in self.indents {
                button.isHidden = !isInList
                button.alpha = isInList ? 1 : 0
            }
            self.layoutIfNeeded()
        }
        if window == nil || UIAccessibility.isReduceMotionEnabled {
            change()
        } else {
            UIView.animate(springDuration: 0.28, bounce: 0.1, animations: change)
        }
    }

    private func mark(_ button: UIButton, isOn: Bool) {
        button.backgroundColor = isOn ? theme.accent.soft : .clear
        button.tintColor = isOn ? theme.accent.text : theme.text.ui
        button.layer.cornerRadius = 12
        button.accessibilityTraits = isOn ? [.button, .selected] : .button
    }

    private func updateColors() {
        tintColor = theme.text.ui
        task.tintColor = task.accessibilityTraits.contains(.selected) ? theme.accent.text : theme.text.ui
    }

    private static func image(_ symbol: String) -> UIImage? {
        UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 17, weight: .medium))
    }
}
