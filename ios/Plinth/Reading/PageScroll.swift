import SwiftUI

/// A sheet of paper that scrolls. It goes on below whatever is on it.
struct PageScroll<Content: View>: View {
    @ViewBuilder let content: Content
    @State private var viewport: CGFloat = 0
    @Environment(\.theme) private var theme

    var body: some View {
        ScrollView {
            VStack(spacing: 0) { content }
                .padding([.top, .horizontal], PageMetrics.padding)
                .padding(.bottom, 96)
                .frame(maxWidth: .infinity, minHeight: max(0, viewport - 4), alignment: .top)
                .background {
                    // The sheet has no end.
                    Color.clear.paper(theme, radius: PageMetrics.radius, fill: theme.editorBg.color)
                        .padding(.bottom, -PageMetrics.overhang)
                }
                .frame(maxWidth: PageMetrics.widest)
                .padding(.horizontal, PageMetrics.margin)
                .padding(.top, 4)
                .frame(maxWidth: .infinity)
        }
        .softTopEdge()
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { viewport = $0 }
    }
}
