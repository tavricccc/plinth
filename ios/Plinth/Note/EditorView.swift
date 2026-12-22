import SwiftUI

/// Puts the text view of a note on screen, always ending at the top of the keyboard.
struct EditorView: UIViewRepresentable {
    let editor: NoteEditor
    let theme: Theme
    let textSize: Double
    /// Height of what floats above the sheet.
    var topInset: CGFloat = 0
    /// Stands on the sheet above the text and scrolls with it.
    var header: AnyView?

    func makeUIView(context: Context) -> EditorContainer {
        let view = EditorContainer(editor: editor)
        updateUIView(view, context: context)
        return view
    }

    func updateUIView(_ view: EditorContainer, context: Context) {
        let scaled = UIFontMetrics(forTextStyle: .body).scaledValue(for: textSize)
        editor.setAppearance(theme: theme, size: scaled)
        view.setHeader(header)
        view.setTopInset(topInset, animated: !context.environment.accessibilityReduceMotion)
    }
}

/// Measures of the sheet of paper that a note is written on.
enum PageMetrics {
    /// Space beside the sheet.
    static let margin: CGFloat = 8
    static let padding: CGFloat = 22
    static let radius: CGFloat = 22
    /// How far the sheet goes on below the text: further than one can pull it up.
    static let overhang: CGFloat = 1200
    /// Room for the handle and the marks of the blocks.
    static let trailing: CGFloat = 30
    /// Middle of the handle and the marks, from the edge of the sheet.
    static let marks: CGFloat = 20
}

final class EditorContainer: UIView {
    /// Longer lines are hard to follow on an iPad.
    private static let widestPage: CGFloat = 740

    private let editor: NoteEditor
    /// Paper below the tools of the keyboard, which shows around its round corners.
    private let dock = UIView()
    private var writing: [NSLayoutConstraint] = []
    private var reading: [NSLayoutConstraint] = []
    private var header: UIHostingController<AnyView>?
    private var headerHeight: CGFloat = 0 {
        didSet { if headerHeight != oldValue { setNeedsLayout() } }
    }

    init(editor: NoteEditor) {
        self.editor = editor
        super.init(frame: .zero)
        let text = editor.textView
        addSubview(text)
        let bar = text.bar
        addSubview(dock)
        addSubview(bar)
        for view in [text, dock, bar] { view.translatesAutoresizingMaskIntoConstraints = false }
        keyboardLayoutGuide.usesBottomSafeArea = false
        keyboardLayoutGuide.keyboardDismissPadding = KeyboardBar.height
        // Without a keyboard on screen the tools stand above the home indicator.
        let onKeyboard = bar.bottomAnchor.constraint(equalTo: keyboardLayoutGuide.topAnchor)
        onKeyboard.priority = .defaultHigh
        writing = [
            onKeyboard, bar.bottomAnchor.constraint(lessThanOrEqualTo: safeAreaLayoutGuide.bottomAnchor),
            text.bottomAnchor.constraint(equalTo: bar.topAnchor),
        ]
        reading = [
            bar.topAnchor.constraint(equalTo: bottomAnchor),
            text.bottomAnchor.constraint(equalTo: keyboardLayoutGuide.topAnchor),
        ]
        NSLayoutConstraint.activate([
            text.topAnchor.constraint(equalTo: topAnchor),
            text.leadingAnchor.constraint(equalTo: leadingAnchor),
            text.trailingAnchor.constraint(equalTo: trailingAnchor),
            bar.leadingAnchor.constraint(equalTo: leadingAnchor), bar.trailingAnchor.constraint(equalTo: trailingAnchor),
            bar.heightAnchor.constraint(equalToConstant: KeyboardBar.height),
            dock.leadingAnchor.constraint(equalTo: leadingAnchor), dock.trailingAnchor.constraint(equalTo: trailingAnchor),
            dock.topAnchor.constraint(equalTo: bar.topAnchor), dock.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        let isWriting = text.isFirstResponder
        NSLayoutConstraint.activate(isWriting ? writing : reading)
        bar.accessibilityElementsHidden = !isWriting
        text.onWriting = { [weak self] in self?.showTools($0) }
        text.onTheme = { [weak self] in self?.dock.backgroundColor = $0.editorBg.ui }
        dock.backgroundColor = editor.theme.editorBg.ui
    }

    /// The tools come and go together with the keyboard, which lays out this view as it moves.
    private func showTools(_ isShown: Bool) {
        editor.textView.bar.accessibilityElementsHidden = !isShown
        if isShown { editor.textView.bar.reset() }
        guard (writing.first?.isActive == true) != isShown else { return }
        NSLayoutConstraint.deactivate(isShown ? reading : writing)
        NSLayoutConstraint.activate(isShown ? writing : reading)
        guard window != nil else { return }
        UIView.animate(springDuration: 0.38, bounce: 0) { self.layoutIfNeeded() }
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func setHeader(_ view: AnyView?) {
        guard let view else { return }
        let measured = AnyView(
            view.fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { [weak self] in self?.headerHeight = $0 }
                .frame(maxHeight: .infinity, alignment: .top))
        if let header {
            header.rootView = measured
            return
        }
        let host = UIHostingController(rootView: measured)
        host.view.backgroundColor = .clear
        host.safeAreaRegions = []
        header = host
        editor.textView.header = host.view
        editor.textView.addSubview(host.view)
    }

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
            top: 4 + PageMetrics.padding + headerHeight, left: column.lowerBound + PageMetrics.padding, bottom: 96,
            right: bounds.width - column.upperBound + PageMetrics.trailing)
        header?.view.frame = CGRect(
            x: column.lowerBound + PageMetrics.padding, y: 4 + PageMetrics.padding,
            width: max(0, width - 2 * PageMetrics.padding), height: max(headerHeight, 1))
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
