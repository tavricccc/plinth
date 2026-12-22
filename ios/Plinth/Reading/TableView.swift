import SwiftUI

struct TableView: View {
    let table: Block.Table
    let size: CGFloat
    @Environment(\.theme) private var theme

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
                ForEach(table.rows.indices, id: \.self) { row in
                    GridRow {
                        ForEach(table.rows[row].indices, id: \.self) { column in
                            RunsView(
                                runs: table.rows[row][column], size: size * 0.92,
                                weight: row == 0 && table.hasHeader ? .semibold : .regular
                            )
                            .frame(maxWidth: 260, alignment: alignment(of: column))
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.vertical, 8)
                            .padding(.horizontal, 14)
                            .gridColumnAlignment(alignment(of: column).horizontal)
                        }
                    }
                    .background(row == 0 && table.hasHeader ? theme.tableHead.color : .clear)
                    if row < table.rows.count - 1 {
                        Rectangle().fill(theme.border.color).frame(height: 1)
                            .gridCellUnsizedAxes(.horizontal)
                    }
                }
            }
            .clipShape(.rect(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.border.color) }
        }
    }

    private func alignment(of column: Int) -> Alignment {
        guard table.alignments.indices.contains(column) else { return .leading }
        return switch table.alignments[column] {
        case "center": .center
        case "right": .trailing
        default: .leading
        }
    }
}
