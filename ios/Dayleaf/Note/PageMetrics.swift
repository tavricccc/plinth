import SwiftUI

/// Measures of the sheet of paper that a note is written on.
enum PageMetrics {
    /// Space beside the sheet.
    static let margin: CGFloat = 8
    /// Longer lines are hard to follow on an iPad.
    static let widest: CGFloat = 740
    static let padding: CGFloat = 24
    static let radius: CGFloat = 22
    /// How far the sheet goes on below the text: further than one can pull it up.
    static let overhang: CGFloat = 1200
    /// Middle of the handle and the marks of the blocks, which stand beside the text, from the edge of
    /// the sheet.
    static let marks: CGFloat = 13
    /// Space around the highlight of a block, which reaches over its mark.
    static let highlight: CGFloat = 3
}

extension View {
    /// Rows that are read across, no wider than a page and in its place.
    func column() -> some View { frame(maxWidth: PageMetrics.widest).frame(maxWidth: .infinity) }
}
