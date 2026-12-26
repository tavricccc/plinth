import UIKit
import UniformTypeIdentifiers

/// Text view of `NoteEditor`: caret, taps, pasted pictures and hardware keyboard shortcuts.
final class MarkdownTextView: UITextView {
    weak var editor: NoteEditor?
    /// The tools above the keyboard; the view around this one shows them.
    private(set) lazy var bar: UIView & EditorBar = {
        if let editor, editor.language == .typst { return TypstBar(editor: editor) { [weak self] in self?.onPickPhoto() } }
        let bar = KeyboardBar { [weak self] action in self?.run(action) }
        bar.onPaste = { [weak self] in self?.insert(pasted: $0) }
        return bar
    }()
    /// Asks for a picture to insert.
    var onPickPhoto: () -> Void = {}
    /// Saves a picture on the web in the vault; `nil` where that is not possible.
    var onKeepPicture: ((Span) -> Void)?
    /// Shows a picture on the whole screen.
    var onOpenPicture: (URL) -> Void = { _ in }

    /// Writing begins or ends.
    var onWriting: (Bool) -> Void = { _ in }
    /// Looking something up begins or ends.
    var onFinding: () -> Void = {}
    /// The text was laid out, and may end somewhere else.
    var onLayout: () -> Void = {}

    /// Where the column of the text is, with its padding; set by the view around this one, which knows how much room there is.
    var pageColumn: ClosedRange<CGFloat> = 0...0 {
        didSet { setNeedsLayout() }
    }

    /// Stands below the text, and takes the touches on it.
    weak var footer: UIView?

    private let tap = TargetTap()

    override init(frame: CGRect, textContainer: NSTextContainer?) {
        super.init(frame: frame, textContainer: textContainer)
        alwaysBounceVertical = true
        // The same as `softTopEdge` in SwiftUI.
        if #available(iOS 26.0, *) { topEdgeEffect.style = .soft }
        keyboardDismissMode = .interactive
        isFindInteractionEnabled = true
        smartDashesType = .no
        smartQuotesType = .no
        smartInsertDeleteType = .no
        // Pictures are handled in `paste`.
        allowsEditingTextAttributes = false
        tap.find = { [weak self] in self?.editor?.target(at: $0) }
        tap.isBlocked = { [weak self] in self?.editor?.suggestions.contains($0) == true }
        tap.activate = { [weak self] in self?.editor?.activate($0) }
        addGestureRecognizer(tap.recognizer)
        accessibilityIdentifier = "editor"
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// Every character counts, so the keyboard changes none.
    func writesSource() {
        autocorrectionType = .no
        spellCheckingType = .no
        autocapitalizationType = .none
        if #available(iOS 17.0, *) { inlinePredictionType = .no }
    }

    override var canBecomeFirstResponder: Bool {
        super.canBecomeFirstResponder && editor?.state.isSelecting != true
    }

    /// Nothing but scrolling reaches through what stands below the text.
    override func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
        if recognizer !== panGestureRecognizer, let footer, footer.frame.contains(recognizer.location(in: self)) {
            return false
        }
        return super.gestureRecognizerShouldBegin(recognizer)
    }

    func applyTheme(_ theme: Theme) {
        bar.theme = theme
    }

    /// The column of the text in this view.
    var pageFrame: CGRect {
        CGRect(
            x: pageColumn.lowerBound, y: 0, width: pageColumn.upperBound - pageColumn.lowerBound,
            height: max(contentSize.height, bounds.height))
    }

    /// As tall as the text: the line itself is taller, and may have a picture below it.
    override func caretRect(for position: UITextPosition) -> CGRect {
        var caret = super.caretRect(for: position)
        guard let layout = layoutManager as? MarkdownLayoutManager else { return caret }
        var line = layout.lastLine
        var top = layout.extraLineFragmentRect.minY
        let offset = offset(from: beginningOfDocument, to: position)
        let isExtra = textStorage.length == 0
            || (offset == textStorage.length && layout.extraLineFragmentTextContainer != nil)
        if !isExtra {
            let character = min(offset, textStorage.length - 1)
            var glyph = layout.glyphIndexForCharacter(at: character)
            // At a wrap, the same position is the end of one line and the start of the next.
            var range = NSRange()
            var fragment = layout.lineFragmentRect(forGlyphAt: glyph, effectiveRange: &range)
            if glyph == range.location, glyph > 0, caret.midY - textContainerInset.top < fragment.minY {
                glyph -= 1
                fragment = layout.lineFragmentRect(forGlyphAt: glyph, effectiveRange: &range)
            }
            guard let style = textStorage.attribute(.line, at: character, effectiveRange: nil) as? LineStyle
            else { return caret }
            line = style
            let start = layout.characterIndexForGlyph(at: range.location)
            let isFirst = start == 0 || textStorage.mutableString.character(at: start - 1) == 10
            top = fragment.minY + (isFirst ? style.before : 0)
        }
        let height = min(line.textSize * 1.3, max(line.height, 20)).rounded()
        caret.origin.y = textContainerInset.top + top + (line.height - height) / 2
        caret.size.height = height
        return caret
    }

    /// Target for taps on a picture, which would put the caret beside it otherwise.
    private final class PictureButton: UIButton, UIEditMenuInteractionDelegate {
        var span: Span?
        var url: URL?
        var actions: [UIAction] = []
        /// What a tap does instead of showing the menu, if it returns `true`.
        var open: () -> Bool = { false }
        private lazy var editMenu = UIEditMenuInteraction(delegate: self)

        override init(frame: CGRect) {
            super.init(frame: frame)
            accessibilityLabel = "圖片"
            addInteraction(editMenu)
            addAction(UIAction { [weak self] _ in
                guard let self, !open() else { return }
                showMenu()
            }, for: .touchUpInside)
        }

        required init?(coder: NSCoder) { fatalError("not used") }

        private func showMenu() {
            let place = CGPoint(x: bounds.midX, y: bounds.minY)
            editMenu.presentEditMenu(with: UIEditMenuConfiguration(identifier: nil, sourcePoint: place))
        }

        func editMenuInteraction(
            _ interaction: UIEditMenuInteraction, menuFor configuration: UIEditMenuConfiguration,
            suggestedActions: [UIMenuElement]
        ) -> UIMenu? { UIMenu(children: actions) }
    }

    private var pictures: [Int: PictureButton] = [:]

    override func layoutSubviews() {
        super.layoutSubviews()
        guard let editor else { return }
        onLayout()
        defer { editor.blocks.layout() }
        var previous = pictures
        for (span, url, frame) in editor.pictureFrames(in: bounds) {
            let button: PictureButton
            if let current = previous.removeValue(forKey: span.start) {
                button = current
            } else {
                button = PictureButton(frame: .zero)
                addSubview(button)
            }
            button.isUserInteractionEnabled = !editor.state.isSelecting
            button.frame = frame
            pictures[span.start] = button
            if button.span == span && button.url == url { continue }
            button.span = span
            button.url = url
            button.open = { [weak self] in
                // While writing, pictures are something to change.
                guard let self, !isFirstResponder else { return false }
                onOpenPicture(url)
                return true
            }
            button.actions = [
                UIAction(title: "放大") { [weak self] _ in self?.onOpenPicture(url) },
                UIAction(title: "拷貝圖片") { _ in
                    if let image = UIImage(contentsOfFile: url.path) { UIPasteboard.general.image = image }
                },
                UIAction(title: "編輯連結") { [weak editor] _ in
                    guard let editor, editor.isCurrent(span) else { return }
                    editor.textView.becomeFirstResponder()
                    editor.textView.selectedRange = NSRange(location: span.b, length: 0)
                },
                UIAction(title: "刪除圖片", attributes: .destructive) { [weak editor] _ in editor?.removeImage(span) },
            ]
            if let onKeepPicture, editor.imageLink(span).flatMap(RemotePicture.address) != nil {
                button.actions.insert(UIAction(title: "存入筆記庫") { _ in onKeepPicture(span) }, at: 2)
            }
        }
        for (start, button) in previous {
            button.removeFromSuperview()
            pictures[start] = nil
        }
    }

    // MARK: Finding

    /// Held strongly because `UITextSearchingFindSession` keeps a weak reference to its searcher.
    private lazy var searcher = VisibleTextSearcher(textView: self)

    override func findInteraction(_ interaction: UIFindInteraction, sessionFor view: UIView) -> UIFindSession? {
        UITextSearchingFindSession(searchableObject: searcher)
    }

    override func findInteraction(_ interaction: UIFindInteraction, didBegin session: UIFindSession) {
        super.findInteraction(interaction, didBegin: session)
        editor?.state.isFinding = true
        onFinding()
    }

    override func findInteraction(_ interaction: UIFindInteraction, didEnd session: UIFindSession) {
        super.findInteraction(interaction, didEnd: session)
        editor?.state.isFinding = false
        onFinding()
    }

    /// Ranges in `text` matching `query` that do not touch collapsed (hidden) syntax.
    func visibleMatches(for query: String, options: UITextSearchOptions = UITextSearchOptions()) -> [NSRange] {
        guard !query.isEmpty else { return [] }
        let compare: NSString.CompareOptions = {
            var flags: NSString.CompareOptions = []
            if options.stringCompareOptions.contains(.caseInsensitive) { flags.insert(.caseInsensitive) }
            if options.stringCompareOptions.contains(.diacriticInsensitive) { flags.insert(.diacriticInsensitive) }
            return flags
        }()
        let source = textStorage.string as NSString
        var matches: [NSRange] = []
        var searchRange = NSRange(location: 0, length: source.length)
        while searchRange.length > 0 {
            let found = source.range(of: query, options: compare, range: searchRange)
            guard found.location != NSNotFound, found.length > 0 else { break }
            if options.wordMatchMethod == .startsWith || options.wordMatchMethod == .fullWord {
                let beforeOK = found.location == 0
                    || !CharacterSet.alphanumerics.contains(
                        UnicodeScalar(source.character(at: found.location - 1)) ?? UnicodeScalar(0))
                let afterOK = options.wordMatchMethod != .fullWord
                    || NSMaxRange(found) == source.length
                    || !CharacterSet.alphanumerics.contains(
                        UnicodeScalar(source.character(at: NSMaxRange(found))) ?? UnicodeScalar(0))
                if !beforeOK || !afterOK {
                    let next = NSMaxRange(found)
                    searchRange = NSRange(location: next, length: source.length - next)
                    continue
                }
            }
            if !touchesCollapsed(found) { matches.append(found) }
            let next = NSMaxRange(found)
            searchRange = NSRange(location: next, length: source.length - next)
        }
        return matches
    }

    private func touchesCollapsed(_ range: NSRange) -> Bool {
        var found = false
        textStorage.enumerateAttribute(.collapsed, in: range, options: []) { value, _, stop in
            if value != nil {
                found = true
                stop.pointee = true
            }
        }
        return found
    }

    func textRange(for range: NSRange) -> UITextRange? {
        guard let start = position(from: beginningOfDocument, offset: range.location),
            let end = position(from: start, offset: range.length)
        else { return nil }
        return textRange(from: start, to: end)
    }

    func nsRange(for range: UITextRange) -> NSRange {
        let start = offset(from: beginningOfDocument, to: range.start)
        let length = offset(from: range.start, to: range.end)
        return NSRange(location: max(0, start), length: max(0, length))
    }

    func replaceVisibleMatches(
        for queryString: String, with replacementText: String, options: UITextSearchOptions = UITextSearchOptions()
    ) {
        let matches = visibleMatches(for: queryString, options: options)
        guard !matches.isEmpty else { return }
        undoManager?.beginUndoGrouping()
        defer { undoManager?.endUndoGrouping() }
        for match in matches.reversed() {
            if let range = textRange(for: match) {
                replace(range, withText: replacementText)
            }
        }
        editor?.textChanged()
    }

    // MARK: Pasting

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        if action == #selector(paste(_:)), isEditable, UIPasteboard.general.hasImages { return true }
        return super.canPerformAction(action, withSender: sender)
    }

    override func paste(_ sender: Any?) {
        let pasteboard = UIPasteboard.general
        if pasteboard.hasImages, !pasteboard.hasStrings {
            insert(picturesOf: pasteboard.itemProviders)
        } else if let text = pasteboard.string {
            insert(pasted: text)
        }
    }

    private func insert(pasted text: String) {
        let address = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let editor, address.loneAddresses == [address] else { return insertText(text) }
        insertText(address)
        editor.addTitle(to: address)
    }

    /// What the paste button of the bar hands over: text if there is some, or else pictures.
    private func insert(pasted providers: [NSItemProvider]) {
        if let provider = providers.first(where: { $0.canLoadObject(ofClass: NSString.self) }) {
            _ = provider.loadObject(ofClass: NSString.self) { [weak self] text, _ in
                guard let text = text as? String else { return }
                Task { @MainActor in self?.insert(pasted: text) }
            }
            return
        }
        insert(picturesOf: providers)
    }

    /// The files as they were copied, not what the system makes of them.
    private func insert(picturesOf providers: [NSItemProvider]) {
        Task { [weak self] in
            var pictures: [Data] = []
            for provider in providers {
                let type = provider.registeredTypeIdentifiers.first { UTType($0)?.conforms(to: .image) == true }
                guard let type else { continue }
                let picture = await withCheckedContinuation { done in
                    _ = provider.loadDataRepresentation(forTypeIdentifier: type) { data, _ in done.resume(returning: data) }
                }
                if let picture { pictures.append(picture) }
            }
            self?.editor?.onPasteImages(pictures)
        }
    }

    // MARK: Commands

    func run(_ action: KeyboardBar.Action) {
        switch action {
        case .format(let command):
            if let editor, !editor.perform(command) { UISelectionFeedbackGenerator().selectionChanged() }
        case .insert(.photo): onPickPhoto()
        case .insert(let block): editor?.insertBlock(block.template)
        case .styles: editor?.blocks.beginFormatting()
        case .dismiss: resignFirstResponder()
        }
    }

    /// Those of the desktop app with ⌘ for Ctrl. What has no title works, but is not listed.
    private static let shortcuts: [(title: String, input: String, UIKeyModifierFlags, Command)] = [
        ("粗體", "b", .command, .bold),
        ("斜體", "i", .command, .italic),
        ("刪除線", "x", [.command, .shift], .strike),
        ("螢光標記", "h", [.command, .shift], .highlight),
        ("行內程式碼", "e", .command, .code),
        ("連結", "k", .command, .link),
        ("標題 1", "1", .command, .heading1),
        ("標題 2", "2", .command, .heading2),
        ("標題 3", "3", .command, .heading3),
        ("內文", "0", .command, .body),
        ("", "1", [.command, .alternate], .heading1),
        ("", "2", [.command, .alternate], .heading2),
        ("", "3", [.command, .alternate], .heading3),
        ("", "0", [.command, .alternate], .body),
        ("引用", "q", [.command, .shift], .quote),
        ("編號清單", "o", [.command, .alternate], .ordered),
        ("項目清單", "u", [.command, .alternate], .bullet),
        ("待辦", "x", [.command, .alternate], .task),
        ("程式碼區塊", "c", [.command, .alternate], .codeBlock),
        ("縮排", "\t", [], .indent),
        ("減少縮排", "\t", .shift, .outdent),
    ]

    /// Those that have another meaning in a Typst document, or none.
    private static let typstShortcuts: [(title: String, input: String, UIKeyModifierFlags, Command)] =
        shortcuts.filter { ![.link, .quote, .task].contains($0.3) } + [
            ("底線", "u", .command, .underline),
            ("行內公式", "m", [.command, .shift], .math),
            ("公式區塊", "m", [.command, .alternate], .mathBlock),
        ]

    private var shortcuts: [(title: String, input: String, UIKeyModifierFlags, Command)] {
        editor?.language == .typst ? Self.typstShortcuts : Self.shortcuts
    }

    override var keyCommands: [UIKeyCommand]? {
        let list = editor?.suggestions.isOpen != true ? [] : [
            UIKeyCommand(input: UIKeyCommand.inputUpArrow, modifierFlags: [], action: #selector(chooseAbove)),
            UIKeyCommand(input: UIKeyCommand.inputDownArrow, modifierFlags: [], action: #selector(chooseBelow)),
            UIKeyCommand(input: UIKeyCommand.inputEscape, modifierFlags: [], action: #selector(closeList)),
        ]
        for command in list { command.wantsPriorityOverSystemBehavior = true }
        return list + shortcuts.enumerated().map { index, shortcut in
            let command = UIKeyCommand(
                title: shortcut.title,
                action: #selector(runShortcut(_:)),
                input: shortcut.input,
                modifierFlags: shortcut.2,
                propertyList: index
            )
            command.wantsPriorityOverSystemBehavior = true
            return command
        }
    }

    @objc private func chooseAbove() { editor?.suggestions.move(by: -1) }
    @objc private func chooseBelow() { editor?.suggestions.move(by: 1) }
    @objc private func closeList() { editor?.suggestions.dismiss() }

    @objc private func runShortcut(_ sender: UIKeyCommand) {
        guard let index = sender.propertyList as? Int else { return }
        let command = shortcuts[index].3
        // Outside lists of a note, Tab does nothing: a leading tab would turn the line into code.
        if [.indent, .outdent].contains(command) {
            editor?.perform(command)
        } else {
            HeldKey.once("format \(index)") { textStorage.length } _: { editor?.perform(command) }
        }
    }
}
