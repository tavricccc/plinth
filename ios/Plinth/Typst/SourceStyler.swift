import UIKit

/// Colors the source of a Typst document. All of its lines are equally tall, and nothing is hidden.
struct SourceStyler {
    let theme: Theme
    let size: CGFloat
    let line: LineStyle
    /// Attributes of text without a color of its own, also used for what is being typed.
    let plain: [NSAttributedString.Key: Any]
    private let regular: UIFont
    private let bold: UIFont
    /// The font for letters of one width has no Chinese. Looking for one that has takes the system
    /// longer than all the rest of a keystroke, so the one of notes is named.
    private let chinese: UIFont
    private let boldChinese: UIFont

    init(theme: Theme, size: CGFloat) {
        (self.theme, self.size) = (theme, size)
        // Letters of one width are a little larger than others.
        let text = (size * 0.92).rounded()
        line = LineStyle(textSize: text, height: (text * Rhythm.codeLine).rounded())
        regular = .monospacedSystemFont(ofSize: text, weight: .regular)
        bold = .monospacedSystemFont(ofSize: text, weight: .bold)
        chinese = .document(text)
        boldChinese = .document(text, bold: true)
        plain = [
            .font: regular, .foregroundColor: theme.text.ui, .paragraphStyle: NSParagraphStyle.default, .line: line,
        ]
    }

    /// Styles the lines in `range` anew.
    func apply(to storage: NSTextStorage, range: NSRange, spans: SpanList, problems: [Problem]) {
        let range = storage.mutableString.paragraphRange(for: range)
        guard range.length > 0 else { return }
        storage.beginEditing()
        storage.setAttributes(plain, range: range)
        for part in Self.chinese(in: storage.mutableString, range) { storage.addAttribute(.font, value: chinese, range: part) }
        var index = spans.firstIndex(endingAfter: range.location)
        while index < spans.count, spans[index].start < NSMaxRange(range) {
            style(spans[index], in: storage, range)
            index += 1
        }
        for problem in problems {
            let part = NSIntersectionRange(problem.range, range)
            guard part.length > 0 else { continue }
            storage.addAttributes(
                [
                    .underlineStyle: NSUnderlineStyle.thick.rawValue,
                    .underlineColor: (problem.isError ? theme.error : theme.late).ui,
                ], range: part)
        }
        storage.endEditing()
    }

    /// Runs of Chinese, Japanese and Korean, with their punctuation.
    private static func chinese(in text: NSString, _ range: NSRange) -> [NSRange] {
        var letters = [unichar](repeating: 0, count: range.length)
        text.getCharacters(&letters, range: range)
        var runs: [NSRange] = []
        var start: Int?
        for (at, letter) in letters.enumerated() {
            switch letter {
            case 0x2E80...0x9FFF, 0xAC00...0xD7FF, 0xF900...0xFAFF, 0xFE30...0xFE4F, 0xFF00...0xFFEF:
                start = start ?? at
            default:
                if let from = start { runs.append(NSRange(location: range.location + from, length: at - from)) }
                start = nil
            }
        }
        if let from = start {
            runs.append(NSRange(location: range.location + from, length: letters.count - from))
        }
        return runs
    }

    private func style(_ span: Span, in storage: NSTextStorage, _ range: NSRange) {
        let part = NSIntersectionRange(span.range, range)
        guard part.length > 0 else { return }
        func add(_ key: NSAttributedString.Key, _ value: Any) { storage.addAttribute(key, value: value, range: part) }
        func embolden() {
            add(.font, bold)
            for run in Self.chinese(in: storage.mutableString, part) {
                storage.addAttribute(.font, value: boldChinese, range: run)
            }
        }
        switch span.kind {
        case .heading:
            embolden()
            add(.foregroundColor, color(Theme.headingColor))
        case .strong: embolden()
        // Chinese has no slanted letters.
        case .emphasis: add(.obliqueness, 0.16)
        case .link: add(.foregroundColor, theme.accent.text)
        case .token: add(.foregroundColor, color(span.a))
        default: break
        }
    }

    private func color(_ index: Int) -> UIColor {
        theme.syntax.indices.contains(index) ? theme.syntax[index].ui : theme.text.ui
    }
}
