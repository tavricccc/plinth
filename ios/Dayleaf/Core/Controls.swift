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
    func lifts(_ leaf: Leaf = .card) -> some View {
        contentShape(.hoverEffect, leaf).hoverEffect(.lift)
    }

    /// Centers this on the first line of the text beside it, in a stack that is aligned to that line.
    func besideFirstLine(of textSize: CGFloat) -> some View {
        alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + textSize * Rhythm.middle }
    }
}

/// The one button of a screen that matters most.
struct MainButtonStyle: ButtonStyle {
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .interfaceFont(15, bold: true, style: .subheadline)
            .foregroundStyle(theme.accent.onFill.color)
            .padding(.horizontal, 22)
            .frame(minHeight: 46)
            .background(theme.accent.fill.color, in: Leaf.row)
            .contentShape(.rect)
            .opacity(!isEnabled ? 0.35 : configuration.isPressed ? 0.75 : 1)
    }
}

/// A symbol that can be pressed, in the head of a screen that has no bar of the system.
struct HeadLabel: View {
    let symbol: String
    @Environment(\.theme) private var theme

    var body: some View {
        Image(systemName: symbol).font(.system(size: 18, weight: .regular))
            .foregroundStyle(theme.text.color)
            .frame(width: 42, height: 44)
            .contentShape(.rect)
    }
}

struct HeadButton: View {
    let title: String
    let symbol: String
    let action: () -> Void

    init(_ title: String, _ symbol: String, action: @escaping () -> Void) {
        (self.title, self.symbol, self.action) = (title, symbol, action)
    }

    var body: some View {
        Button(action: action) { HeadLabel(symbol: symbol) }
            .buttonStyle(PressStyle(scale: 0.9))
            .accessibilityLabel(title)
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
        .background(isOn ? theme.accent.soft.color : theme.wash, in: Leaf.row)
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
            .background(isOn ? theme.accent.soft.color : .clear, in: Leaf.chip)
            .contentShape(.rect.inset(by: -4))
        }
        .buttonStyle(PressStyle(scale: 0.95))
        .accessibilityLabel(title)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The check mark that ends a mode.
struct DoneButton: View {
    let action: () -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        if #available(iOS 26.0, *) {
            Button(action: action) {
                Image(systemName: "checkmark").font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(theme.accent.onFill.color)
            }
            .buttonStyle(.glassProminent)
            .tint(theme.accent.fill.color)
            .accessibilityLabel("完成")
            // The glass keeps its color when the appearance changes.
            .id(theme.id)
        } else {
            LeafDoneButton(action: action)
        }
    }
}

/// The same outside of the bars of the system.
struct LeafDoneButton: View {
    let action: () -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        Button(action: action) {
            Image(systemName: "checkmark")
                .font(.system(size: 14, weight: .bold))
                .foregroundStyle(theme.accent.onFill.color)
                .frame(width: 34, height: 34)
                .background(theme.accent.fill.color, in: Leaf.chip)
                .contentShape(.rect.inset(by: -5))
        }
        .buttonStyle(PressStyle(scale: 0.9))
        .accessibilityLabel("完成")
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
            Leaf.box(24).fill(isOn ? theme.accent.fill.color : theme.popupBg.color.opacity(0.85))
            Leaf.box(24).strokeBorder(isOn ? theme.accent.fill.color : theme.textDim.color, lineWidth: 1.6)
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
        .background(isOn ? theme.accent.soft.color : theme.wash, in: Leaf.chip)
        .contentShape(.rect.inset(by: -5))
    }
}
