import UIKit

/// Text view of `NoteEditor`: caret, taps, pasted pictures and hardware keyboard shortcuts.
final class MarkdownTextView: UITextView {
    weak var editor: NoteEditor?
    private(set) lazy var bar = KeyboardBar { [weak self] action in self?.run(action) }
    /// Asks for a picture to insert.
    var onPickPhoto: () -> Void = {}

    private let tap = TargetTap()

    override init(frame: CGRect, textContainer: NSTextContainer?) {
        super.init(frame: frame, textContainer: textContainer)
        alwaysBounceVertical = true
        keyboardDismissMode = .interactive
        isFindInteractionEnabled = true
        smartDashesType = .no
        smartQuotesType = .no
        smartInsertDeleteType = .no
        // Pictures are handled in `paste`.
        allowsEditingTextAttributes = false
        tap.find = { [weak self] in self?.editor?.target(at: $0) }
        tap.activate = { [weak self] in self?.editor?.activate($0) }
        addGestureRecognizer(tap.recognizer)
        accessibilityIdentifier = "editor"
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override var inputAccessoryView: UIView? {
        get { isEditable ? bar : nil }
        set {}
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

    private final class PictureButton: UIButton {
        var span: Span?
        var url: URL?
    }

    private var pictures: [Int: PictureButton] = [:]

    override func layoutSubviews() {
        super.layoutSubviews()
        guard let editor else { return }
        var previous = pictures
        for (span, url, frame) in editor.pictureFrames(in: bounds) {
            let button: PictureButton
            if let current = previous.removeValue(forKey: span.start) {
                button = current
            } else {
                button = PictureButton(frame: .zero)
                button.accessibilityLabel = "圖片"
                button.showsMenuAsPrimaryAction = true
                addSubview(button)
            }
            button.frame = frame
            pictures[span.start] = button
            if button.span == span && button.url == url { continue }
            button.span = span
            button.url = url
            button.menu = UIMenu(children: [
                UIAction(title: "拷貝圖片", image: UIImage(systemName: "doc.on.doc")) { _ in
                    if let image = UIImage(contentsOfFile: url.path) { UIPasteboard.general.image = image }
                },
                UIAction(title: "編輯圖片連結", image: UIImage(systemName: "pencil")) { [weak editor] _ in
                    guard let editor, editor.spans.contains(span) else { return }
                    editor.textView.becomeFirstResponder()
                    editor.textView.selectedRange = NSRange(location: span.b, length: 0)
                },
                UIAction(title: "刪除圖片", image: UIImage(systemName: "trash"),
                         attributes: .destructive) { [weak editor] _ in editor?.removeImage(span) },
            ])
        }
        for (start, button) in previous {
            button.removeFromSuperview()
            pictures[start] = nil
        }
    }

    // MARK: Pasting

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        if action == #selector(paste(_:)), isEditable, UIPasteboard.general.hasImages { return true }
        return super.canPerformAction(action, withSender: sender)
    }

    override func paste(_ sender: Any?) {
        let pasteboard = UIPasteboard.general
        if pasteboard.hasImages, !pasteboard.hasStrings {
            editor?.onPasteImages(pasteboard.images ?? [])
        } else if let text = pasteboard.string {
            insertText(text)
        }
    }

    // MARK: Commands

    func run(_ action: KeyboardBar.Action) {
        switch action {
        case .format(let command):
            if let editor, !editor.perform(command) { UISelectionFeedbackGenerator().selectionChanged() }
        case .photo: onPickPhoto()
        case .undo: undoManager?.undo()
        case .redo: undoManager?.redo()
        case .dismiss: resignFirstResponder()
        }
    }

    private static let shortcuts: [(title: String, input: String, UIKeyModifierFlags, Command)] = [
        ("粗體", "b", .command, .bold),
        ("斜體", "i", .command, .italic),
        ("刪除線", "x", [.command, .shift], .strike),
        ("行內程式碼", "e", .command, .code),
        ("連結", "k", .command, .link),
        ("標題 1", "1", [.command, .alternate], .heading1),
        ("標題 2", "2", [.command, .alternate], .heading2),
        ("標題 3", "3", [.command, .alternate], .heading3),
        ("內文", "0", [.command, .alternate], .body),
        ("縮排", "\t", [], .indent),
        ("減少縮排", "\t", .shift, .outdent),
    ]

    override var keyCommands: [UIKeyCommand]? {
        Self.shortcuts.enumerated().map { index, shortcut in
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

    @objc private func runShortcut(_ sender: UIKeyCommand) {
        guard let index = sender.propertyList as? Int else { return }
        let command = Self.shortcuts[index].3
        // Outside lists, Tab does nothing: a leading tab would turn the line into code.
        editor?.perform(command)
    }
}

/// Taps on checkboxes and links. Everywhere else, the text view's own gestures are left alone.
@MainActor
private final class TargetTap: NSObject, UIGestureRecognizerDelegate {
    var find: (CGPoint) -> NoteEditor.Target? = { _ in nil }
    var activate: (NoteEditor.Target) -> Void = { _ in }
    private(set) lazy var recognizer: UITapGestureRecognizer = {
        let tap = UITapGestureRecognizer(target: self, action: #selector(recognized))
        tap.delegate = self
        return tap
    }()
    private var target: NoteEditor.Target?

    @objc private func recognized() {
        if let target { activate(target) }
    }

    func gestureRecognizer(_: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        target = find(touch.location(in: recognizer.view))
        return target != nil
    }

    func gestureRecognizer(
        _: UIGestureRecognizer, shouldBeRequiredToFailBy _: UIGestureRecognizer
    ) -> Bool { true }
}
