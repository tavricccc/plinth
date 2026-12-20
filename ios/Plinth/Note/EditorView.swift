import SwiftUI

/// Puts the text view of a note on screen, always ending at the top of the keyboard.
struct EditorView: UIViewRepresentable {
    let editor: NoteEditor
    let theme: Theme
    let textSize: Double

    func makeUIView(context: Context) -> EditorContainer {
        let view = EditorContainer(editor: editor)
        updateUIView(view, context: context)
        return view
    }

    func updateUIView(_ view: EditorContainer, context: Context) {
        let scaled = UIFontMetrics(forTextStyle: .body).scaledValue(for: textSize)
        editor.setAppearance(theme: theme, size: scaled)
        view.backgroundColor = theme.editorBg.ui
    }
}

final class EditorContainer: UIView {
    /// Longer lines are hard to follow on an iPad.
    private static let readableWidth: CGFloat = 680

    private let editor: NoteEditor

    init(editor: NoteEditor) {
        self.editor = editor
        super.init(frame: .zero)
        let text = editor.textView
        addSubview(text)
        text.translatesAutoresizingMaskIntoConstraints = false
        keyboardLayoutGuide.usesBottomSafeArea = false
        NSLayoutConstraint.activate([
            text.topAnchor.constraint(equalTo: topAnchor),
            text.leadingAnchor.constraint(equalTo: leadingAnchor),
            text.trailingAnchor.constraint(equalTo: trailingAnchor),
            text.bottomAnchor.constraint(equalTo: keyboardLayoutGuide.topAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        let margins = safeAreaInsets
        let available = bounds.width - margins.left - margins.right
        let side = max(20, (available - Self.readableWidth) / 2)
        let insets = UIEdgeInsets(
            top: 12, left: side + margins.left, bottom: 80, right: side + margins.right)
        if editor.textView.textContainerInset != insets {
            editor.textView.textContainerInset = insets
            layoutIfNeeded()
            editor.widthChanged()
        }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        guard window != nil, editor.wantsFocus else { return }
        editor.wantsFocus = false
        // The keyboard comes up together with the screen instead of after it.
        DispatchQueue.main.async { [editor] in editor.textView.becomeFirstResponder() }
    }
}
