import SwiftUI

/// Colors of the light or the dark appearance; see `crates/plinth-mobile-ffi/src/theme.rs`.
struct Theme: Decodable, Identifiable, Equatable {
    var id: String
    var nameZhTw: String
    var dark: Bool
    var frameBg: HexColor
    var editorBg: HexColor
    var popupBg: HexColor
    var cardBg: HexColor
    var text: HexColor
    var textMuted: HexColor
    var textDim: HexColor
    var accent: HexColor
    var accentFill: HexColor
    var textOnAccent: HexColor
    var border: HexColor
    var error: HexColor
    var codeBlock, codeInline, highlight: HexColor
    var quoteBar, tableFrame, tableLine, tableHead: HexColor
    var alerts: [HexColor]

    /// Controls are black on light and white on dark surfaces.
    var ink: Color { text.color }
    var onInk: Color { textOnAccent.color }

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

/// Colors a folder can have.
enum FolderColor: Int, CaseIterable, Identifiable {
    case gray = 8, blue = 0, purple = 3, pink, red = 7, orange = 1, yellow = 5, green = 2, teal = 6

    var id: Int { rawValue }

    var ui: UIColor {
        let hex: UInt32 = switch self {
        case .gray: 0xFAFAFA
        case .blue: 0x1784FF
        case .purple: 0xA64BF4
        case .pink: 0xFF3D8B
        case .red: 0xFF4133
        case .orange: 0xFF8A00
        case .yellow: 0xFFC800
        case .green: 0x23C552
        case .teal: 0x00BFC4
        }
        func channel(_ shift: UInt32) -> CGFloat { CGFloat((hex >> shift) & 0xFF) / 255 }
        let light = UIColor(red: channel(16), green: channel(8), blue: channel(0), alpha: 1)
        guard self == .gray else { return light }
        return UIColor { $0.userInterfaceStyle == .dark ? UIColor(white: 0.2, alpha: 1) : light }
    }

    var color: Color { Color(uiColor: ui) }

    /// For small symbols, where the gray of a whole card would be too faint.
    var symbol: Color { self == .gray ? Color(uiColor: .label) : color }

    var name: String {
        switch self {
        case .gray: "灰色"
        case .blue: "藍色"
        case .purple: "紫色"
        case .pink: "粉紅色"
        case .red: "紅色"
        case .orange: "橘色"
        case .yellow: "黃色"
        case .green: "綠色"
        case .teal: "青色"
        }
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
        let id = UserDefaults.standard.string(forKey: "theme")
        themeID = Theme.all.contains { $0.id == id } ? id : nil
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

extension Font {
    /// The font of notes at a fixed size, for miniatures that scale as a whole.
    static func document(_ size: CGFloat, bold: Bool = false) -> Font {
        Font(UIFont.document(size, bold: bold))
    }

    /// The font of notes in the interface, following the text size of the system.
    static func interface(_ size: CGFloat, bold: Bool = false, style: TextStyle = .body) -> Font {
        .custom(bold ? "SweiInter-Bold" : "SweiInter-Regular", size: size, relativeTo: style)
    }
}
