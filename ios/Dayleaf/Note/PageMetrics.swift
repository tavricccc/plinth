import SwiftUI

/// Measures of the column that a note is written in, on the paper of the whole screen.
enum PageMetrics {
    /// With the padding. Longer lines are hard to follow on an iPad.
    static let widest: CGFloat = 740
    /// Beside the text.
    static let padding: CGFloat = 22
    /// Above it.
    static let top: CGFloat = 14
    /// Below it, for what floats there.
    static let bottom: CGFloat = 96
    /// Middle of the handle and the marks of the blocks, which stand beside the text, from the edge of
    /// the column.
    static let marks: CGFloat = 13
    /// Space around the highlight of a block, which reaches over its mark.
    static let highlight: CGFloat = 4
}

extension View {
    /// Rows that are read across, no wider than a page and in its place, or in line with a head above them.
    func column(_ alignment: Alignment = .center) -> some View {
        frame(maxWidth: PageMetrics.widest).frame(maxWidth: .infinity, alignment: alignment)
    }
}
