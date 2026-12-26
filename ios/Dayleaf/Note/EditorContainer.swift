import SwiftUI

final class EditorContainer: UIView {
    private let editor: NoteEditor
    /// Paper below the tools of the keyboard, which shows around its round corners.
    private let dock = UIView()
    /// Paper below the text view while that ends above the bar for looking something up.
    private let floor = UIView()
    private var writing: [NSLayoutConstraint] = []
    private var reading: [NSLayoutConstraint] = []
    /// While something is looked up, the keyboard belongs to the bar for that.
    private var finding: [NSLayoutConstraint] = []
    private var header: UIHostingController<AnyView>?
    private var headerHeight: CGFloat = 0 {
        didSet { if headerHeight != oldValue { setNeedsLayout() } }
    }

    /// Width of the page when the editor last heard of it.
    private var lineWidth: CGFloat = 0

    init(editor: NoteEditor) {
        self.editor = editor
        super.init(frame: .zero)
        let text = editor.textView
        addSubview(floor)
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
        // Without a keyboard its guide may end above the home indicator, where the sheet goes on.
        reading = [bar.topAnchor.constraint(equalTo: bottomAnchor), text.bottomAnchor.constraint(equalTo: bottomAnchor)]
        finding = [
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
        NSLayoutConstraint.activate(isWriting ? writing : editor.state.isFinding ? finding : reading)
        bar.accessibilityElementsHidden = !isWriting
        text.onWriting = { [weak self] in self?.showTools($0) }
        text.onFinding = { [weak self] in self?.arrange() }
        text.onTheme = { [weak self] theme in
            self?.dock.backgroundColor = theme.editorBg.ui
            self?.floor.backgroundColor = theme.editorBg.ui
        }
        floor.backgroundColor = editor.theme.editorBg.ui
        dock.backgroundColor = editor.theme.editorBg.ui
    }

    /// The tools come and go together with the keyboard, which lays out this view as it moves.
    private func showTools(_ isShown: Bool) {
        editor.textView.bar.accessibilityElementsHidden = !isShown
        if isShown { editor.textView.bar.reset() }
        arrange()
    }

    private func arrange() {
        let wanted = editor.textView.isFirstResponder ? writing : editor.state.isFinding ? finding : reading
        guard wanted.first?.isActive != true else { return }
        NSLayoutConstraint.deactivate(writing + reading + finding)
        NSLayoutConstraint.activate(wanted)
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
        // That of the view this text was in before.
        editor.textView.header?.removeFromSuperview()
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
        let place = lineWidth > 0 && editor.textView.frame.width != bounds.width ? editor.place : nil
        super.layoutSubviews()
        // The constraints may follow only in the next round, too late for what depends on the width.
        if editor.textView.frame.width != bounds.width {
            editor.textView.frame.size.width = bounds.width
        }
        let margins = safeAreaInsets
        let available = bounds.width - margins.left - margins.right
        let width = min(available - 2 * PageMetrics.margin, PageMetrics.widest)
        let start = margins.left + (available - width) / 2
        let column = start...(start + max(width, 0))
        if editor.textView.pageColumn != column { editor.textView.pageColumn = column }
        let end = editor.textView.frame.maxY
        floor.frame = CGRect(x: start, y: end, width: max(width, 0), height: max(0, bounds.height - end))
        let insets = UIEdgeInsets(
            top: 4 + PageMetrics.padding + headerHeight, left: column.lowerBound + PageMetrics.padding, bottom: 96,
            right: bounds.width - column.upperBound + PageMetrics.padding)
        header?.view.frame = CGRect(
            x: column.lowerBound + PageMetrics.padding, y: 4 + PageMetrics.padding,
            width: max(0, width - 2 * PageMetrics.padding), height: max(headerHeight, 1))
        // Below the widest page the space beside it is always the same.
        if editor.textView.textContainerInset != insets || lineWidth != width {
            editor.textView.textContainerInset = insets
            lineWidth = width
            layoutIfNeeded()
            editor.widthChanged()
        }
        if let place { editor.show(place) }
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
