import SwiftUI
import UIKit

/// What a text is written in.
enum Language {
    case markdown, typst
    /// Only shown as it is.
    case plain
}

/// The live Markdown editor: shows formatted text while the note stays plain Markdown.
///
/// Markdown marks are part of the text but take no space. Inline marks appear while the caret
/// touches what they format; those of headings, lists and quotes never do.
///
/// The source of a Typst document is shown as it is, in color.
@MainActor
final class NoteEditor: NSObject {
    let textView: MarkdownTextView
    let state = EditorState()
    /// Choosing, dragging and changing whole blocks.
    private(set) lazy var blocks = BlockController(editor: self)
    /// The list for what is typed after `/` and `[[`.
    private(set) lazy var suggestions = Suggestions(editor: self)
    /// The text was changed by the user.
    var onChange: () -> Void = {}
    /// A link was tapped.
    var onOpenLink: (String) -> Void = { _ in }
    /// What `![[…]]` leads to.
    var embed: (String) -> NoteEmbed = { _ in .missing }
    /// Pictures were pasted.
    var onPasteImages: ([Data]) -> Void = { _ in }
    /// Something was done that can be taken back with the closure.
    var onNotice: (String, @escaping @MainActor () -> Void) -> Void = { _, _ in }
    /// Show the keyboard as soon as the note is on screen.
    var wantsFocus = false
    /// Where to scroll as soon as the note is on screen.
    private var target: Int?
    var folder = Vault.root {
        didSet { if folder != oldValue { restyle() } }
    }

    let language: Language
    /// Places that something is wrong with, underlined until they are changed.
    private(set) var problems: [Problem] = []
    /// The caret went somewhere else, also by writing.
    var onCaret: () -> Void = {}
    private(set) var spans: SpanList = []
    private let storage: NSTextStorage
    private let layout: MarkdownLayoutManager
    private(set) var theme = Theme.all[0]
    private(set) var size: CGFloat = 17
    /// Constructs whose marks are visible.
    private var revealed: [NSRange] = []
    /// Pictures on the web that were asked for.
    private var requested: Set<String> = []
    /// The caret is where somebody put it, and not where it is in a note that was just opened.
    private var wasWrittenIn = false
    /// `isFirstResponder` is still true while editing ends.
    private var isEditing = false
    /// Characters changed since the last styling: where they are now, and by how much the text grew.
    private var pending: (range: NSRange, delta: Int)?

    init(language: Language = .markdown) {
        self.language = language
        storage = NSTextStorage()
        layout = MarkdownLayoutManager()
        let container = NSTextContainer(size: CGSize(width: 0, height: CGFloat.greatestFiniteMagnitude))
        container.widthTracksTextView = true
        container.lineFragmentPadding = 0
        layout.addTextContainer(container)
        storage.addLayoutManager(layout)
        textView = MarkdownTextView(frame: .zero, textContainer: container)
        super.init()
        textView.editor = self
        textView.delegate = self
        layout.delegate = self
        storage.delegate = self
        layout.pictures.onLoad = { [weak self] in
            guard let self else { return }
            // Also reaches what is drawn already but not on screen yet.
            layout.invalidateDisplay(forCharacterRange: NSRange(location: 0, length: storage.length))
        }
        if language == .typst { textView.writesSource() }
        applyAppearance()
        if language == .markdown { blocks.install() }
        NotificationCenter.default.addObserver(
            self, selector: #selector(linkIconsChanged), name: LinkPreviews.changed, object: nil)
    }

    var text: String {
        if let known { return known }
        let text = storage.mutableString.contiguous
        known = text
        return text
    }
    /// The text since it last changed. The one of the text view is read letter by letter, which takes
    /// longer than all the rest of a keystroke in a long note.
    private var known: String?
    var selection: NSRange { textView.selectedRange }

    private var sourceStyler: SourceStyler { SourceStyler(theme: theme, size: size) }

    private var styler: Styler {
        Styler(
            theme: theme, size: size, width: max(textView.textContainer.size.width, 100),
            folder: folder, embed: embed)
    }

    // MARK: Content

    /// Shows another text and forgets the undo history.
    func load(_ text: String) {
        // Long manuscripts open at once when only the visible part is laid out first.
        layout.allowsNonContiguousLayout = text.utf16.count > 50_000
        storage.replaceCharacters(in: NSRange(location: 0, length: storage.length), with: text)
        textView.selectedRange = NSRange(location: storage.length, length: 0)
        textView.undoManager?.removeAllActions()
        restyle()
    }

    /// Takes over a text that was changed elsewhere, leaving the caret where it is.
    func update(to new: String) {
        guard new != text else { return }
        let old = Array(text.utf16)
        let next = Array(new.utf16)
        var start = zip(old, next).prefix { $0 == $1 }.count
        if start > 0, UTF16.isLeadSurrogate(old[start - 1]) { start -= 1 }
        var tail = zip(old[start...].reversed(), next[start...].reversed()).prefix { $0 == $1 }.count
        if tail > 0, UTF16.isTrailSurrogate(old[old.count - tail]) { tail -= 1 }
        let range = NSRange(location: start, length: old.count - start - tail)
        let part = String(decoding: next[start..<next.count - tail], as: UTF16.self)

        var caret = selection
        if caret.location >= NSMaxRange(range) {
            caret.location += next.count - old.count
        } else if NSMaxRange(caret) > start {
            caret = NSRange(location: min(caret.location, start + part.utf16.count), length: 0)
        }
        textView.unmarkText()
        storage.replaceCharacters(in: range, with: part)
        // Earlier undo steps refer to positions that no longer exist.
        textView.undoManager?.removeAllActions()
        textView.selectedRange = caret
        restylePending()
    }

    func setAppearance(theme: Theme, size: CGFloat) {
        guard theme != self.theme || size != self.size else { return }
        (self.theme, self.size) = (theme, size)
        applyAppearance()
        restyle()
    }

    private func applyAppearance() {
        layout.theme = theme
        layout.lastLine = language == .typst ? sourceStyler.line : styler.bodyLine
        textView.tintColor = theme.accent.fill
        textView.backgroundColor = .clear
        textView.keyboardAppearance = theme.dark ? .dark : .light
        textView.applyTheme(theme)
        blocks.applyTheme()
    }

    /// Pictures depend on the width.
    func widthChanged() {
        blocks.layoutChanged()
        if spans.has(.image) || spans.has(.table) { restyle() }
    }

    /// A line and how far below the top of the view it is.
    struct Place {
        let character: Int
        let distance: CGFloat
    }

    /// What one is looking at: the line with the caret, or else the first one on screen.
    var place: Place? {
        guard storage.length > 0, textView.window != nil else { return nil }
        let offset = textView.contentOffset.y
        let top = offset + textView.adjustedContentInset.top
        let bottom = offset + textView.bounds.height - textView.adjustedContentInset.bottom
        if textView.isFirstResponder {
            let caret = min(textView.selectedRange.location, storage.length - 1)
            let line = line(at: caret)
            if line.maxY > top, line.minY < bottom { return Place(character: caret, distance: line.minY - offset) }
        }
        guard top > 1 else { return nil }
        let point = CGPoint(x: 1, y: top - textView.textContainerInset.top)
        let first = layout.characterIndex(
            for: point, in: textView.textContainer, fractionOfDistanceBetweenInsertionPoints: nil)
        return Place(character: first, distance: line(at: first).minY - offset)
    }

    /// The character that is looked at, for what shows the same text in another form.
    var attention: Int {
        guard isOnScreen(selection.location), textView.isFirstResponder || wasWrittenIn else { return place?.character ?? 0 }
        return selection.location
    }

    func isOnScreen(_ location: Int) -> Bool {
        guard storage.length > 0, textView.window != nil else { return false }
        let line = line(at: min(location, storage.length - 1))
        let offset = textView.contentOffset.y
        return line.minY >= offset + textView.adjustedContentInset.top - 1
            && line.maxY <= offset + textView.bounds.height - textView.adjustedContentInset.bottom + 1
    }

    /// Goes to `location` to write there.
    func write(at location: Int) {
        textView.selectedRange = NSRange(location: min(location, storage.length), length: 0)
        wasWrittenIn = true
        if !isOnScreen(location) { reveal(location) }
        textView.becomeFirstResponder()
    }

    /// Brings it back after the lines broke elsewhere.
    func show(_ place: Place) {
        // The view only knows how long the text is now after all of it was laid out.
        layout.ensureLayout(for: textView.textContainer)
        textView.setNeedsLayout()
        textView.layoutIfNeeded()
        let line = line(at: min(place.character, storage.length - 1))
        let insets = textView.adjustedContentInset
        let distance = min(place.distance, textView.bounds.height - insets.bottom - line.height - 8)
        let text = layout.usedRect(for: textView.textContainer).height
        let height = max(textView.contentSize.height, text + textView.textContainerInset.top + textView.textContainerInset.bottom)
        let end = max(-insets.top, height + insets.bottom - textView.bounds.height)
        textView.contentOffset.y = min(max(line.minY - distance, -insets.top), end)
    }

    private func line(at character: Int) -> CGRect {
        layout.ensureLayout(forCharacterRange: NSRange(location: 0, length: character + 1))
        return layout.lineFragmentRect(forGlyphAt: layout.glyphIndexForCharacter(at: character), effectiveRange: nil)
            .offsetBy(dx: 0, dy: textView.textContainerInset.top)
    }

    /// Notes came, went or have another name.
    func embedsChanged() {
        guard spans.has(.embed) else { return }
        Task { [weak self] in
            // Styling waits while characters are being composed.
            while self?.pending != nil { try? await Task.sleep(for: .milliseconds(200)) }
            self?.restyle()
        }
    }

    // MARK: Commands

    /// Runs a formatting command; returns `false` when the default behavior applies.
    @discardableResult
    func perform(_ command: Command, at range: NSRange? = nil) -> Bool {
        textView.unmarkText()
        let selected = range ?? selection
        let plan = language == .typst
            ? DayleafCore.edit(typst: text, selection: selected, command: command)
            : DayleafCore.edit(text, selection: selected, command: command)
        guard let edit = plan else {
            return false
        }
        var selection = NSRange(location: edit.selectStart, length: edit.selectEnd - edit.selectStart)
        if range != nil {
            // The caret stays in its text, wherever that goes.
            selection = self.selection
            let growth = edit.text.utf16.count - (edit.end - edit.start)
            if selection.location >= edit.end { selection.location += growth }
        }
        replace(NSRange(location: edit.start, length: edit.end - edit.start), with: edit.text)
        textView.selectedRange = selection
        if range == nil { textView.scrollRangeToVisible(selection) }
        return true
    }

    /// Inserts a block of its own, such as a picture, after the line of the caret, or at the end of
    /// the note. A `¦` in `template` tells where the caret goes.
    func insertBlock(_ template: String, atEnd: Bool = false) {
        let text = storage.mutableString
        let at = atEnd ? storage.length : selection.location
        let line = text.lineRange(for: NSRange(location: at, length: 0))
        let content = text.substring(with: line)
        let end = NSMaxRange(line) - (content.hasSuffix("\n") ? 1 : 0)
        let isEmpty = content.allSatisfy(\.isWhitespace)
        let above = text.substring(to: line.location)
        let before = !isEmpty ? "\n\n" : above.isEmpty || above.hasSuffix("\n\n") ? "" : "\n"
        let below = text.substring(from: end)
        let after = below.allSatisfy(\.isWhitespace) || below.hasPrefix("\n\n") ? "" : "\n"
        let parts = template.components(separatedBy: "¦")
        replace(NSRange(location: end, length: 0), with: before + parts.joined() + after)
        let caret = NSRange(location: end + (before + parts[0]).utf16.count, length: 0)
        textView.selectedRange = caret
        textView.scrollRangeToVisible(caret)
    }

    @objc private func linkIconsChanged() {
        layout.invalidateDisplay(forCharacterRange: NSRange(location: 0, length: storage.length))
    }

    /// Gives an address that was just pasted on a line of its own the title of its page.
    func addTitle(to address: String) {
        guard language == .markdown, let link = WebLink(address), !link.isTitled else { return }
        Task { [weak self] in
            guard let title = await LinkPreviews.shared.title(of: link.url) else { return }
            // Not in the middle of a word.
            while self?.textView.markedTextRange != nil { try? await Task.sleep(for: .milliseconds(300)) }
            guard let self else { return }
            let text = storage.mutableString
            var place = NSRange(location: 0, length: 0)
            text.enumerateSubstrings(
                in: NSRange(location: 0, length: text.length), options: .byParagraphs
            ) { line, range, _, stop in
                guard line == address else { return }
                place = range
                stop.pointee = true
            }
            guard place.length > 0, (storage.attribute(.line, at: place.location, effectiveRange: nil) as? LineStyle)?.code == nil
            else { return }
            let new = WebLink.markdown(title, address)
            var caret = selection
            if caret.location >= NSMaxRange(place) {
                caret.location += new.utf16.count - place.length
            } else if caret.location > place.location {
                caret = NSRange(location: place.location + new.utf16.count, length: 0)
            }
            replace(place, with: new)
            textView.selectedRange = caret
        }
    }

    func apply(_ edit: TextEdit) {
        replace(NSRange(location: edit.start, length: edit.end - edit.start), with: edit.text)
        textView.selectedRange = NSRange(location: edit.selectStart, length: edit.selectEnd - edit.selectStart)
    }

    func removeImage(_ span: Span) {
        guard isCurrent(span) else { return }
        if blocks.all.contains(where: { $0.start == span.start && $0.end == span.end }),
            let edit = DayleafCore.deleteBlocks(text, at: [span.start])
        {
            apply(edit)
        } else {
            replace(span.range, with: "")
            textView.selectedRange = NSRange(location: span.start, length: 0)
        }
    }

    /// Whether the picture at `span` is still there.
    func isCurrent(_ span: Span) -> Bool { span.kind == .image && spans.touching(span.range).contains(span) }

    /// Address of the picture at `span`, or `nil` if the text has changed since.
    func imageLink(_ span: Span) -> String? {
        guard isCurrent(span) else { return nil }
        return storage.mutableString.substring(with: span.extra)
    }

    func relinkImage(_ span: Span, to link: String) {
        guard imageLink(span) != nil else { return }
        replaceElsewhere(span.extra, with: link)
    }

    /// Replaces text that is not being written at, so the caret stays with what is around it.
    func replaceElsewhere(_ range: NSRange, with new: String) {
        var caret = selection
        replace(range, with: new)
        guard caret.location >= NSMaxRange(range) else { return }
        caret.location += new.utf16.count - range.length
        textView.selectedRange = caret
    }

    func replace(_ range: NSRange, with new: String) {
        guard let start = textView.position(from: textView.beginningOfDocument, offset: range.location),
            let end = textView.position(from: start, offset: range.length),
            let target = textView.textRange(from: start, to: end)
        else { return }
        textView.replace(target, withText: new)
        textChanged()
    }

    /// Shows the formatting at the caret in the bars.
    private func publish() {
        guard !state.isSelecting else { return }
        showFormattingAtCaret()
        blocks.caretMoved()
        suggestions.update()
        onCaret()
    }

    func showFormattingAtCaret() {
        let caret = selection
        let line = storage.mutableString.paragraphRange(for: NSRange(location: caret.location, length: 0))
        showFormatting(
            spans.touching(line).filter { span in
                switch span.kind {
                case .heading, .quote, .alert, .bullet, .ordered, .task:
                    NSLocationInRange(span.start, line) || NSIntersectionRange(span.range, line).length > 0
                default: span.start <= caret.location && span.end >= NSMaxRange(caret)
                }
            })
    }

    func showFormatting(_ spans: [Span]) {
        state.set(\.kinds, Set(spans.map(\.kind)))
        state.set(\.heading, spans.first { $0.kind == .heading }?.a)
        state.set(\.hasSelection, isEditing && selection.length > 0)
        state.set(\.canUndo, textView.undoManager?.canUndo ?? false)
        state.set(\.canRedo, textView.undoManager?.canRedo ?? false)
        textView.bar.update(state)
    }

    // MARK: Geometry

    /// Lines of `range` in the coordinates of the text view, without the space above a heading.
    func area(of range: NSRange) -> CGRect {
        guard range.length > 0, NSMaxRange(range) <= storage.length else { return .null }
        let glyphs = layout.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
        var area = CGRect.null
        layout.enumerateLineFragments(forGlyphRange: glyphs) { rect, _, _, _, _ in area = area.union(rect) }
        guard !area.isNull else { return area }
        let before = (storage.attribute(.line, at: range.location, effectiveRange: nil) as? LineStyle)?.before ?? 0
        area.origin.y += before
        area.size.height -= before
        let inset = textView.textContainerInset
        return area.offsetBy(dx: inset.left, dy: inset.top)
    }

    /// Character at `point`, or `nil` in the empty space around the text.
    func character(at point: CGPoint) -> Int? {
        guard storage.length > 0 else { return nil }
        let inset = textView.textContainerInset
        let point = CGPoint(x: point.x - inset.left, y: point.y - inset.top)
        let glyph = layout.glyphIndex(for: point, in: textView.textContainer)
        let fragment = layout.lineFragmentRect(forGlyphAt: glyph, effectiveRange: nil)
        guard fragment.minY - 6 <= point.y, point.y <= fragment.maxY + 6 else { return nil }
        return layout.characterIndexForGlyph(at: glyph)
    }

    /// Characters on screen.
    var visibleCharacters: NSRange {
        let inset = textView.textContainerInset
        let rect = textView.bounds.insetBy(dx: 0, dy: -60).offsetBy(dx: -inset.left, dy: -inset.top)
        let glyphs = layout.glyphRange(forBoundingRect: rect, in: textView.textContainer)
        return layout.characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)
    }

    /// The lines of `range` alone, as they are drawn in `rect`.
    func picture(of range: NSRange, in rect: CGRect) -> UIImage {
        UIGraphicsImageRenderer(size: rect.size).image { context in
            context.cgContext.translateBy(x: -rect.minX, y: -rect.minY)
            let inset = textView.textContainerInset
            let glyphs = layout.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
            layout.drawBackground(forGlyphRange: glyphs, at: CGPoint(x: inset.left, y: inset.top))
            layout.drawGlyphs(forGlyphRange: glyphs, at: CGPoint(x: inset.left, y: inset.top))
        }
    }

    /// Scrolls to `location`, now or when the note is on screen.
    func reveal(_ location: Int) {
        target = location
        if textView.window != nil { showTarget() }
    }

    func showTarget() {
        guard let location = target else { return }
        target = nil
        scroll(to: location)
    }

    func scroll(to location: Int) {
        guard storage.length > 0 else { return }
        let character = min(location, storage.length - 1)
        layout.ensureLayout(forCharacterRange: NSRange(location: 0, length: character + 1))
        let line = layout.lineFragmentRect(
            forGlyphAt: layout.glyphIndexForCharacter(at: character), effectiveRange: nil)
        let top = -textView.adjustedContentInset.top
        let bottom = max(
            top,
            textView.contentSize.height - textView.bounds.height + textView.adjustedContentInset.bottom)
        let y = min(max(line.minY + textView.textContainerInset.top + top - 8, top), bottom)
        textView.setContentOffset(
            CGPoint(x: 0, y: y), animated: !UIAccessibility.isReduceMotionEnabled)
    }

    // MARK: Styling

    func textChanged() {
        guard pending != nil else { return }
        restylePending()
        onChange()
    }

    private func restylePending() {
        guard let (edited, delta) = pending, textView.markedTextRange == nil else { return }
        pending = nil
        let old = spans
        spans = currentSpans

        // Spans before and after the change are the same; only those between need new styling.
        let (head, tail) = spans.unchanged(since: old, delta: delta)

        func moved(_ range: NSRange) -> NSRange { range.moved(by: delta, at: edited) }
        // One more character: after a new line break, the rest of the line is a paragraph of its own.
        var dirty = NSRange(location: edited.location, length: edited.length + 1)
        for span in spans[head..<spans.count - tail] { dirty.formUnion(span.range) }
        for span in old[head..<old.count - tail] { dirty.formUnion(moved(span.range)) }
        // Whoever writes at a place with a problem is about to solve it.
        problems = problems.filter { !$0.range.isTouched(by: edited, delta) }.map { problem in
            var problem = problem
            problem.range = moved(problem.range)
            return problem
        }
        revealed = revealed.map(moved)
        let before = revealed
        let now = touched
        restyle(dirty, revealing: now)
        for range in Self.difference(before, now) { restyle(range, revealing: now) }
    }

    /// The paragraph at `location` without its end.
    private func content(of location: Int) -> NSRange {
        let text = storage.mutableString
        var range = text.paragraphRange(for: NSRange(location: location, length: 0))
        while range.length > 0, [10, 13].contains(text.character(at: NSMaxRange(range) - 1)) { range.length -= 1 }
        return range
    }

    private static func difference(_ old: [NSRange], _ new: [NSRange]) -> [NSRange] {
        old.filter { !new.contains($0) } + new.filter { !old.contains($0) }
    }

    private var currentSpans: SpanList {
        switch language {
        case .markdown: DayleafCore.spans(text)
        case .typst: DayleafCore.spans(typst: text)
        case .plain: []
        }
    }

    /// Underlines what is wrong now.
    func show(problems new: [Problem]) {
        guard new != problems else { return }
        let changed = Self.difference(problems.map(\.range), new.map(\.range))
        problems = new
        // Styling waits while characters are being composed.
        guard pending == nil else { return }
        for range in changed { restyle(range, revealing: revealed) }
    }

    /// The problem at the caret, or else the first one in its line.
    var problemAtCaret: Problem? {
        let line = content(of: selection.location)
        return problems.first { $0.range.touches(selection.location) }
            ?? problems.first { NSIntersectionRange($0.range, line).length > 0 }
    }

    private func restyle() {
        pending = nil
        spans = currentSpans
        restyle(NSRange(location: 0, length: storage.length), revealing: touched)
    }

    private func restyle(_ range: NSRange, revealing: [NSRange]) {
        // Text past a shrunken end, and line breaks at the edge, belong to the neighbors.
        let start = min(range.location, storage.length)
        let range = NSRange(location: start, length: min(NSMaxRange(range), storage.length) - start)
        revealed = revealing
        // Attributes must not end up in the undo history or move the view.
        let selection = textView.selectedRange
        if language == .typst {
            sourceStyler.apply(to: storage, range: range, spans: spans, problems: problems)
        } else {
            styler.apply(to: storage, range: range, spans: spans) { revealing.contains($0) }
        }
        // The bar of a quote is round where the quote ends, which depends on the paragraphs next to it.
        let near = NSRange(location: max(range.location - 1, 0), length: range.length + 2)
        layout.invalidateDisplay(forCharacterRange: NSIntersectionRange(near, NSRange(location: 0, length: storage.length)))
        if textView.selectedRange != selection { textView.selectedRange = selection }
        textView.typingAttributes = typingAttributes
        blocks.layoutChanged()
        publish()
        loadRemotePictures(in: range)
    }

    /// Downloads pictures on the web and shows them once they are there. One that fails is not tried
    /// again as long as the note is open.
    private func loadRemotePictures(in range: NSRange) {
        guard spans.has(.image) else { return }
        for span in spans.touching(range) where span.kind == .image && NSIntersectionRange(span.range, range).length > 0 {
            let link = storage.mutableString.substring(with: span.extra)
            guard RemotePicture.address(link) != nil, RemotePicture.file(link) == nil,
                requested.insert(link).inserted
            else { continue }
            Task { [weak self] in
                guard await RemotePicture.load(link) != nil else { return }
                // Styling waits while characters are being composed.
                while self?.pending != nil { try? await Task.sleep(for: .milliseconds(200)) }
                guard let self else { return }
                for span in spans where imageLink(span) == link { restyle(span.range, revealing: revealed) }
            }
        }
    }

    /// New text looks like the line it is typed into until it is styled, in the same moment.
    private var typingAttributes: [NSAttributedString.Key: Any] {
        if language == .typst { return sourceStyler.plain }
        let styler = styler
        let body = styler.body(styler.bodyLine)
        let at = textView.selectedRange.location
        guard at > 0, storage.length > 0,
            storage.mutableString.character(at: at - 1) != UInt16(UnicodeScalar("\n").value)
        else { return body }
        var attributes = storage.attributes(at: at - 1, effectiveRange: nil)
        attributes[.collapsed] = nil
        attributes[.foregroundColor] = attributes[.foregroundColor] ?? theme.text.ui
        return attributes
    }

    /// Constructs that the caret touches. A selection leaves the marks as they are: text that
    /// shifts under the finger is hard to select.
    private var touched: [NSRange] {
        guard isEditing, language == .markdown else { return [] }
        let caret = textView.selectedRange
        guard caret.length == 0 else { return revealed }
        func touches(_ range: NSRange) -> Bool {
            range.location <= caret.location && caret.location <= NSMaxRange(range)
        }
        var found: [NSRange] = []
        let line = content(of: caret.location)
        if WebLink(storage.mutableString.substring(with: line)) != nil { found.append(line) }
        for span in spans.touching(caret.location) {
            let construct: NSRange? = switch span.kind {
            case .marker: span.extra
            case .image, .rule, .table: span.range
            default: nil
            }
            if let construct, touches(construct), !found.contains(construct) { found.append(construct) }
        }
        return found
    }

    fileprivate func updateRevealed() {
        guard pending == nil, textView.markedTextRange == nil else { return }
        let new = touched
        let changed = Self.difference(revealed, new)
        revealed = new
        for range in changed { restyle(range, revealing: new) }
        if changed.isEmpty {
            textView.typingAttributes = typingAttributes
            publish()
        }
    }

    // MARK: Taps

    enum Target: Equatable {
        case task(NSRange)
        /// The kind of a callout, as it is written in its tag.
        case alert(NSRange)
        case link(String)
    }

    /// What a tap at `point` activates instead of placing the caret.
    func target(at point: CGPoint) -> Target? {
        guard storage.length > 0, language == .markdown, !state.isSelecting else { return nil }
        let inset = textView.textContainerInset
        let point = CGPoint(x: point.x - inset.left, y: point.y - inset.top)
        var fraction: CGFloat = 0
        let glyph = layout.glyphIndex(
            for: point, in: textView.textContainer, fractionOfDistanceThroughGlyph: &fraction)
        let fragment = layout.lineFragmentRect(forGlyphAt: glyph, effectiveRange: nil)
        guard fragment.minY - 4 <= point.y, point.y <= fragment.maxY + 4 else { return nil }
        let character = layout.characterIndexForGlyph(at: glyph)
        guard let line = storage.attribute(.line, at: character, effectiveRange: nil) as? LineStyle
        else { return nil }
        if case .task = line.marker {
            let box = (line.indent - ListMetrics.markerWidth - 12)...(line.indent + 1)
            if box.contains(point.x) {
                let paragraph = storage.mutableString.paragraphRange(
                    for: NSRange(location: character, length: 0))
                return .task(NSRange(location: paragraph.location, length: 0))
            }
        }
        if let tag = alertTag(at: character, line), point.x < line.indent {
            return .alert(tag)
        }
        // While writing, a tap in a link places the caret; the link then opens from the edit menu.
        let used = layout.lineFragmentUsedRect(forGlyphAt: glyph, effectiveRange: nil)
        guard !textView.isFirstResponder, point.x <= used.maxX || line.card != nil else { return nil }
        let start = storage.mutableString.paragraphRange(for: NSRange(location: character, length: 0)).location
        return link(at: line.card != nil ? start : character).map(Target.link)
    }

    /// The kind that the icon beside the paragraph at `character` stands for.
    private func alertTag(at character: Int, _ line: LineStyle) -> NSRange? {
        guard line.alert != nil else { return nil }
        let text = storage.mutableString
        var paragraph = text.paragraphRange(for: NSRange(location: character, length: 0))
        if !line.isAlertEmpty {
            guard paragraph.location > 0,
                (storage.attribute(.line, at: paragraph.location - 1, effectiveRange: nil) as? LineStyle)?.isAlertTag == true
            else { return nil }
            paragraph = text.paragraphRange(for: NSRange(location: paragraph.location - 1, length: 0))
        }
        let start = text.range(of: "[!", range: paragraph)
        let end = text.range(of: "]", range: paragraph)
        guard start.length > 0, end.length > 0, end.location > NSMaxRange(start) else { return nil }
        return NSRange(location: NSMaxRange(start), length: end.location - NSMaxRange(start))
    }

    func link(at location: Int) -> String? {
        if language == .typst {
            return spans.touching(location).first { $0.kind == .link }.map { storage.mutableString.substring(with: $0.range) }
        }
        if storage.length > 0,
            let line = storage.attribute(.line, at: min(location, storage.length - 1), effectiveRange: nil) as? LineStyle,
            let card = line.card
        {
            if case .web(let link) = card { return link.url.absoluteString }
            if case .note = card, let span = embed(in: content(of: location)) { return address(of: span) }
        }
        let here = spans.touching(location).filter { $0.start <= location && location <= $0.end }
        if let span = here.first(where: { $0.kind == .embed }) {
            return address(of: span)
        }
        return here.contains { $0.kind == .link } ? DayleafCore.link(in: text, at: location) : nil
    }

    private func embed(in range: NSRange) -> Span? {
        spans.touching(range).first { $0.kind == .embed && NSIntersectionRange($0.range, range).length > 0 }
    }

    private func address(of embed: Span) -> String? {
        NoteLink.url(forEmbed: storage.mutableString.substring(with: embed.extra))?.absoluteString
    }

    func activate(_ target: Target) {
        switch target {
        case .task(let line):
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            perform(.toggleTask, at: line)
        case .alert(let tag):
            // Every tap goes on to the next kind.
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            let kind = Theme.tags.firstIndex(of: storage.mutableString.substring(with: tag).uppercased()) ?? 0
            replaceElsewhere(tag, with: Theme.tags[(kind + 1) % Theme.tags.count])
        case .link(let link):
            onOpenLink(link)
        }
    }

    /// File that an image path in a note refers to, if it exists in the vault.
    nonisolated static func localImage(_ link: String, in folder: URL) -> URL? {
        guard !link.isEmpty, !link.contains("://"), !link.hasPrefix("/") else { return nil }
        let path = link.removingPercentEncoding ?? link
        let url = folder.appending(path: path).standardizedFileURL
        guard url.path.hasPrefix(Vault.root.standardizedFileURL.path + "/"),
            FileManager.default.fileExists(atPath: url.path)
        else { return nil }
        return url
    }
}

// MARK: - Delegates

extension NoteEditor: UITextViewDelegate {
    func textViewDidChange(_ textView: UITextView) { textChanged() }

    func textViewDidChangeSelection(_ textView: UITextView) { updateRevealed() }

    func textViewDidBeginEditing(_ textView: UITextView) {
        (isEditing, wasWrittenIn) = (true, true)
        withAnimation(.glide) { state.isEditing = true }
        self.textView.onWriting(true)
        updateRevealed()
        blocks.caretMoved()
        suggestions.update()
    }

    func textViewDidEndEditing(_ textView: UITextView) {
        isEditing = false
        suggestions.close()
        withAnimation(.glide) { state.isEditing = false }
        self.textView.onWriting(false)
        textChanged()
        updateRevealed()
        blocks.caretMoved()
    }

    func textView(
        _ textView: UITextView, shouldChangeTextIn range: NSRange, replacementText new: String
    ) -> Bool {
        guard textView.markedTextRange == nil else { return true }
        if language == .typst { return new != "\n" || !perform(.lineBreak) }
        if new == "\n" { return !suggestions.accept() && !perform(.lineBreak) }
        let isBackspace = new.isEmpty && selection.length == 0 && NSMaxRange(range) == selection.location
        if isBackspace, let picture = spans.touching(selection.location).first(where: {
            $0.kind == .image && $0.start < selection.location && selection.location <= $0.end
        }) {
            removeImage(picture)
            return false
        }
        return !(isBackspace && perform(.delete))
    }

    func textView(
        _ textView: UITextView, editMenuForTextIn range: NSRange, suggestedActions: [UIMenuElement]
    ) -> UIMenu? {
        guard let link = link(at: range.location) else { return nil }
        let open = UIAction(title: "打開連結") { [weak self] _ in self?.onOpenLink(link) }
        return UIMenu(children: [open] + suggestedActions)
    }
}

extension NoteEditor: NSTextStorageDelegate {
    nonisolated func textStorage(
        _ storage: NSTextStorage, didProcessEditing mask: NSTextStorage.EditActions,
        range: NSRange, changeInLength delta: Int
    ) {
        guard mask.contains(.editedCharacters) else { return }
        MainActor.assumeIsolated {
            known = nil
            blocks.textChanged()
            guard let earlier = pending else {
                pending = (range, delta)
                return
            }
            let start = min(earlier.range.location, range.location)
            let end = max(NSMaxRange(earlier.range) + delta, NSMaxRange(range))
            pending = (NSRange(location: start, length: end - start), earlier.delta + delta)
        }
    }
}

extension NoteEditor: NSLayoutManagerDelegate {
    /// Turns collapsed characters into control characters, which can be given no width.
    nonisolated func layoutManager(
        _ layout: NSLayoutManager,
        shouldGenerateGlyphs glyphs: UnsafePointer<CGGlyph>,
        properties: UnsafePointer<NSLayoutManager.GlyphProperty>,
        characterIndexes: UnsafePointer<Int>,
        font: UIFont,
        forGlyphRange range: NSRange
    ) -> Int {
        guard let storage = layout.textStorage else { return 0 }
        var changed: [NSLayoutManager.GlyphProperty]?
        var known = NSRange(location: 0, length: 0)
        var isCollapsed = false
        for i in 0..<range.length {
            let character = characterIndexes[i]
            if !NSLocationInRange(character, known) {
                isCollapsed = storage.attribute(.collapsed, at: character, effectiveRange: &known) != nil
            }
            guard isCollapsed else { continue }
            if changed == nil {
                changed = Array(UnsafeBufferPointer(start: properties, count: range.length))
            }
            changed?[i] = .controlCharacter
        }
        guard let changed else { return 0 }
        layout.setGlyphs(
            glyphs, properties: changed, characterIndexes: characterIndexes, font: font,
            forGlyphRange: range)
        return range.length
    }

    nonisolated func layoutManager(
        _ layout: NSLayoutManager, shouldUse action: NSLayoutManager.ControlCharacterAction,
        forControlCharacterAt character: Int
    ) -> NSLayoutManager.ControlCharacterAction {
        layout.textStorage?.attribute(.collapsed, at: character, effectiveRange: nil) == nil
            ? action : .zeroAdvancement
    }

    /// Punctuation that closes something never begins a line. The system knows that as well, but not
    /// with hidden marks in between.
    nonisolated func layoutManager(
        _ layout: NSLayoutManager, shouldBreakLineByWordBeforeCharacterAt character: Int
    ) -> Bool {
        guard let storage = layout.textStorage else { return true }
        let text = storage.mutableString
        var next = character
        var hidden = NSRange()
        while next < text.length, storage.attribute(.collapsed, at: next, effectiveRange: &hidden) != nil {
            next = NSMaxRange(hidden)
        }
        guard next > character, next < text.length, let letter = UnicodeScalar(text.character(at: next)) else { return true }
        return !Self.closing.contains(letter)
    }

    private nonisolated static let closing = CharacterSet(charactersIn: "、，。．；：？！）」』】》〉〕…,.;:?!)]}")

    /// Gives every line the height and baseline of its style.
    nonisolated func layoutManager(
        _ layout: NSLayoutManager,
        shouldSetLineFragmentRect rect: UnsafeMutablePointer<CGRect>,
        lineFragmentUsedRect used: UnsafeMutablePointer<CGRect>,
        baselineOffset: UnsafeMutablePointer<CGFloat>,
        in container: NSTextContainer,
        forGlyphRange glyphs: NSRange
    ) -> Bool {
        guard let storage = layout.textStorage, glyphs.length > 0 else { return false }
        let text = storage.mutableString
        let first = layout.characterIndexForGlyph(at: glyphs.location)
        let last = layout.characterIndexForGlyph(at: NSMaxRange(glyphs) - 1)
        guard let line = storage.attribute(.line, at: first, effectiveRange: nil) as? LineStyle else {
            return false
        }
        let newline = UInt16(UnicodeScalar("\n").value)
        let before = first == 0 || text.character(at: first - 1) == newline ? line.before : 0
        let after = last + 1 >= text.length || text.character(at: last) == newline ? line.after : 0
        rect.pointee.size.height = before + line.height + after
        used.pointee.origin.y = rect.pointee.minY
        used.pointee.size.height = rect.pointee.height
        baselineOffset.pointee = before + line.baseline
        return true
    }
}

private extension NSMutableString {
    /// A copy in one piece of memory, which everything that reads it goes through at once.
    var contiguous: String {
        guard length > 0 else { return "" }
        let count = length
        let units = UnsafeMutablePointer<unichar>.allocate(capacity: count)
        defer { units.deallocate() }
        getCharacters(units, range: NSRange(location: 0, length: count))
        guard let copy = CFStringCreateWithCharactersNoCopy(nil, units, count, kCFAllocatorNull) else { return self as String }
        // Half of a pair, which is there for a moment at most, becomes a single letter as well.
        return String(unsafeUninitializedCapacity: 3 * count) { buffer in
            var used = 0
            CFStringGetBytes(
                copy, CFRange(location: 0, length: count), CFStringBuiltInEncodings.UTF8.rawValue, UInt8(ascii: "?"), false,
                buffer.baseAddress, buffer.count, &used)
            return used
        }
    }
}

/// A place in the text that something is wrong with.
struct Problem: Equatable {
    /// Which message is about it.
    var message: Int
    var range: NSRange
    var isError: Bool
}

private extension NSRange {
    mutating func formUnion(_ other: NSRange) { self = NSUnionRange(self, other) }

    func touches(_ location: Int) -> Bool { self.location <= location && location <= NSMaxRange(self) }

    /// Where this range from before a change is after it. The change made `edited`, `delta` longer than
    /// what was there.
    func moved(by delta: Int, at edited: NSRange) -> NSRange {
        let (from, to) = (location, NSMaxRange(self))
        let start = from < edited.location ? from : max(from + delta, edited.location)
        let end = max(to <= edited.location ? to : to + delta, start)
        return NSRange(location: start, length: end - start)
    }

    /// Whether that change was made in this range or right beside it.
    func isTouched(by edited: NSRange, _ delta: Int) -> Bool {
        let end = NSMaxRange(edited) - delta
        return edited.location <= NSMaxRange(self) && end >= location
    }
}

extension NoteEditor {
    /// Give visible pictures their own hit targets so text selection doesn't steal long presses.
    func pictureFrames(in bounds: CGRect) -> [(Span, URL, CGRect)] {
        guard storage.length > 0, spans.has(.image) else { return [] }
        let inset = textView.textContainerInset
        let rect = bounds.offsetBy(dx: -inset.left, dy: -inset.top)
        let glyphs = layout.glyphRange(forBoundingRect: rect, in: textView.textContainer)
        let visible = layout.characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)
        var frames: [(Span, URL, CGRect)] = []
        for span in spans.touching(visible) where span.kind == .image && NSIntersectionRange(span.range, visible).length > 0 {
            guard span.end <= storage.length,
                let line = storage.attribute(.line, at: span.start, effectiveRange: nil) as? LineStyle,
                let picture = line.picture else { continue }
            let glyph = layout.glyphIndexForCharacter(at: span.end - 1)
            let fragment = layout.lineFragmentRect(forGlyphAt: glyph, effectiveRange: nil)
            let origin = CGPoint(x: inset.left + fragment.minX + line.indent,
                                 y: inset.top + fragment.maxY - picture.size.height)
            frames.append((span, picture.url, CGRect(origin: origin, size: picture.size)))
        }
        return frames
    }
}
