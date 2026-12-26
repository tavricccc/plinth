import SwiftUI

extension Animation {
    /// Things that move from one place to another.
    static let glide = Animation.spring(response: 0.38, dampingFraction: 0.84)
    /// Small changes of state.
    static let quick = Animation.spring(response: 0.26, dampingFraction: 0.9)
}

extension View {
    /// A sheet of paper: an edge that is barely there, a contact shadow and a soft wide one.
    func paper(_ theme: Theme, radius: CGFloat = 18, fill: Color? = nil) -> some View {
        flatPaper(theme, radius: radius, fill: fill).paperShadow(theme, radius: radius, fill: fill)
    }

    func flatPaper(_ theme: Theme, radius: CGFloat = 18, fill: Color? = nil) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        return background(fill ?? theme.popupBg.color)
            .clipShape(shape)
            .overlay { shape.strokeBorder(theme.border.color, lineWidth: 0.75) }
    }

    /// The shadow on its own, for what is clipped by being the source of a zoom.
    func paperShadow(_ theme: Theme, radius: CGFloat = 18, fill: Color? = nil) -> some View {
        background {
            RoundedRectangle(cornerRadius: radius, style: .continuous)
                .fill(fill ?? theme.popupBg.color)
                .shadow(color: .black.opacity(theme.dark ? 0.5 : 0.06), radius: 1.5, y: 1)
                .shadow(color: .black.opacity(theme.dark ? 0.45 : 0.08), radius: 14, y: 7)
        }
    }

    /// A bar that floats above the content: glass where the system has it.
    @ViewBuilder
    func floating(_ theme: Theme, radius: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        if #available(iOS 26.0, *) {
            glassEffect(.regular, in: shape)
        } else {
            background(.regularMaterial, in: shape)
                .overlay { shape.strokeBorder(theme.border.color, lineWidth: 0.75) }
                .shadow(color: .black.opacity(theme.dark ? 0.5 : 0.14), radius: 24, y: 10)
        }
    }

    // MARK: Zoom

    /// Where a screen opened with `zooms(from:in:)` grows out of.
    @ViewBuilder
    func zoomSource(_ id: String, in namespace: Namespace.ID?) -> some View {
        if #available(iOS 18.0, *), let namespace {
            matchedTransitionSource(id: id, in: namespace) { $0.clipShape(.rect(cornerRadius: 18)) }
        } else {
            self
        }
    }

    @ViewBuilder
    func zooms(from id: String?, in namespace: Namespace.ID?) -> some View {
        if #available(iOS 18.0, *), let id, let namespace {
            navigationTransition(.zoom(sourceID: id, in: namespace))
        } else {
            self
        }
    }
}

extension View {
    /// A row that scrolls sideways inside of something fades out at its two ends.
    func fadesAtEdges(_ width: CGFloat = 12) -> some View {
        mask {
            HStack(spacing: 0) {
                LinearGradient(colors: [.clear, .black], startPoint: .leading, endPoint: .trailing).frame(width: width)
                Color.black
                LinearGradient(colors: [.black, .clear], startPoint: .leading, endPoint: .trailing).frame(width: width)
            }
        }
    }

    /// Content fades out softly under the bar at the top. Set on every view that scrolls up and
    /// down, because `.automatic` may stand for the hard edge in a later iOS.
    @ViewBuilder func softTopEdge() -> some View {
        if #available(iOS 26.0, *) {
            scrollEdgeEffectStyle(.soft, for: .top).overlay { TopFade() }
        } else {
            self
        }
    }
}

/// Helps the soft edge of the system, which leaves what scrolls readable behind the clock and the title.
struct TopFade: View {
    /// Height of the bar with the buttons.
    private static let bar: CGFloat = 54
    @Environment(\.theme) private var theme

    var body: some View {
        if #available(iOS 26.0, *) {
            GeometryReader { geometry in
                let color = theme.frameBg.color
                LinearGradient(
                    stops: [
                        .init(color: color, location: 0), .init(color: color.opacity(0.9), location: 0.55),
                        .init(color: color.opacity(0), location: 1),
                    ], startPoint: .top, endPoint: .bottom
                )
                // A large title stands below the bar, and stays clear.
                .frame(height: min(geometry.safeAreaInsets.top, (UIWindow.current?.safeAreaInsets.top ?? 0) + Self.bar))
                .offset(y: -geometry.safeAreaInsets.top)
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
    }
}
