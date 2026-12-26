import CoreGraphics

/// Sizes of text next to that of the body.
enum TextScale {
    /// Headings stand out by their weight; they are only a little larger.
    static func heading(_ level: Int) -> CGFloat {
        switch level {
        case 1: 1.35
        case 2: 1.2
        case 3: 1.08
        default: 1
        }
    }
}

/// Heights and gaps next to the size of body text; the editor and the finished note share them.
enum Rhythm {
    static let line: CGFloat = 1.85
    static let headingLine: CGFloat = 1.32
    /// Between two blocks.
    static let gap: CGFloat = 0.5
    /// A heading belongs to what follows it: more space above, hardly any below.
    static let aboveHeading: CGFloat = 0.6
    static let belowHeading: CGFloat = 0.2
    /// From the middle of the letters down to their baseline. What stands beside a line is centered on
    /// that middle, which is the same for Latin and Chinese.
    static let middle: CGFloat = 0.36
    /// Lines of code, whose letters are a little smaller.
    static let codeSize: CGFloat = 0.86
    static let codeLine: CGFloat = 1.55
    /// Above and below the code in its block, which is where the editor has the fences.
    static let codeEdge: CGFloat = 1
    static let table: CGFloat = 0.94
    static let tableLine: CGFloat = 1.35
    /// A link that stands as a card.
    static let card: CGFloat = 3.1
}

/// Space between the columns of a nested list item and its text.
enum ListMetrics {
    static let markerWidth: CGFloat = 26
    static let column: CGFloat = 9
    static let quoteWidth: CGFloat = 14
    /// Width of the bar beside a quote.
    static let quoteBar: CGFloat = 3
    /// Room for the icon of a callout, between the bar and the text.
    static let alertIcon: CGFloat = 27
}
