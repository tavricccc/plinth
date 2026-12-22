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

/// One action of a floating bar.
struct ActionTile: View {
    var title: String
    var symbol: String
    var isOn = false
    var isDestructive = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            ActionLabel(title: title, symbol: symbol, isOn: isOn, isDestructive: isDestructive)
        }
        .buttonStyle(PressStyle(scale: 0.94))
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// Two letters for fonts and formats. In Chinese the same symbol is the word "格式", which would
/// repeat the label beside it.
struct LetterSymbol: View {
    var body: some View {
        Image(systemName: "textformat").environment(\.locale, Locale(identifier: "en"))
    }
}

/// Looks of an `ActionTile`, also for menus.
struct ActionLabel<Icon: View>: View {
    var title: String
    var isOn = false
    var isDestructive = false
    @ViewBuilder let icon: Icon
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        VStack(spacing: 5) {
            icon.font(.system(size: 18, weight: .medium)).frame(height: 24)
            Text(title).font(.interface(11, style: .caption2)).lineLimit(1).minimumScaleFactor(0.8)
        }
        .foregroundStyle(isOn ? theme.accent.text.color : isDestructive ? theme.error.color : theme.ink)
        .frame(maxWidth: .infinity, minHeight: 58)
        .background(isOn ? theme.accent.soft.color : theme.ink.opacity(theme.dark ? 0.11 : 0.06), in: .rect(cornerRadius: 14))
        .contentShape(.rect)
        .opacity(isEnabled ? 1 : 0.35)
    }
}

extension ActionLabel where Icon == Image {
    init(title: String, symbol: String, isOn: Bool = false, isDestructive: Bool = false) {
        self.init(title: title, isOn: isOn, isDestructive: isDestructive) {
            Image(systemName: symbol)
        }
    }
}

/// One of a few things next to each other, by its name: the symbols alone do not say what they are.
struct SegmentButton: View {
    let title: String
    /// How much there is to see; nothing is said about none.
    var count = 0
    let isOn: Bool
    let choose: () -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        Button(action: choose) {
            HStack(spacing: 6) {
                Text(title)
                if count > 0 { Text(count.formatted()).opacity(0.62) }
            }
            .font(.interface(14, bold: isOn, style: .subheadline))
            .foregroundStyle(isOn ? theme.accent.text.color : theme.textMuted.color)
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, 12)
            .frame(minWidth: 42, minHeight: 36)
            .background(isOn ? theme.accent.soft.color : .clear, in: .rect(cornerRadius: 12))
            .contentShape(.rect.inset(by: -3))
        }
        .buttonStyle(PressStyle(scale: 0.95))
        .accessibilityLabel(title)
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
            // The glass keeps its color when the appearance changes.
            .id(theme.id)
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
            Circle().fill(isOn ? theme.accent.fill.color : theme.popupBg.color.opacity(0.85))
            Circle().strokeBorder(isOn ? theme.accent.fill.color : theme.textDim.color, lineWidth: 1.5)
            Image(systemName: "checkmark")
                .font(.system(size: 11, weight: .bold))
                .foregroundStyle(theme.accent.onFill.color)
                .opacity(isOn ? 1 : 0)
                .scaleEffect(isOn ? 1 : 0.4)
        }
        .frame(width: 24, height: 24)
        .animation(.quick, value: isOn)
        .accessibilityHidden(true)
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
            scrollEdgeEffectStyle(.soft, for: .top)
        } else {
            self
        }
    }
}
