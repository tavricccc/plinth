import SwiftUI

/// The colors to choose from for the accent; folders are always gray. The numbers are stored.
enum Hue: Int, CaseIterable, Identifiable, Decodable {
    case blue = 0, cyan = 9, teal = 6, green = 2, yellow = 5, orange = 1, pink = 4, magenta = 7, purple = 3, gray = 8

    var id: Int { rawValue }

    var ui: UIColor {
        switch self {
        case .blue: UIColor(hex: 0x2B7FFE)
        case .cyan: UIColor(hex: 0x0091B8)
        case .teal: UIColor(hex: 0x009589)
        case .green: UIColor(hex: 0x019866)
        case .yellow: UIColor(hex: 0xF0B001)
        case .orange: UIColor(hex: 0xFF6801)
        case .pink: UIColor(hex: 0xF63299)
        case .magenta: UIColor(hex: 0x8A0094)
        case .purple: UIColor(hex: 0x7007E7)
        case .gray: UIColor(hex: 0x52525C)
        }
    }

    var color: Color { Color(uiColor: ui) }

    var name: String {
        switch self {
        case .blue: "藍色"
        case .cyan: "湖藍色"
        case .teal: "青綠色"
        case .green: "綠色"
        case .yellow: "黃色"
        case .orange: "橘色"
        case .pink: "桃紅色"
        case .magenta: "紫紅色"
        case .purple: "紫色"
        case .gray: "灰色"
        }
    }

    // MARK: Folders

    private static let paper = UIColor { UIColor(white: $0.userInterfaceStyle == .dark ? 0.27 : 0.98, alpha: 1) }

    /// The side of a folder. A gray one is as light as the cards, because most folders are gray.
    var folder: Color { self == .gray ? Color(uiColor: Self.paper) : color }

    /// For small symbols, where the gray of a whole card would be too faint.
    var symbol: Color { self == .gray ? Color(uiColor: .label) : color }
}

/// The color that says where one is, what is chosen and what is done. Everything that only can be
/// pressed is black or white instead.
struct Accent: Equatable {
    /// Checked boxes and the caret.
    let fill: UIColor
    /// The check in a box.
    let onFill: UIColor
    /// Behind what is chosen: the same color, very faint.
    let soft: UIColor
    /// What is chosen: the same color, so deep that it is easy to read on `soft`.
    let text: UIColor

    private init(_ hue: Hue, dark: Bool) {
        let surface = UIColor(hex: dark ? 0x2B2B2B : 0xFFFFFF)
        let contrary = dark ? UIColor.white : .black
        fill = hue.ui.mixed(with: contrary, until: dark ? 2.6 : 1.8, against: surface)
        onFill = UIColor.white.contrast(to: fill) > 2.2 ? .white : UIColor(hex: 0x1A1B1D)
        soft = surface.mixed(with: fill, dark ? 0.24 : 0.11)
        text = hue.ui.mixed(with: contrary, until: 6.2, against: soft)
    }

    private static let all = Hue.allCases.reduce(into: [[Hue: Accent]](repeating: [:], count: 2)) { all, hue in
        all[0][hue] = Accent(hue, dark: false)
        all[1][hue] = Accent(hue, dark: true)
    }

    static func of(_ hue: Hue, dark: Bool) -> Accent { all[dark ? 1 : 0][hue]! }
}

extension UIColor {
    convenience init(hex: UInt32) {
        func channel(_ shift: UInt32) -> CGFloat { CGFloat((hex >> shift) & 0xFF) / 255 }
        self.init(red: channel(16), green: channel(8), blue: channel(0), alpha: 1)
    }

    var color: Color { Color(uiColor: self) }

    private var channels: [CGFloat] {
        var (r, g, b): (CGFloat, CGFloat, CGFloat) = (0, 0, 0)
        getRed(&r, green: &g, blue: &b, alpha: nil)
        return [r, g, b]
    }

    /// This color with `amount` of another one, from 0 to 1.
    func mixed(with other: UIColor, _ amount: CGFloat) -> UIColor {
        let mixed = zip(channels, other.channels).map { $0 + ($1 - $0) * amount }
        return UIColor(red: mixed[0], green: mixed[1], blue: mixed[2], alpha: 1)
    }

    /// Contrast as defined by WCAG, from 1 to 21.
    func contrast(to other: UIColor) -> CGFloat {
        func luminance(_ color: UIColor) -> CGFloat {
            let linear = color.channels.map { $0 <= 0.04045 ? $0 / 12.92 : pow(($0 + 0.055) / 1.055, 2.4) }
            return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
        }
        let (a, b) = (luminance(self), luminance(other))
        return (max(a, b) + 0.05) / (min(a, b) + 0.05)
    }

    /// This color with as little of `other` as it takes to stand out from `surface`.
    fileprivate func mixed(with other: UIColor, until goal: CGFloat, against surface: UIColor) -> UIColor {
        let steps = stride(from: 0, through: 1, by: 0.04).lazy.map { self.mixed(with: other, $0) }
        return steps.first { $0.contrast(to: surface) >= goal } ?? other
    }
}
