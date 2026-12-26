import UIKit

extension NSAttributedString.Key {
    /// `LineStyle` of a paragraph.
    static let line = NSAttributedString.Key("dayleaf.line")
    /// Characters that take no space; the caret passes over them.
    static let collapsed = NSAttributedString.Key("dayleaf.collapsed")
}

/// Height of the lines of a paragraph and what is drawn beside its text.
final class LineStyle: NSObject {
    enum Marker {
        case bullet(level: Int)
        case number(String)
        case task(done: Bool)
    }

    struct CodeEdge: OptionSet {
        let rawValue: Int
        static let top = CodeEdge(rawValue: 1)
        static let bottom = CodeEdge(rawValue: 2)
    }

    enum Card: Equatable {
        /// Another note.
        case page
        /// Another note, as `![[note]]`.
        case note(NoteEmbed)
        case web(WebLink)
    }

    struct Picture {
        var url: URL
        var size: CGSize
    }

    /// Text size the line is centered for.
    var textSize: CGFloat
    var height: CGFloat
    /// Space above the first and below the last line.
    var before: CGFloat = 0
    var after: CGFloat = 0
    /// Start of the text, right of quote bars and list markers.
    var indent: CGFloat = 0
    var quoteDepth = 0
    /// Kind of the callout that the paragraph is in.
    var alert: Int?
    /// The paragraph is the tag of the callout, like `[!TIP]`. Its icon stands beside the next one.
    var isAlertTag = false
    /// There is nothing but the tag, so that the icon stands beside itself.
    var isAlertEmpty = false
    var marker: Marker?
    /// Edges of the code block that this paragraph forms; `nil` outside code.
    var code: CodeEdge?
    var isRule = false
    var picture: Picture?
    /// The first line of a table that is drawn instead of its Markdown.
    var table: TableDrawing?
    /// The paragraph is a link and nothing else, which is drawn as a card.
    var card: Card?
    var isHeading = false
    /// How much higher the text is than the middle of the line, for a second line below it.
    var lift: CGFloat = 0

    init(textSize: CGFloat, height: CGFloat) {
        self.textSize = textSize
        self.height = height
    }

    /// Distance from the top of a line to its baseline. Measured from the text size rather than
    /// from the font, so that Latin and Chinese lines sit at the same height.
    var baseline: CGFloat { height / 2 + textSize * Rhythm.middle - lift }
}
