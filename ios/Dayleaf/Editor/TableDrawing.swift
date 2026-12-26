import UIKit

/// A table laid out to be drawn in the place of its Markdown. Columns share the width of the page;
/// text that has no room wraps in its cell.
final class TableDrawing {
    static let padding = CGSize(width: 12, height: 8)
    static let narrowest: CGFloat = 44

    let size: CGSize
    private let cells: [[NSAttributedString]]
    private let columns: [CGFloat]
    private let rows: [CGFloat]
    private let hasHeader: Bool
    private let theme: Theme

    /// `nil` when `source` is no table.
    init?(_ source: String, theme: Theme, textSize: CGFloat, width: CGFloat) {
        guard case .table(let table)? = DayleafCore.parse(source).blocks.first,
            let count = table.rows.map(\.count).max(), count > 0
        else { return nil }
        self.theme = theme
        hasHeader = table.hasHeader
        let cells = table.rows.enumerated().map { index, row in
            (0..<count).map { column in
                let alignment: NSTextAlignment = switch table.alignments.indices.contains(column) ? table.alignments[column] : "" {
                case "center": .center
                case "right": .right
                default: .left
                }
                return Self.text(
                    row.indices.contains(column) ? row[column] : [], bold: index == 0 && table.hasHeader, theme: theme,
                    size: textSize, alignment: alignment)
            }
        }
        let gap = 2 * Self.padding.width
        let natural = (0..<count).map { column in
            max(Self.narrowest, cells.map { ceil($0[column].size().width) + gap + 1 }.max() ?? 0)
        }
        let columns = Self.fit(natural, into: width)
        let rows = cells.map { row in
            let heights = zip(row, columns).map { text, width in
                text.boundingRect(
                    with: CGSize(width: width - gap, height: .greatestFiniteMagnitude),
                    options: [.usesLineFragmentOrigin, .usesFontLeading], context: nil).height
            }
            return max(ceil(heights.max() ?? 0), (textSize * Rhythm.tableLine).rounded()) + 2 * Self.padding.height
        }
        (self.cells, self.columns, self.rows) = (cells, columns, rows)
        size = CGSize(width: columns.reduce(0, +), height: rows.reduce(0, +))
    }

    /// Narrow columns keep their width; the wide ones share what is left.
    static func fit(_ natural: [CGFloat], into width: CGFloat) -> [CGFloat] {
        guard natural.reduce(0, +) > width else { return natural }
        var widths = natural
        var open = Set(natural.indices)
        var left = width
        while !open.isEmpty {
            let share = left / CGFloat(open.count)
            let small = open.filter { natural[$0] <= share }
            if small.isEmpty {
                for column in open { widths[column] = max(narrowest, floor(share)) }
                break
            }
            for column in small { left -= natural[column] }
            open.subtract(small)
        }
        return widths
    }

    func draw(at origin: CGPoint) {
        guard let context = UIGraphicsGetCurrentContext() else { return }
        let frame = CGRect(origin: origin, size: size)
        let outline = UIBezierPath(roundedRect: frame.insetBy(dx: 0.5, dy: 0.5), cornerRadius: 12)
        context.saveGState()
        outline.addClip()
        if hasHeader, let first = rows.first {
            theme.tableHead.ui.setFill()
            context.fill(CGRect(x: frame.minX, y: frame.minY, width: frame.width, height: first))
        }
        var y = frame.minY
        for (row, height) in zip(cells, rows) {
            // Drawing text changes the color.
            theme.border.ui.setFill()
            if y > frame.minY { context.fill(CGRect(x: frame.minX, y: y - 0.5, width: frame.width, height: 1)) }
            var x = frame.minX
            for (text, width) in zip(row, columns) {
                let inside = CGRect(x: x, y: y, width: width, height: height)
                    .insetBy(dx: Self.padding.width, dy: Self.padding.height)
                text.draw(with: inside, options: [.usesLineFragmentOrigin, .usesFontLeading], context: nil)
                x += width
            }
            y += height
        }
        context.restoreGState()
        theme.border.ui.setStroke()
        outline.lineWidth = 1
        outline.stroke()
    }

    private static func text(
        _ runs: [Run], bold: Bool, theme: Theme, size: CGFloat, alignment: NSTextAlignment
    ) -> NSAttributedString {
        let style = NSMutableParagraphStyle()
        style.alignment = alignment
        let text = NSMutableAttributedString()
        for run in runs {
            var look: [NSAttributedString.Key: Any] = [.foregroundColor: theme.text.ui]
            look[.font] = run.code || run.math
                ? UIFont.monospacedSystemFont(ofSize: size * 0.9, weight: .regular)
                : UIFont.document(size, bold: bold || run.strong)
            if run.emphasis { look[.obliqueness] = 0.18 }
            if run.strike { look[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
            if run.code { look[.backgroundColor] = theme.codeInline.ui }
            if run.mark { look[.backgroundColor] = theme.highlight.ui }
            if run.link != nil {
                look[.underlineStyle] = NSUnderlineStyle.single.rawValue
                look[.underlineColor] = theme.textDim.ui
            }
            text.append(NSAttributedString(string: run.text, attributes: look))
        }
        text.addAttribute(.paragraphStyle, value: style, range: NSRange(location: 0, length: text.length))
        return text
    }
}
