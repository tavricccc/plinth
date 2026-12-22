import UIKit

/// Turns the spans of the Rust core into text attributes, paragraph by paragraph.
struct Styler {
    var theme: Theme
    /// Size of body text in points.
    var size: CGFloat
    /// Width available to text and pictures.
    var width: CGFloat
    /// Folder that relative image paths start from.
    var folder: URL
    /// What `![[…]]` leads to.
    var embed: (String) -> NoteEmbed

    /// Width of the line around letters that have no bold face, in percent of their size.
    private static let outline = -3.5
    private static let newline = UInt16(UnicodeScalar("\n").value)
    private static let bracket = UInt16(UnicodeScalar("[").value)
    private static let h = UInt16(UnicodeScalar("h").value)

    var bodyLine: LineStyle {
        LineStyle(textSize: size, height: (size * Rhythm.line).rounded())
    }

    /// Attributes of plain text, also used for what is being typed.
    func body(_ line: LineStyle) -> [NSAttributedString.Key: Any] {
        [
            .font: UIFont.document(size),
            .foregroundColor: theme.text.ui,
            .paragraphStyle: Self.paragraph(indent: line.indent),
            .line: line,
        ]
    }

    /// Restyles the paragraphs in `range`. `isRevealed` tells whether the markers of a construct
    /// are shown.
    func apply(
        to storage: NSTextStorage, range: NSRange, spans: SpanList, isRevealed: (NSRange) -> Bool
    ) {
        let text = storage.mutableString
        var range = text.paragraphRange(for: range)
        // The gap below depends on what is above it.
        if NSMaxRange(range) < text.length {
            range = range.union(text.paragraphRange(for: NSRange(location: NSMaxRange(range), length: 0)))
        }
        guard range.length > 0 else { return }
        // Spans are sorted by start, so one pass over both lists is enough.
        var next = spans.firstIndex(endingAfter: range.location)
        var open: [Span] = []

        storage.beginEditing()
        var location = range.location
        while location < NSMaxRange(range) {
            let paragraph = text.paragraphRange(for: NSRange(location: location, length: 0))
            while next < spans.count, spans[next].start < NSMaxRange(paragraph) {
                open.append(spans[next])
                next += 1
            }
            open.removeAll { $0.end <= paragraph.location }
            style(paragraph, in: storage, spans: open, isRevealed: isRevealed)
            location = NSMaxRange(paragraph)
        }
        storage.endEditing()
    }

    private func style(
        _ paragraph: NSRange, in storage: NSTextStorage, spans: [Span],
        isRevealed: (NSRange) -> Bool
    ) {
        let text = storage.mutableString
        var content = paragraph
        while content.length > 0,
            [Self.newline, 13].contains(text.character(at: NSMaxRange(content) - 1))
        {
            content.length -= 1
        }
        let line = bodyLine
        var font = UIFont.document(size)
        var color = theme.text.ui
        var tail: CGFloat = 0
        var isBold = false

        // What the whole paragraph is.
        for span in spans {
            switch span.kind {
            case .heading:
                line.textSize = (size * TextScale.heading(span.a)).rounded()
                line.height = (line.textSize * Rhythm.headingLine).rounded()
                line.before = paragraph.location == 0 ? 0 : (size * Rhythm.aboveHeading).rounded()
                line.isHeading = true
                font = .document(line.textSize, bold: true)
                isBold = true
            case .codeBlock:
                let isFirst = span.start >= paragraph.location
                let isLast = span.end <= NSMaxRange(paragraph)
                line.code = LineStyle.CodeEdge()
                if isFirst { line.code?.insert(.top) }
                if isLast { line.code?.insert(.bottom) }
                line.textSize = (size * Rhythm.codeSize).rounded()
                let words = isFirst || isLast ? text.substring(with: content).trimmingCharacters(in: .whitespaces) : ""
                line.height = words.hasPrefix("```") || words.hasPrefix("~~~")
                    ? (size * Rhythm.codeEdge).rounded() : (line.textSize * Rhythm.codeLine).rounded()
                line.indent = 14
                tail = -14
                font = .monospacedSystemFont(ofSize: line.textSize, weight: .regular)
            case .frontMatter, .table:
                line.textSize = (size * 0.82).rounded()
                line.height = (line.textSize * 1.55).rounded()
                font = .monospacedSystemFont(ofSize: line.textSize, weight: .regular)
                if span.kind == .frontMatter { color = theme.textDim.ui }
            case .math where text.character(at: span.start) == UInt16(UnicodeScalar("$").value):
                font = .monospacedSystemFont(ofSize: size * 0.9, weight: .regular)
            case .quote:
                line.quoteDepth = span.a
                line.indent += CGFloat(span.a) * ListMetrics.quoteWidth
            case .bullet, .ordered, .task:
                line.indent += CGFloat(span.a) * ListMetrics.column + ListMetrics.markerWidth
                switch span.kind {
                case .bullet: line.marker = .bullet(level: span.a / 2)
                case .task: line.marker = .task(done: span.b == 1)
                default:
                    let mark = text.substring(with: span.range)
                    line.marker = .number(mark.trimmingCharacters(in: .whitespaces))
                }
            case .separator:
                let above = paragraph.location > 0
                    ? storage.attribute(.line, at: paragraph.location - 1, effectiveRange: nil) as? LineStyle : nil
                line.height = (size * (above?.isHeading == true ? Rhythm.belowHeading : Rhythm.gap)).rounded()
            case .rule:
                line.isRule = !isRevealed(span.range)
            default:
                break
            }
        }

        // The line between two paragraphs of a quote is the gap that they have elsewhere.
        if line.quoteDepth > 0, line.marker == nil, !isRevealed(paragraph),
            text.substring(with: content).allSatisfy({ $0 == ">" || $0 == " " })
        {
            line.height = (size * Rhythm.gap).rounded()
        }

        var isTagHidden = false
        if let alert = spans.first(where: { $0.kind == .alert }) {
            line.alert = alert.a
            line.indent += ListMetrics.alertIcon
            line.isAlertTag = alert.b == 1
            isTagHidden = line.isAlertTag && !isRevealed(alert.range)
            color = theme.text.ui
        }
        var revealed = true
        if isTagHidden {
            let next = NSMaxRange(paragraph)
            line.isAlertEmpty = next >= text.length || text.character(at: next) != UInt16(UnicodeScalar(">").value)
            if !line.isAlertEmpty {
                line.height = 1
                revealed = false
            }
        }
        if let picture = spans.first(where: { $0.kind == .image && $0.range == content }),
            let url = NoteEditor.localImage(text.substring(with: picture.extra), in: folder)
                ?? RemotePicture.file(text.substring(with: picture.extra)),
            let size = PictureCache.size(of: url, fitting: width - line.indent)
        {
            revealed = isRevealed(picture.range)
            line.picture = .init(url: url, size: size)
            if revealed {
                line.after = size.height + 6
            } else {
                line.height = 1
                line.after = size.height - 1
            }
        }

        if line.marker == nil, line.quoteDepth == 0, line.code == nil,
            let table = spans.first(where: { $0.kind == .table }), !isRevealed(table.range)
        {
            // The first of its lines makes room for all of it.
            let isFirst = table.start >= paragraph.location
            let drawing = isFirst
                ? TableDrawing(text.substring(with: table.range), theme: theme, textSize: size * Rhythm.table, width: width) : nil
            if !isFirst || drawing != nil {
                line.height = 1
                line.table = drawing
                // Its other lines are there as well, each as low as can be.
                let lines = text.substring(with: table.range).trimmingCharacters(in: .newlines).components(separatedBy: "\n").count
                line.after = drawing.map { $0.size.height - CGFloat(lines) } ?? 0
                revealed = false
            }
        }

        if line.marker == nil, line.quoteDepth == 0, line.code == nil, content.length > 4,
            text.substring(with: NSRange(location: content.location, length: 2)) == "[[",
            spans.contains(where: { $0.kind == .marker && $0.extra == content })
        {
            line.card = .page
        }
        var embed: NoteEmbed?
        if line.marker == nil, line.quoteDepth == 0, line.code == nil,
            let span = spans.first(where: { $0.kind == .embed && NSIntersectionRange($0.range, content).length > 0 }),
            text.substring(with: content).hasPrefix("![["),
            spans.contains(where: { $0.kind == .marker && $0.extra == content })
        {
            let note = self.embed(text.substring(with: span.extra))
            embed = note
            line.card = .note(note)
            if note == .missing { color = theme.textMuted.ui }
        }
        var link: WebLink?
        if line.card == nil, line.marker == nil, line.quoteDepth == 0, line.code == nil, content.length > 10,
            [Self.bracket, Self.h].contains(text.character(at: content.location)), !isRevealed(content)
        {
            link = WebLink(text.substring(with: content))
            line.card = link.map(LineStyle.Card.web)
        }
        if line.card != nil {
            line.height = (size * Rhythm.card).rounded()
            line.indent = link == nil ? 46 : 58
            tail = -36
            font = .document(link == nil ? size : size * 0.94, bold: true)
            isBold = true
            if link?.isTitled == true || embed?.detail != nil && !isRevealed(content) { line.lift = (size * 0.54).rounded() }
        }

        let style = Self.paragraph(
            indent: line.indent, tail: tail, isSingleLine: line.card != nil)
        storage.setAttributes(
            [.font: font, .foregroundColor: color, .paragraphStyle: style, .line: line],
            range: paragraph
        )
        if isBold, Typeface.current.lacksBold { storage.addAttribute(.strokeWidth, value: Self.outline, range: paragraph) }
        if !revealed {
            storage.addAttribute(.collapsed, value: true, range: content)
            return
        }
        if let link {
            // Only the title is left to see.
            let title = NSRange(location: content.location + link.title.location, length: link.title.length)
            let before = NSRange(location: content.location, length: title.location - content.location)
            let after = NSRange(location: NSMaxRange(title), length: NSMaxRange(content) - NSMaxRange(title))
            for range in [before, after] where range.length > 0 {
                storage.addAttribute(.collapsed, value: true, range: range)
            }
            return
        }
        if case .task(done: false) = line.marker { fadeTokens(in: content, of: storage) }
        for span in spans {
            let range = NSIntersectionRange(span.range, content)
            if line.card != nil, [.link, .embed].contains(span.kind) { continue }
            if range.length > 0 { decorate(range, with: span, in: storage, isRevealed: isRevealed) }
        }
    }

    private func decorate(
        _ range: NSRange, with span: Span, in storage: NSTextStorage, isRevealed: (NSRange) -> Bool
    ) {
        func add(_ key: NSAttributedString.Key, _ value: Any) {
            storage.addAttribute(key, value: value, range: range)
        }
        switch span.kind {
        case .strong:
            changeFonts(in: range, of: storage) { font in
                let isMono = font.fontDescriptor.symbolicTraits.contains(.traitMonoSpace)
                return isMono
                    ? .monospacedSystemFont(ofSize: font.pointSize, weight: .semibold)
                    : .document(font.pointSize, bold: true)
            }
            if Typeface.current.lacksBold { add(.strokeWidth, Self.outline) }
        case .emphasis:
            // Slants Chinese as well, which has no italic font.
            add(.obliqueness, 0.18)
        case .strike:
            add(.strikethroughStyle, NSUnderlineStyle.single.rawValue)
        case .highlight:
            add(.backgroundColor, theme.highlight.ui)
        case .code:
            changeFonts(in: range, of: storage) { font in
                .monospacedSystemFont(ofSize: font.pointSize * 0.9, weight: .regular)
            }
            add(.backgroundColor, theme.codeInline.ui)
        case .link, .image:
            add(.underlineStyle, NSUnderlineStyle.single.rawValue)
            add(.underlineColor, theme.textDim.ui)
        case .embed:
            add(.underlineStyle, NSUnderlineStyle.single.rawValue)
            add(.underlineColor, theme.textDim.ui)
            if embed(storage.mutableString.substring(with: span.extra)) == .missing {
                add(.foregroundColor, theme.textMuted.ui)
            }
        case .math:
            changeFonts(in: range, of: storage) { font in
                .monospacedSystemFont(ofSize: font.pointSize, weight: .regular)
            }
        case .taskDone:
            add(.foregroundColor, theme.textDim.ui)
            add(.strikethroughStyle, NSUnderlineStyle.single.rawValue)
        case .marker:
            if isRevealed(span.extra) {
                add(.foregroundColor, theme.textDim.ui)
            } else {
                add(.collapsed, true)
            }
        case .hidden, .bullet, .ordered, .task:
            add(.collapsed, true)
        case .alert, .heading, .codeBlock, .quote, .frontMatter, .rule, .table, .separator, .unknown:
            break
        }
    }

    private func changeFonts(
        in range: NSRange, of storage: NSTextStorage, _ change: (UIFont) -> UIFont
    ) {
        storage.enumerateAttribute(.font, in: range) { value, range, _ in
            guard let font = value as? UIFont else { return }
            storage.addAttribute(.font, value: change(font), range: range)
        }
    }

    private static let tokens = try! NSRegularExpression(
        pattern: "(?<=\\s)(?:#[\\p{L}\\p{N}_/-]*\\p{L}[\\p{L}\\p{N}_/-]*|@\\d{4}-\\d{2}-\\d{2})(?=\\s|$)")

    /// The tags and the date of a task step back behind what it says.
    private func fadeTokens(in range: NSRange, of storage: NSTextStorage) {
        for match in Self.tokens.matches(in: storage.string, range: range) {
            storage.addAttribute(.foregroundColor, value: theme.textMuted.ui, range: match.range)
        }
    }

    private static func paragraph(
        indent: CGFloat, tail: CGFloat = 0, isSingleLine: Bool = false
    ) -> NSParagraphStyle {
        let style = NSMutableParagraphStyle()
        if isSingleLine { style.lineBreakMode = .byTruncatingTail }
        style.firstLineHeadIndent = indent
        style.headIndent = indent
        style.tailIndent = tail
        return style
    }
}
