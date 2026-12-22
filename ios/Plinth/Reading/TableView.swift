import SwiftUI

/// A table as the editor draws it, with text that can be selected and links that can be followed.
struct TableView: View {
    let table: Block.Table
    let size: CGFloat
    @Environment(\.theme) private var theme

    var body: some View {
        let columns = table.rows.map(\.count).max() ?? 0
        TableLayout(columns: columns) {
            ForEach(table.rows.indices, id: \.self) { row in
                ForEach(0..<columns, id: \.self) { column in
                    let isHead = row == 0 && table.hasHeader
                    RunsView(
                        runs: table.rows[row].indices.contains(column) ? table.rows[row][column] : [],
                        size: size * Rhythm.table, weight: isHead ? .bold : .regular, line: Rhythm.tableLine
                    )
                    .multilineTextAlignment(textAlignment(of: column))
                    .padding(.vertical, TableDrawing.padding.height)
                    .padding(.horizontal, TableDrawing.padding.width)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: alignment(of: column))
                    .background { if isHead { theme.tableHead.color } }
                    .overlay(alignment: .top) {
                        if row > 0 { Rectangle().fill(theme.border.color).frame(height: 1).offset(y: -0.5) }
                    }
                }
            }
        }
        .clipShape(.rect(cornerRadius: 12))
        .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.border.color) }
    }

    private func alignment(of column: Int) -> Alignment {
        switch table.alignments.indices.contains(column) ? table.alignments[column] : "" {
        case "center": .top
        case "right": .topTrailing
        default: .topLeading
        }
    }

    private func textAlignment(of column: Int) -> TextAlignment {
        switch table.alignments.indices.contains(column) ? table.alignments[column] : "" {
        case "center": .center
        case "right": .trailing
        default: .leading
        }
    }
}

/// Cells row by row, in columns that share the width of the page.
private struct TableLayout: Layout {
    let columns: Int

    private func measure(_ cells: Subviews, in width: CGFloat) -> (columns: [CGFloat], rows: [CGFloat]) {
        guard columns > 0 else { return ([], []) }
        let natural = (0..<columns).map { column in
            stride(from: column, to: cells.count, by: columns).map { ceil(cells[$0].sizeThatFits(.unspecified).width) + 1 }
                .reduce(TableDrawing.narrowest, max)
        }
        let widths = TableDrawing.fit(natural, into: width)
        let rows = stride(from: 0, to: cells.count, by: columns).map { row in
            (0..<columns).map { ceil(cells[row + $0].sizeThatFits(.init(width: widths[$0], height: nil)).height) }.max() ?? 0
        }
        return (widths, rows)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let (columns, rows) = measure(subviews, in: proposal.width ?? .infinity)
        return CGSize(width: columns.reduce(0, +), height: rows.reduce(0, +))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let (columns, rows) = measure(subviews, in: bounds.width)
        var y = bounds.minY
        for (row, height) in rows.enumerated() {
            var x = bounds.minX
            for (column, width) in columns.enumerated() {
                subviews[row * self.columns + column].place(
                    at: CGPoint(x: x, y: y), proposal: ProposedViewSize(width: width, height: height))
                x += width
            }
            y += height
        }
    }
}
