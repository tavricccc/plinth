import SwiftUI

/// Puts the text view of a note on screen, always ending at the top of the keyboard.
struct EditorView: UIViewRepresentable {
    let editor: NoteEditor
    let theme: Theme
    let textSize: Double
    /// Height of what floats above the sheet.
    var topInset: CGFloat = 0

    func makeUIView(context: Context) -> EditorContainer {
        let view = EditorContainer(editor: editor)
        updateUIView(view, context: context)
        return view
    }

    func updateUIView(_ view: EditorContainer, context: Context) {
        let scaled = UIFontMetrics(forTextStyle: .body).scaledValue(for: textSize)
        editor.setAppearance(theme: theme, size: scaled)
        view.setTopInset(topInset, animated: !context.environment.accessibilityReduceMotion)
    }
}

/// Measures of the sheet of paper that a note is written on.
enum PageMetrics {
    /// Space beside the sheet.
    static let margin: CGFloat = 8
    static let padding: CGFloat = 22
    /// Room for the handle and the marks of the blocks.
    static let trailing: CGFloat = 38
}

final class EditorContainer: UIView {
    /// Longer lines are hard to follow on an iPad.
    private static let widestPage: CGFloat = 740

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

    /// Makes room above the sheet, which follows when it is at its top.
    func setTopInset(_ inset: CGFloat, animated: Bool) {
        let text = editor.textView
        guard text.contentInset.top != inset else { return }
        let isAtTop = text.contentOffset.y <= 1 - text.adjustedContentInset.top
        func apply() {
            text.contentInset.top = inset
            text.verticalScrollIndicatorInsets.top = inset
            if isAtTop { text.contentOffset.y = -text.adjustedContentInset.top }
        }
        if animated, window != nil { UIView.animate(springDuration: 0.35, animations: apply) } else { apply() }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let margins = safeAreaInsets
        let available = bounds.width - margins.left - margins.right
        let width = min(available - 2 * PageMetrics.margin, Self.widestPage)
        let start = margins.left + (available - width) / 2
        let column = start...(start + max(width, 0))
        if editor.textView.pageColumn != column { editor.textView.pageColumn = column }
        let insets = UIEdgeInsets(
            top: 4 + PageMetrics.padding, left: column.lowerBound + PageMetrics.padding, bottom: 96,
            right: bounds.width - column.upperBound + PageMetrics.trailing)
        if editor.textView.textContainerInset != insets {
            editor.textView.textContainerInset = insets
            layoutIfNeeded()
            editor.widthChanged()
        }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        guard window != nil else { return }
        keepOpenWhenPulledDown()
        DispatchQueue.main.async { [editor] in
            editor.textView.layoutIfNeeded()
            editor.showTarget()
        }
        guard editor.wantsFocus else { return }
        editor.wantsFocus = false
        // The keyboard comes up together with the screen instead of after it.
        DispatchQueue.main.async { [editor] in editor.textView.becomeFirstResponder() }
    }

    /// A screen that grew out of a card closes when it is pulled down, which is also how one scrolls
    /// to the top and puts the keyboard away. The gestures belong to a view further up.
    private func keepOpenWhenPulledDown() {
        DispatchQueue.main.async { [weak self] in
            var view: UIView? = self
            while let current = view {
                for recognizer in current.gestureRecognizers ?? []
                where recognizer.name?.contains("ZoomInteractiveDismissSwipeDown") == true {
                    recognizer.isEnabled = false
                }
                view = current.superview
            }
        }
    }
}
