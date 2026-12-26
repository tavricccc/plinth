import SwiftUI

/// What stands at the bottom of the screen, on top of the content.
enum Bar: CaseIterable {
    case tabs, entry, tools, blocks, format, capture, choice

    /// How tall it is until it was on screen once.
    fileprivate var estimate: CGFloat {
        switch self {
        case .tabs: TabBar.height
        case .entry: TabBar.height + 68
        case .tools: KeyboardBar.height + 8
        case .blocks, .choice: 84
        case .format: 228
        case .capture: 150
        }
    }
}

/// How tall the bars are, for what has to stay clear of them.
@MainActor
@Observable
final class Bars {
    private var measured: [Bar: CGFloat] = [:]

    subscript(bar: Bar) -> CGFloat {
        get { measured[bar] ?? bar.estimate }
        set { if measured[bar] != newValue { measured[bar] = newValue } }
    }
}

extension View {
    /// Tells how tall this bar is, with the space below it.
    func measured(as bar: Bar, in bars: Bars) -> some View {
        onGeometryChange(for: CGFloat.self) { $0.size.height } action: { bars[bar] = $0 }
    }
}
