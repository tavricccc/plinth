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

/// Behind cards and pages: the color of the folder at the top, fading into the frame.
struct Backdrop: View {
    var tint: Color?
    @Environment(\.theme) private var theme

    var body: some View {
        ZStack(alignment: .top) {
            theme.frameBg.color
            if let tint {
                LinearGradient(
                    stops: [
                        .init(color: tint.opacity(theme.dark ? 0.62 : 0.9), location: 0),
                        .init(color: tint.opacity(theme.dark ? 0.26 : 0.42), location: 0.5),
                        .init(color: tint.opacity(0), location: 1),
                    ], startPoint: .top, endPoint: .bottom
                )
                .frame(height: 460)
            }
        }
        .ignoresSafeArea()
    }
}

/// Gives a little under the finger.
struct PressStyle: ButtonStyle {
    var scale: CGFloat = 0.965
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed && !reduceMotion ? scale : 1)
            .opacity(configuration.isPressed && reduceMotion ? 0.7 : 1)
            .animation(.quick, value: configuration.isPressed)
    }
}

/// One action of a floating bar: a symbol in a full color on a tint of it.
struct ActionTile: View {
    var title: String
    var symbol: String
    var color: Color
    var isOn = false
    let action: () -> Void
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Button(action: action) {
            VStack(spacing: 5) {
                Image(systemName: symbol)
                    .font(.system(size: 19, weight: .semibold))
                    .frame(height: 24)
                Text(title).font(.caption2.weight(.semibold)).lineLimit(1).minimumScaleFactor(0.8)
            }
            .foregroundStyle(isOn ? Color.white : color)
            .frame(maxWidth: .infinity, minHeight: 58)
            .background(color.opacity(isOn ? 1 : theme.dark ? 0.22 : 0.13), in: .rect(cornerRadius: 14))
            .contentShape(.rect)
            .opacity(isEnabled ? 1 : 0.35)
        }
        .buttonStyle(PressStyle(scale: 0.94))
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The round check mark that ends a mode.
struct DoneButton: View {
    let action: () -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        if #available(iOS 26.0, *) {
            Button(action: action) {
                Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(theme.onInk)
            }
            .buttonStyle(.glassProminent)
            .tint(theme.ink)
            .accessibilityLabel("完成")
        } else {
            Button(action: action) {
                Image(systemName: "checkmark")
                    .font(.system(size: 14, weight: .bold))
                    .foregroundStyle(theme.onInk)
                    .frame(width: 32, height: 32)
                    .background(theme.ink, in: .circle)
            }
            .accessibilityLabel("完成")
        }
    }
}

/// Selection mark of a note, folder or block.
struct SelectionDot: View {
    var isOn: Bool
    @Environment(\.theme) private var theme

    var body: some View {
        ZStack {
            Circle().fill(isOn ? theme.ink : theme.popupBg.color.opacity(0.85))
            Circle().strokeBorder(isOn ? theme.ink : theme.textDim.color, lineWidth: 1.5)
            Image(systemName: "checkmark")
                .font(.system(size: 11, weight: .bold))
                .foregroundStyle(theme.onInk)
                .opacity(isOn ? 1 : 0)
                .scaleEffect(isOn ? 1 : 0.4)
        }
        .frame(width: 24, height: 24)
        .animation(.quick, value: isOn)
        .accessibilityHidden(true)
    }
}
