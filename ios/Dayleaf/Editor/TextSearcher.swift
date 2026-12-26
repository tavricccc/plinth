import UIKit

/// Searches and replaces only visible text, skipping collapsed Markdown syntax and comments.
@MainActor
final class VisibleTextSearcher: NSObject, UITextSearching {
    typealias DocumentIdentifier = AnyHashable

    weak var textView: MarkdownTextView?
    private var highlights: [NSRange: [UIView]] = [:]

    init(textView: MarkdownTextView) {
        self.textView = textView
    }

    var selectedTextRange: UITextRange? {
        guard let textView, textView.isFirstResponder else { return nil }
        return textView.selectedTextRange
    }
    var supportsTextReplacement: Bool { textView?.isEditable ?? false }

    func compare(_ foundRange: UITextRange, toRange: UITextRange, document: AnyHashable?) -> ComparisonResult {
        guard let textView else { return .orderedSame }
        let start = textView.beginningOfDocument
        let a = textView.offset(from: start, to: foundRange.start)
        let b = textView.offset(from: start, to: toRange.start)
        if a < b { return .orderedAscending }
        if a > b { return .orderedDescending }
        let ae = textView.offset(from: start, to: foundRange.end)
        let be = textView.offset(from: start, to: toRange.end)
        if ae < be { return .orderedAscending }
        if ae > be { return .orderedDescending }
        return .orderedSame
    }

    func performTextSearch(
        queryString: String, options: UITextSearchOptions,
        resultAggregator: UITextSearchAggregator<AnyHashable>
    ) {
        guard let textView else {
            resultAggregator.finishedSearching()
            return
        }
        for match in textView.visibleMatches(for: queryString, options: options) {
            if let range = textView.textRange(for: match) {
                resultAggregator.foundRange(range, searchString: queryString, document: 0)
            }
        }
        resultAggregator.finishedSearching()
    }

    func decorate(
        foundTextRange: UITextRange, document: AnyHashable?, usingStyle: UITextSearchFoundTextStyle
    ) {
        guard let textView else { return }
        let nsRange = textView.nsRange(for: foundTextRange)
        highlights.removeValue(forKey: nsRange)?.forEach { $0.removeFromSuperview() }
        guard nsRange.length > 0, NSMaxRange(nsRange) <= textView.textStorage.length else { return }
        let color: UIColor? = switch usingStyle {
        case .normal: nil
        case .found: (textView.editor?.theme.accent.fill ?? .systemYellow).withAlphaComponent(0.22)
        case .highlighted: (textView.editor?.theme.accent.fill ?? .systemYellow).withAlphaComponent(0.45)
        @unknown default: nil
        }
        guard let color else { return }
        var views: [UIView] = []
        for rect in textView.selectionRects(for: foundTextRange) where !rect.rect.isEmpty {
            let view = UIView(frame: rect.rect)
            view.backgroundColor = color
            view.layer.cornerRadius = 3
            view.isUserInteractionEnabled = false
            textView.insertSubview(view, aboveSubview: textView.page)
            views.append(view)
        }
        highlights[nsRange] = views
    }

    func clearAllDecoratedFoundText() {
        for views in highlights.values { views.forEach { $0.removeFromSuperview() } }
        highlights.removeAll()
    }

    func shouldReplace(foundTextRange: UITextRange, document: AnyHashable?, withText: String) -> Bool {
        textView?.isEditable ?? false
    }

    func replace(foundTextRange: UITextRange, document: AnyHashable?, withText: String) {
        guard let textView else { return }
        textView.replace(foundTextRange, withText: withText)
        textView.editor?.textChanged()
    }

    func replaceAll(queryString: String, options: UITextSearchOptions, withText: String) {
        textView?.replaceVisibleMatches(for: queryString, with: withText, options: options)
    }

    func scrollRangeToVisible(_ range: UITextRange, inDocument: AnyHashable?) {
        guard let textView else { return }
        textView.scrollRangeToVisible(textView.nsRange(for: range))
    }
}
