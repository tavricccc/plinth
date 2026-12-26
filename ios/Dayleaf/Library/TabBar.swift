import SwiftUI

/// What floats at the bottom of a screen. It belongs to its screen and leaves together with it, which
/// the toolbar of the system does not always do.
struct FloatingBar<Leading: View, Trailing: View>: View {
    var maxWidth: CGFloat = 520
    @ViewBuilder let leading: Leading
    @ViewBuilder let trailing: Trailing
    /// Space below for the home indicator. Known from the start, so that the bar does not jump.
    @State private var inset = UIWindow.current?.safeAreaInsets.bottom ?? 0

    var body: some View {
        HStack {
            leading
            Spacer()
            trailing
        }
        .padding(.horizontal, 18)
        .frame(maxWidth: maxWidth)
        .padding(.top, 34)
        // Lower than the safe area, but never at the very edge.
        .padding(.bottom, inset > 0 ? max(-12, 16 - inset) : 10)
        .frame(maxWidth: .infinity)
        .onGeometryChange(for: CGFloat.self) { $0.safeAreaInsets.bottom } action: { inset = $0 }
    }
}

extension UIWindow {
    static var current: UIWindow? {
        UIApplication.shared.connectedScenes.lazy.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
    }
}

/// The black button that adds something.
struct PlusLabel: View {
    @Environment(\.theme) private var theme

    var body: some View {
        Image(systemName: "plus")
            .font(.system(size: 22, weight: .semibold))
            .foregroundStyle(theme.onInk)
            .frame(width: 56, height: 56)
            .background(theme.ink, in: .circle)
            .shadow(color: .black.opacity(0.18), radius: 12, y: 6)
            .contentShape(.circle)
    }
}

/// The same in a note, where it is one of the tools: as tall as the bar on the other side.
struct InsertLabel: View {
    static let side: CGFloat = 48
    @Environment(\.theme) private var theme

    var body: some View {
        Image(systemName: "plus")
            .font(.system(size: 14, weight: .bold))
            .foregroundStyle(theme.onInk)
            .frame(width: 27, height: 27)
            .background(theme.ink, in: .circle)
            .frame(width: Self.side, height: Self.side)
            .floating(theme, radius: Self.side / 2)
            .contentShape(.circle)
    }
}

/// The three places of the app, unless they stand in the sidebar, and the button that adds something
/// from anywhere.
struct TabBar: View {
    /// What the screens above keep free for it at their end.
    static let height: CGFloat = 72
    let showsPlaces: Bool

    @Environment(Library.self) private var library
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme
    @Namespace private var mark

    var body: some View {
        FloatingBar(maxWidth: showsPlaces ? 520 : .infinity) {
            if showsPlaces {
                HStack(spacing: 0) {
                    ForEach(Library.Tab.allCases, id: \.self, content: button)
                }
                .padding(4)
                .floating(theme, radius: 29)
                .accessibilityElement(children: .contain)
                .accessibilityAddTraits(.isTabBar)
            }
        } trailing: {
            Button { capture.open() } label: { PlusLabel() }
                .buttonStyle(PressStyle(scale: 0.92))
                .accessibilityLabel("新增")
        }
        .fadesOutBelow(theme)
        .sensoryFeedback(.selection, trigger: library.tab)
    }

    private func button(_ tab: Library.Tab) -> some View {
        let isOn = library.tab == tab
        return Button { withAnimation(.glide) { library.go(to: tab) } } label: {
            Image(systemName: isOn ? tab.chosenSymbol : tab.symbol)
                .font(.system(size: 20, weight: .medium))
                .foregroundStyle(isOn ? theme.accent.text.color : theme.ink)
                .frame(width: 66, height: 48)
                .background {
                    if isOn {
                        Capsule().fill(theme.accent.soft.color).matchedGeometryEffect(id: "mark", in: mark)
                    }
                }
                .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.92))
        .accessibilityLabel(tab.title)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

extension Library.Tab {
    var title: String {
        switch self {
        case .home: "主頁"
        case .calendar: "日曆"
        case .tasks: "待辦"
        }
    }

    var chosenSymbol: String { self == .calendar ? symbol : symbol + ".fill" }

    var symbol: String {
        switch self {
        case .home: "house"
        case .calendar: "calendar"
        case .tasks: "checkmark.square"
        }
    }
}

extension View {
    /// What scrolls below this bar fades out towards the end of the screen.
    func fadesOutBelow(_ theme: Theme) -> some View {
        background {
            LinearGradient(
                colors: [theme.frameBg.color.opacity(0), theme.frameBg.color.opacity(0.94)],
                startPoint: .top, endPoint: .bottom)
                .ignoresSafeArea()
                .allowsHitTesting(false)
        }
    }

    /// Keeps the end of what scrolls clear of the bar at the bottom.
    func endsAboveTabs() -> some View {
        safeAreaInset(edge: .bottom, spacing: 0) { Color.clear.frame(height: TabBar.height) }
    }
}
