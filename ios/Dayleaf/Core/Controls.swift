import SwiftUI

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

extension View {
    /// Rises a little under the pointer of a trackpad or a mouse.
    func lifts(radius: CGFloat = 18) -> some View {
        contentShape(.hoverEffect, .rect(cornerRadius: radius)).hoverEffect(.lift)
    }

    /// Centers this on the first line of the text beside it, in a stack that is aligned to that line.
    func besideFirstLine(of textSize: CGFloat) -> some View {
        alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + textSize * Rhythm.middle }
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
            Text(title).interfaceFont(11, style: .caption2).lineLimit(1).minimumScaleFactor(0.8)
        }
        .foregroundStyle(isOn ? theme.accent.text.color : isDestructive ? theme.error.color : theme.ink)
        // Up to five stand in one row.
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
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
            .interfaceFont(14, bold: isOn, style: .subheadline)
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
                Image(systemName: "checkmark").font(.system(size: 17, weight: .semibold)).foregroundStyle(theme.onInk)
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

/// A word in the bar at the top, which does not grow with the text size: the bar stays as low as it is.
struct BarButton: View {
    let title: String
    let action: () -> Void

    init(_ title: String, action: @escaping () -> Void) {
        self.title = title
        self.action = action
    }

    var body: some View {
        Button(action: action) { Text(title).font(.document(17)) }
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

/// Something small that can be on or off.
struct Chip: View {
    var title: String?
    var symbol: String?
    let isOn: Bool
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 6) {
            if let symbol { Image(systemName: symbol).font(.system(size: 14, weight: .medium)) }
            if let title { Text(title).interfaceFont(14, bold: isOn, style: .subheadline) }
        }
        .lineLimit(1)
        .foregroundStyle(isOn ? theme.accent.text.color : theme.text.color)
        .padding(.horizontal, 13)
        .frame(minHeight: 34)
        .background(isOn ? theme.accent.soft.color : theme.popupBg.color, in: .rect(cornerRadius: 12))
        .overlay {
            RoundedRectangle(cornerRadius: 12).strokeBorder(isOn ? .clear : theme.border.color, lineWidth: 0.75)
        }
        .contentShape(.rect.inset(by: -4))
    }
}
