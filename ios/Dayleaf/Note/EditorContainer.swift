import SwiftUI

final class EditorContainer: UIView {
    /// The text is at least as tall where something stands below it.
    private static let leastText: CGFloat = 120
    private static let aboveFooter: CGFloat = 20
    private static let footerMargin: CGFloat = 12

    private let editor: NoteEditor
    private var writing: [NSLayoutConstraint] = []
    private var reading: [NSLayoutConstraint] = []
    /// While something is looked up, or written elsewhere, the keyboard belongs to that.
    private var finding: [NSLayoutConstraint] = []
    /// The upper edge of the keyboard: where it said it goes (`told`). The guide of the system may stay at
    /// the end of a view from before the first keyboard, so it only leads while a finger pulls the
    /// keyboard down, which is not told.
    private let keyboard = UILayoutGuide()
    private var told: NSLayoutConstraint!
    private var isKeyboardUp = false
    private let hint = UILabel()
    private var footer: UIHostingController<AnyView>?
    private var footerHeight: CGFloat = 0 {
        didSet {
            guard footerHeight != oldValue else { return }
            setNeedsLayout()
            if sharesKeyboard, footerHeight > oldValue { showEnd() }
        }
    }
    var bottomInset = PageMetrics.bottom {
        didSet { if bottomInset != oldValue { setNeedsLayout() } }
    }

    /// The keyboard belongs to another field, and the text ends above it.
    var sharesKeyboard = false {
        didSet { if sharesKeyboard != oldValue { arrange() } }
    }

    /// Width of the page when the editor last heard of it.
    private var lineWidth: CGFloat = 0
    private var pageStart: CGFloat = 0

    init(editor: NoteEditor) {
        self.editor = editor
        super.init(frame: .zero)
        let text = editor.textView
        addSubview(text)
        let bar = text.bar
        addSubview(bar)
        for view in [text, bar] { view.translatesAutoresizingMaskIntoConstraints = false }
        keyboardLayoutGuide.usesBottomSafeArea = false
        keyboardLayoutGuide.keyboardDismissPadding = KeyboardBar.height
        addLayoutGuide(keyboard)
        told = keyboard.topAnchor.constraint(lessThanOrEqualTo: topAnchor)
        let guided = keyboard.topAnchor.constraint(equalTo: keyboardLayoutGuide.topAnchor)
        guided.priority = UILayoutPriority(999)
        // Without a keyboard on screen the tools stand above the home indicator.
        let onKeyboard = bar.bottomAnchor.constraint(equalTo: keyboard.topAnchor)
        onKeyboard.priority = .defaultHigh
        writing = [
            onKeyboard, bar.bottomAnchor.constraint(lessThanOrEqualTo: safeAreaLayoutGuide.bottomAnchor),
            text.bottomAnchor.constraint(equalTo: bar.topAnchor),
        ]
        // Without a keyboard its guide may end above the home indicator, where the text goes on.
        reading = [bar.topAnchor.constraint(equalTo: bottomAnchor), text.bottomAnchor.constraint(equalTo: bottomAnchor)]
        finding = [
            bar.topAnchor.constraint(equalTo: bottomAnchor),
            text.bottomAnchor.constraint(equalTo: keyboard.topAnchor),
        ]
        NSLayoutConstraint.activate([
            guided, keyboard.heightAnchor.constraint(equalToConstant: 0),
            keyboard.leadingAnchor.constraint(equalTo: leadingAnchor),
            keyboard.trailingAnchor.constraint(equalTo: trailingAnchor),
            text.topAnchor.constraint(equalTo: topAnchor),
            text.leadingAnchor.constraint(equalTo: leadingAnchor),
            text.trailingAnchor.constraint(equalTo: trailingAnchor),
            bar.leadingAnchor.constraint(equalTo: leadingAnchor), bar.trailingAnchor.constraint(equalTo: trailingAnchor),
            bar.heightAnchor.constraint(equalToConstant: KeyboardBar.height),
        ])
        let isWriting = text.isFirstResponder
        NSLayoutConstraint.activate(isWriting ? writing : editor.state.isFinding ? finding : reading)
        bar.accessibilityElementsHidden = !isWriting
        text.onWriting = { [weak self] in self?.showTools($0) }
        text.onFinding = { [weak self] in self?.arrange() }
        text.onLayout = { [weak self] in self?.placeBelowText() }
        hint.isUserInteractionEnabled = false
        hint.isAccessibilityElement = false
        hint.isHidden = true
        NotificationCenter.default.addObserver(
            self, selector: #selector(textEdited), name: NSTextStorage.didProcessEditingNotification,
            object: text.textStorage)
        for name in [UIResponder.keyboardWillShowNotification, UIResponder.keyboardWillChangeFrameNotification,
                     UIResponder.keyboardWillHideNotification] {
            NotificationCenter.default.addObserver(self, selector: #selector(keyboardMoves), name: name, object: nil)
        }
        text.panGestureRecognizer.addTarget(self, action: #selector(fingerMoves))
    }

    @objc private func keyboardMoves(_ notification: Notification) {
        guard let window, let info = notification.userInfo,
              let end = info[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect
        else { return }
        let place = window.screen.coordinateSpace.convert(end, to: self)
        // One that floats over the text is left to the guide.
        let isDocked = place.minY < bounds.maxY && place.maxY >= bounds.maxY - 1 && place.width >= bounds.width
        told.constant = place.minY
        isKeyboardUp = isDocked && notification.name != UIResponder.keyboardWillHideNotification
        told.isActive = isKeyboardUp
        let duration = info[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double ?? 0.25
        let curve = info[UIResponder.keyboardAnimationCurveUserInfoKey] as? UInt ?? 0
        UIView.animate(withDuration: duration, delay: 0, options: UIView.AnimationOptions(rawValue: curve << 16)) {
            self.layoutIfNeeded()
        }
    }

    /// While the keyboard is up, only a finger moves it without a word.
    @objc private func fingerMoves(_ pan: UIPanGestureRecognizer) {
        switch pan.state {
        case .began, .changed:
            if told.isActive, abs(keyboardLayoutGuide.layoutFrame.minY - told.constant) < 2 { told.isActive = false }
        default:
            // If it was let go to close, that is told first.
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                told.isActive = isKeyboardUp
            }
        }
    }

    /// Typing does not always lay out the text view.
    @objc private func textEdited() {
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            hint.isHidden = hint.text == nil || editor.textView.textStorage.length > 0
            if footer != nil { placeBelowText() }
        }
    }

    /// The tools come and go together with the keyboard, which lays out this view as it moves.
    private func showTools(_ isShown: Bool) {
        editor.textView.bar.accessibilityElementsHidden = !isShown
        if isShown { editor.textView.bar.reset() }
        arrange()
    }

    private func arrange() {
        let wanted = editor.textView.isFirstResponder ? writing : editor.state.isFinding || sharesKeyboard ? finding : reading
        guard wanted.first?.isActive != true else { return }
        NSLayoutConstraint.deactivate(writing + reading + finding)
        NSLayoutConstraint.activate(wanted)
        guard window != nil else { return }
        UIView.animate(springDuration: 0.38, bounce: 0) { self.layoutIfNeeded() }
    }

    /// What was just added below the text can be seen.
    private func showEnd() {
        layoutIfNeeded()
        let text = editor.textView
        let end = text.contentSize.height + text.adjustedContentInset.bottom - text.bounds.height
        text.setContentOffset(CGPoint(x: 0, y: max(end, -text.adjustedContentInset.top)), animated: true)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func setHint(_ text: String?, theme: Theme, size: CGFloat) {
        hint.text = text
        hint.font = .document(size)
        hint.textColor = theme.textDim.ui
        hint.isHidden = text == nil || editor.textView.textStorage.length > 0
        if text != nil, hint.superview !== editor.textView { editor.textView.addSubview(hint) }
        setNeedsLayout()
    }

    func setFooter(_ view: AnyView?) {
        guard let view else {
            guard footer != nil else { return }
            footer?.willMove(toParent: nil)
            footer?.view.removeFromSuperview()
            footer?.removeFromParent()
            footer = nil
            return setNeedsLayout()
        }
        let measured = AnyView(
            view.fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { [weak self] in self?.footerHeight = $0 }
                .frame(maxHeight: .infinity, alignment: .top))
        if let footer {
            footer.rootView = measured
            return
        }
        let host = UIHostingController(rootView: measured)
        host.view.backgroundColor = .clear
        host.safeAreaRegions = []
        footer = host
        // That of the view this text was in before.
        editor.textView.footer?.removeFromSuperview()
        editor.textView.footer = host.view
        editor.textView.addSubview(host.view)
        adoptFooter()
        setNeedsLayout()
    }

    /// Without a screen it belongs to, no menu opens in it.
    private func adoptFooter() {
        guard window != nil, let footer, footer.parent == nil else { return }
        var next: UIResponder? = self
        while let current = next, !(current is UIViewController) { next = current.next }
        guard let screen = next as? UIViewController else { return }
        screen.addChild(footer)
        footer.didMove(toParent: screen)
    }

    /// Keeps the hint at the start of the text and the footer below its end, with room for both.
    private func placeBelowText() {
        let text = editor.textView
        var insets = text.textContainerInset
        let width = text.bounds.width - insets.left - insets.right
        guard width > 0 else { return }
        if !hint.isHidden {
            let height = (hint.font.pointSize * Rhythm.line).rounded()
            hint.frame = CGRect(x: insets.left, y: insets.top, width: width, height: height)
        }
        var bottom = bottomInset
        if let footer {
            text.layoutManager.ensureLayout(for: text.textContainer)
            let used = max(
                text.layoutManager.usedRect(for: text.textContainer).maxY, text.layoutManager.extraLineFragmentRect.maxY)
            let height = max(used, Self.leastText)
            // The column of the text is narrower than what stands below it.
            let start = pageStart + Self.footerMargin
            let place = CGRect(
                x: start, y: insets.top + height + Self.aboveFooter, width: max(0, lineWidth - 2 * Self.footerMargin),
                height: max(footerHeight, 1))
            if footer.view.frame != place { footer.view.frame = place }
            bottom += height - used + Self.aboveFooter + footerHeight
        }
        guard abs(insets.bottom - bottom) > 0.5 else { return }
        insets.bottom = bottom
        text.textContainerInset = insets
    }

    /// Makes room above the text, which follows when it is at its top.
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
        let width = min(available, PageMetrics.widest)
        let start = margins.left + (available - width) / 2
        let column = start...(start + max(width, 0))
        if editor.textView.pageColumn != column { editor.textView.pageColumn = column }
        pageStart = start
        let insets = UIEdgeInsets(
            top: PageMetrics.top, left: column.lowerBound + PageMetrics.padding,
            bottom: footer == nil ? bottomInset : editor.textView.textContainerInset.bottom,
            right: bounds.width - column.upperBound + PageMetrics.padding)
        // Below the widest page the space beside it is always the same.
        if editor.textView.textContainerInset != insets || lineWidth != width {
            editor.textView.textContainerInset = insets
            lineWidth = width
            layoutIfNeeded()
            editor.widthChanged()
        }
        placeBelowText()
        if let place { editor.show(place) }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        guard window != nil else { return }
        keepOpenWhenPulledDown()
        adoptFooter()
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
