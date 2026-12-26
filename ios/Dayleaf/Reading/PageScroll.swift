import SwiftUI

/// The column of a note that is being read; it scrolls.
struct PageScroll<Content: View>: View {
    /// Room for what floats below it.
    var bottomInset = PageMetrics.bottom
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(spacing: 0) { content }
                .padding(.top, PageMetrics.top)
                .padding(.horizontal, PageMetrics.padding)
                .padding(.bottom, bottomInset)
                .column()
        }
        .softTopEdge()
    }
}
