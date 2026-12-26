import CoreText
import SwiftUI

/// The font of notes, and of their names everywhere else.
struct Typeface: Equatable, Identifiable {
    /// The family, or one of the three that always exist.
    let id: String
    let name: String
    /// Names of the faces; the font of the system has none.
    private let regular: String?
    private let bold: String?
    /// Can write Chinese; otherwise the font of the system steps in for it.
    let isChinese: Bool

    /// SF Pro Rounded, with Resource Han Rounded for the Chinese that it lacks.
    static let builtIn = Typeface(
        id: "", name: "圓體", regular: "DayleafHanRounded-Regular", bold: "DayleafHanRounded-Bold", isChinese: true)
    static let swei = Typeface(
        id: "Swei Inter", name: "Swei Inter", regular: "SweiInter-Regular", bold: "SweiInter-Bold", isChinese: true)
    static let system = Typeface(id: "system", name: "系統字體", regular: nil, bold: nil, isChinese: true)

    /// The one in use. `Appearance` sets it, and `Theme.fonts` tells the views that it changed.
    static var current = builtIn

    static func with(id: String) -> Typeface? {
        [builtIn, swei, system].first { $0.id == id } ?? Typeface(family: id)
    }

    private init(id: String, name: String, regular: String?, bold: String?, isChinese: Bool) {
        (self.id, self.name, self.regular, self.bold, self.isChinese) = (id, name, regular, bold, isChinese)
    }

    /// `nil` for a family that does not exist, or that has pictures instead of letters.
    init?(family: String) {
        let faces = UIFont.fontNames(forFamilyName: family).compactMap { UIFont(name: $0, size: 17) }
        let slanted: UIFontDescriptor.SymbolicTraits = [.traitItalic, .traitCondensed, .traitExpanded]
        let plain = faces.filter { $0.fontDescriptor.symbolicTraits.isDisjoint(with: slanted) }
        let candidates = plain.isEmpty ? faces : plain
        guard let regular = candidates.min(by: { abs($0.weight) < abs($1.weight) }),
            !regular.fontDescriptor.symbolicTraits.contains(.classSymbolic)
        else { return nil }
        let characters = CTFontCopyCharacterSet(regular) as CharacterSet
        let isChinese = "繁體中文".unicodeScalars.allSatisfy(characters.contains)
        guard isChinese || "Aa1".unicodeScalars.allSatisfy(characters.contains) else { return nil }
        self.init(
            id: family, name: CTFontCopyLocalizedName(regular, kCTFontFamilyNameKey, nil) as String? ?? family,
            regular: regular.fontName,
            bold: candidates.filter { $0.weight >= regular.weight + 0.2 }
                .min { abs($0.weight - UIFont.Weight.bold.rawValue) < abs($1.weight - UIFont.Weight.bold.rawValue) }?
                .fontName,
            isChinese: isChinese)
    }

    /// Fonts made before. Looking one up by its name takes long, and every line of text asks for one.
    private static let made = NSCache<NSString, UIFont>()

    /// The files behind the names are others now.
    static func forgetFonts() { made.removeAllObjects() }

    /// `isSlanted` leans the letters over, also those of a font without an italic face.
    func font(_ size: CGFloat, bold isBold: Bool = false, slanted isSlanted: Bool = false) -> UIFont {
        let key = "\(faceName(bold: isBold) ?? "")|\(size)|\(isBold)|\(isSlanted)" as NSString
        if let font = Self.made.object(forKey: key) { return font }
        let font = make(size, bold: isBold, slanted: isSlanted)
        Self.made.setObject(font, forKey: key)
        return font
    }

    private func make(_ size: CGFloat, bold isBold: Bool, slanted isSlanted: Bool) -> UIFont {
        guard let face = faceName(bold: isBold), var descriptor = UIFont(name: face, size: size)?.fontDescriptor else {
            let font = UIFont.systemFont(ofSize: size, weight: isBold ? .bold : .regular)
            return isSlanted ? UIFont(descriptor: font.fontDescriptor.slanted, size: size) : font
        }
        if id == Self.builtIn.id {
            // The letters come from the font of the system. As the first font it would put more space
            // around Chinese punctuation.
            let system = UIFont.systemFont(ofSize: size, weight: isBold ? .bold : .regular).fontDescriptor
            let letters = system.withDesign(.rounded) ?? system
            descriptor = descriptor.addingAttributes([.cascadeList: [isSlanted ? letters.slanted : letters]])
        }
        return UIFont(descriptor: isSlanted ? descriptor.slanted : descriptor, size: size)
    }

    func faceName(bold isBold: Bool) -> String? { isBold ? bold ?? regular : regular }

    /// Many Chinese fonts come in a single weight, which is made heavier by drawing its outline.
    var lacksBold: Bool { regular != nil && bold == nil }
    /// How far apart letters are drawn twice where they have no outline, next to their size.
    static let heavier: CGFloat = 0.035

    /// Tells apart what looks different, also when a weight was added to a family.
    var look: String { [id, regular ?? "", bold ?? ""].joined(separator: "|") }

    /// Every family on the device, apart from those that came with the app or from the user.
    static func installed() -> [Typeface] {
        // The last one is in the file of the first, for Typst documents.
        let bundled = [builtIn.font(17), swei.font(17)].map(\.familyName) + ["Resource Han Rounded TW"]
        let own = Set(FontFiles.families + bundled)
        return UIFont.familyNames.filter { !$0.hasPrefix(".") && !own.contains($0) }
            .compactMap(Typeface.init(family:))
            .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }
}

private extension UIFontDescriptor {
    var slanted: UIFontDescriptor { withMatrix(CGAffineTransform(a: 1, b: 0, c: 0.18, d: 1, tx: 0, ty: 0)) }
}

private extension UIFont {
    var weight: CGFloat {
        let traits = fontDescriptor.object(forKey: .traits) as? [UIFontDescriptor.TraitKey: Any]
        return traits?[.weight] as? CGFloat ?? 0
    }
}

/// The font files that the user added. They stay on this device.
enum FontFiles {
    struct NotAFont: Error {}

    private static let folder = Vault.support.appending(path: "Fonts")

    private static var files: [URL] {
        ((try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? [])
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
    }

    static var families: [String] {
        var seen: Set<String> = []
        return files.flatMap(families).filter { seen.insert($0).inserted }
    }

    private static func families(in file: URL) -> [String] {
        let faces = CTFontManagerCreateFontDescriptorsFromURL(file as CFURL) as? [CTFontDescriptor] ?? []
        return faces.compactMap { CTFontDescriptorCopyAttribute($0, kCTFontFamilyNameAttribute) as? String }
    }

    /// Fonts are only known while the app runs.
    static func register() {
        for file in files { CTFontManagerRegisterFontsForURL(file as CFURL, .process, nil) }
    }

    /// Copies a font file into the app. A family may be spread over several files.
    static func add(_ source: URL) throws -> Typeface {
        let isScoped = source.startAccessingSecurityScopedResource()
        defer { if isScoped { source.stopAccessingSecurityScopedResource() } }
        guard let family = families(in: source).first else { throw NotAFont() }
        let manager = FileManager.default
        try manager.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appending(path: source.lastPathComponent)
        if manager.fileExists(atPath: file.path) { try remove(file) }
        try manager.copyItem(at: source, to: file)
        if !CTFontManagerRegisterFontsForURL(file as CFURL, .process, nil) {
            // The device has these faces already, so there is nothing to keep.
            try manager.removeItem(at: file)
        }
        Typeface.forgetFonts()
        guard let typeface = Typeface(family: family) else { throw NotAFont() }
        return typeface
    }

    static func remove(_ typeface: Typeface) throws {
        for file in files where families(in: file).contains(typeface.id) { try remove(file) }
    }

    private static func remove(_ file: URL) throws {
        CTFontManagerUnregisterFontsForURL(file as CFURL, .process, nil)
        Typeface.forgetFonts()
        try FileManager.default.removeItem(at: file)
    }
}

extension UIFont {
    static func document(_ size: CGFloat, bold: Bool = false) -> UIFont { Typeface.current.font(size, bold: bold) }
}

extension Font {
    /// The font of notes at a fixed size, for miniatures that scale as a whole.
    static func document(_ size: CGFloat, bold: Bool = false) -> Font {
        Font(UIFont.document(size, bold: bold))
    }

    /// The font of notes in the interface, following the text size of the system. Where that is limited,
    /// `interfaceFont` is the one to use.
    static func interface(
        _ size: CGFloat, bold: Bool = false, style: TextStyle = .body, at typeSize: DynamicTypeSize? = nil
    ) -> Font {
        if Typeface.current != .builtIn, let name = Typeface.current.faceName(bold: bold) {
            return .custom(name, size: size, relativeTo: style)
        }
        let traits = typeSize.map { UITraitCollection(preferredContentSizeCategory: UIContentSizeCategory($0)) }
        return .document(UIFontMetrics(forTextStyle: style.ui).scaledValue(for: size, compatibleWith: traits), bold: bold)
    }
}

extension View {
    /// The font of notes in the interface at the text size of its surroundings, which bars with little
    /// room limit.
    func interfaceFont(_ size: CGFloat, bold: Bool = false, style: Font.TextStyle = .body) -> some View {
        modifier(InterfaceFont(size: size, bold: bold, style: style))
    }
}

private struct InterfaceFont: ViewModifier {
    let size: CGFloat
    let bold: Bool
    let style: Font.TextStyle
    @Environment(\.dynamicTypeSize) private var typeSize

    func body(content: Content) -> some View { content.font(.interface(size, bold: bold, style: style, at: typeSize)) }
}

private extension Font.TextStyle {
    var ui: UIFont.TextStyle {
        switch self {
        case .largeTitle: .largeTitle
        case .title: .title1
        case .title2: .title2
        case .title3: .title3
        case .headline: .headline
        case .subheadline: .subheadline
        case .callout: .callout
        case .footnote: .footnote
        case .caption: .caption1
        case .caption2: .caption2
        default: .body
        }
    }
}
