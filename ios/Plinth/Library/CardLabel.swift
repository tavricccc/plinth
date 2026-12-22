import SwiftUI

/// Measures of what stands in the grid of the home screen. All of it is equally tall, so that folders
/// and notes can share a row.
enum CardMetrics {
    static let aspect: CGFloat = 1.12
}

extension VerticalAlignment {
    private enum CardEnd: AlignmentID {
        static func defaultValue(in context: ViewDimensions) -> CGFloat { context[.bottom] }
    }

    /// Where the card itself ends, above its name.
    static let cardEnd = VerticalAlignment(CardEnd.self)
}

/// The name below a card, and one fact about it.
struct CardLabel: View {
    let name: String
    let detail: String
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name).interfaceFont(14, bold: true, style: .subheadline).foregroundStyle(theme.text.color)
            Text(detail).interfaceFont(12, style: .caption).foregroundStyle(theme.textMuted.color)
        }
        .lineLimit(1)
        .padding(.leading, 4)
    }
}

/// What there is to say when there is nothing to show.
struct EmptyMessage: View {
    let text: String
    let symbol: String
    @Environment(\.theme) private var theme

    init(_ text: String, symbol: String) { (self.text, self.symbol) = (text, symbol) }

    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: symbol).font(.system(size: 30, weight: .light)).foregroundStyle(theme.textDim.color)
                .accessibilityHidden(true)
            Text(text).interfaceFont(15).foregroundStyle(theme.textMuted.color)
        }
    }
}
