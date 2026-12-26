import SwiftUI

/// What floats at the bottom of a screen. It belongs to its screen and leaves together with it, which
/// the toolbar of the system does not always do.
struct FloatingBar<Leading: View, Trailing: View>: View {
    var maxWidth: CGFloat = 520
    @ViewBuilder let leading: Leading
    @ViewBuilder let trailing: Trailing
    /// Space below for the home indicator. Known from the start, so that the bar does not jump.
    @State private var inset = UIWindow.current?.safeAreaInsets.bottom ?? 0
    @Environment(Desk.self) private var desk

    var body: some View {
        HStack {
            leading
            Spacer()
            trailing
        }
        .padding(.horizontal, 18)
        .frame(maxWidth: maxWidth)
        .padding(.top, 34)
        // Lower than the safe area, but never at the very edge, which is that of the sheet in a wide window.
        .padding(.bottom, desk.isWide ? 8 : inset > 0 ? max(-12, 16 - inset) : 10)
        .frame(maxWidth: .infinity)
        .onGeometryChange(for: CGFloat.self) { $0.safeAreaInsets.bottom } action: { inset = $0 }
    }
}

extension UIWindow {
    static var current: UIWindow? {
        UIApplication.shared.connectedScenes.lazy.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
    }
}

/// Adds something to a note, as one of its tools: as tall as the bar on the other side.
struct InsertLabel: View {
    static let side: CGFloat = 48
    @Environment(\.theme) private var theme

    var body: some View {
        Image(systemName: "plus")
            .font(.system(size: 18, weight: .medium))
            .foregroundStyle(theme.accent.text.color)
            .frame(width: Self.side, height: Self.side)
            .floating(theme, .day)
            .contentShape(Leaf.day)
    }
}

/// The four places of the app, unless they stand in the sidebar.
struct TabBar: View {
    /// What the screens above keep free for it at their end.
    static let height: CGFloat = 58

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Namespace private var mark

    var body: some View {
        HStack(spacing: 0) {
            ForEach(Library.Tab.allCases, id: \.self, content: button)
        }
        .padding(.horizontal, 14)
        .padding(.top, 4)
        .padding(.bottom, 2)
        .frame(maxWidth: 520)
        .frame(maxWidth: .infinity)
        .frame(height: Self.height)
        .background { theme.editorBg.color.ignoresSafeArea() }
        // As in the bar of the system, larger text is shown when a tab is held.
        .dynamicTypeSize(...DynamicTypeSize.xLarge)
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isTabBar)
        .accessibilityIdentifier("tabs")
        .sensoryFeedback(.selection, trigger: library.tab)
    }

    private func button(_ tab: Library.Tab) -> some View {
        let isOn = library.tab == tab
        return Button { withAnimation(.quick) { library.go(to: tab) } } label: {
            VStack(spacing: 3) {
                Image(systemName: tab.symbol).font(.system(size: 18, weight: .regular)).frame(height: 22)
                    .accessibilityHidden(true)
                Text(tab.title).interfaceFont(11, style: .caption2)
            }
            .foregroundStyle(isOn ? theme.accent.text.color : theme.textMuted.color)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background {
                if isOn { Leaf.day.fill(theme.accent.soft.color).matchedGeometryEffect(id: "mark", in: mark) }
            }
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.94))
        .accessibilityLabel(tab.title)
        .accessibilityAddTraits(isOn ? .isSelected : [])
        .accessibilityShowsLargeContentViewer { Label(tab.title, systemImage: tab.symbol) }
    }
}

extension Library.Tab {
    var title: String {
        switch self {
        case .today: "今天"
        case .calendar: "日曆"
        case .tasks: "待辦"
        case .notes: "筆記"
        }
    }

    var symbol: String {
        switch self {
        case .today: "leaf"
        case .calendar: "calendar"
        case .tasks: "checklist"
        case .notes: "note.text"
        }
    }
}

extension View {
    /// What scrolls below this bar fades out towards the end of the screen.
    func fadesOutBelow(_ theme: Theme) -> some View {
        background {
            LinearGradient(
                stops: [
                    .init(color: theme.editorBg.color.opacity(0), location: 0),
                    .init(color: theme.editorBg.color.opacity(0.94), location: 0.4),
                    .init(color: theme.editorBg.color, location: 1),
                ], startPoint: .top, endPoint: .bottom)
                .ignoresSafeArea()
                .allowsHitTesting(false)
        }
    }

    /// Keeps the end of what scrolls clear of the tabs.
    func endsAboveTabs() -> some View { modifier(EndsAboveTabs()) }
}

private struct EndsAboveTabs: ViewModifier {
    @Environment(Desk.self) private var desk

    func body(content: Content) -> some View {
        content.safeAreaInset(edge: .bottom, spacing: 0) {
            Color.clear.frame(height: desk.isWide ? 12 : TabBar.height)
        }
    }
}
