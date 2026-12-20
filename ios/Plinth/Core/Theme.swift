import SwiftUI

/// One of the desktop app's palettes.
struct Theme: Decodable, Identifiable, Equatable {
    var id: String
    var nameZhTw: String
    var dark: Bool
    var frameBg: HexColor
    var editorBg: HexColor
    var cardBg: HexColor
    var popupBg: HexColor
    var text: HexColor
    var textMuted: HexColor
    var textDim: HexColor
    var accent: HexColor
    var accentFill: HexColor
    var textOnAccent: HexColor
    var border: HexColor
    var selection: HexColor
    var error: HexColor
    var hover, selected, codeBlock, codeInline, highlight: HexColor
    var quoteBar, tableFrame, tableLine, tableHead: HexColor
    var alerts: [HexColor]

    static let tags = ["NOTE", "TIP", "IMPORTANT", "WARNING", "CAUTION"]
    static let titles = ["備註", "提示", "重要", "警告", "注意"]

    static let all = PlinthCore.themes()
}

/// A color written as `#RRGGBBAA`.
struct HexColor: Decodable, Equatable {
    let ui: UIColor
    var color: Color { Color(uiColor: ui) }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        guard text.count == 9, let value = UInt32(text.dropFirst(), radix: 16) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: text)
        }
        func channel(_ shift: UInt32) -> CGFloat { CGFloat((value >> shift) & 0xFF) / 255 }
        ui = UIColor(red: channel(24), green: channel(16), blue: channel(8), alpha: channel(0))
    }
}

/// What the user chose under 外觀.
@MainActor
@Observable
final class Appearance {
    static let sizes: ClosedRange<Double> = 14...24

    /// Theme identifier, or `nil` to follow the system.
    var themeID: String? {
        didSet { UserDefaults.standard.set(themeID, forKey: "theme") }
    }

    var textSize: Double {
        didSet { UserDefaults.standard.set(textSize, forKey: "textSize") }
    }

    init() {
        themeID = UserDefaults.standard.string(forKey: "theme")
        let size = UserDefaults.standard.double(forKey: "textSize")
        textSize = Self.sizes.contains(size) ? size : 17
    }

    private var chosen: Theme? { Theme.all.first { $0.id == themeID } }

    /// `nil` lets the system decide between light and dark.
    var colorScheme: ColorScheme? { chosen.map { $0.dark ? .dark : .light } }

    func theme(for scheme: ColorScheme) -> Theme {
        let automatic = scheme == .dark ? "night" : "day"
        return chosen ?? Theme.all.first { $0.id == automatic } ?? Theme.all[0]
    }
}

private struct ThemeKey: EnvironmentKey {
    static let defaultValue = Theme.all[0]
}

extension EnvironmentValues {
    var theme: Theme {
        get { self[ThemeKey.self] }
        set { self[ThemeKey.self] = newValue }
    }
}

extension UIFont {
    static func document(_ size: CGFloat, bold: Bool = false) -> UIFont {
        UIFont(name: bold ? "SweiInter-Bold" : "SweiInter-Regular", size: size)
            ?? .systemFont(ofSize: size, weight: bold ? .bold : .regular)
    }
}
