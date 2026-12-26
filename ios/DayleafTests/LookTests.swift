import SwiftUI
import XCTest

@testable import Dayleaf

/// A note looks the same while it is written and while it is read.
@MainActor
final class LookTests: XCTestCase {
    private var window: UIWindow!

    override func setUp() async throws {
        Typeface.current = .builtIn
        try? Vault.write(
            UIGraphicsImageRenderer(size: CGSize(width: 300, height: 120)).pngData {
                UIColor.darkGray.setFill()
                $0.fill(CGRect(x: 0, y: 0, width: 300, height: 120))
            }, to: "assets/look.png")
    }

    static let samples: [(String, String)] = [
        ("paragraphs", "一段話\n\n另一段話"),
        ("wrapped", "這是一段很長的話，長到一定會在螢幕上換行，這樣才看得出每一行的高度。English words are here as well, to be sure.\n\n第二段"),
        ("closing", "一二三四五六七八九十一二三四五六七八九**二十**、三四五\n\n後"),
        ("closing2", "一二三四五六七八九十一二三四五六七八九十**一二**、四五\n\n後"),
        ("soft", "第一行\n第二行\n第三行"),
        ("heading1", "前\n\n# 標題一\n\n後"),
        ("heading2", "前\n\n## 標題二\n\n後"),
        ("heading3", "前\n\n### 標題三\n\n後"),
        ("headings", "# 標題一\n\n## 標題二\n\n### 標題三\n\n後"),
        ("headingwrap", "# 這是一個很長很長的標題，長到一定要換行才放得下的標題\n\n後"),
        ("bullets", "- 一\n- 二\n- 三\n\n後"),
        ("bulletwrap", "- 這是一個很長的項目，長到一定會在螢幕上換行，這樣才看得出縮排\n- 二\n\n後"),
        ("nested", "- 一\n  - 二\n    - 三\n      - 四\n- 五\n\n後"),
        ("numbers", "8. 八\n9. 九\n10. 十\n\n後"),
        ("bignumbers", "98. 八\n99. 九\n100. 十\n\n後"),
        ("hugenumbers", "2024. 八\n2025. 九\n\n後"),
        ("nestednumbers", "1. 一\n   1. 二\n   2. 三\n2. 四\n\n後"),
        ("tasks", "- [ ] 一\n- [x] 二\n  - [ ] 三\n\n後"),
        ("taskwrap", "- [ ] 這是一個很長的待辦，長到一定會在螢幕上換行，這樣才看得出方塊的位置\n\n後"),
        ("quote", "> 引用一\n> 引用二\n\n後"),
        ("quotes", "> 引用一\n>\n> 引用二\n\n後"),
        ("quotenested", "> 外\n>\n> > 內\n\n後"),
        ("quotelist", "> - 一\n> - 二\n\n後"),
        ("callout", "> [!TIP]\n> 提示\n\n後"),
        ("calloutwrap", "> [!WARNING]\n> 這是一個很長的提示，長到一定會在螢幕上換行，這樣才看得出圖示的位置\n>\n> 第二段\n\n後"),
        ("calloutlist", "> [!NOTE]\n> - 一\n> - 二\n\n後"),
        ("code", "前\n\n```\nlet a = 1\nlet b = 2\n```\n\n後"),
        ("inline", "這是 `code` 和 ==標記== 和 **粗體** 和 *斜體*\n\n後"),
        ("rule", "前\n\n---\n\n後"),
        ("table", "前\n\n| 甲 | 乙 |\n| --- | --- |\n| 一 | 二 |\n| 三 | 四 |\n\n後"),
        ("picture", "前\n\n![](assets/look.png)\n\n後"),
        ("web", "前\n\n[一頁](https://example.com/a)\n\n後"),
        ("weburl", "前\n\nhttps://example.com/a\n\n後"),
        ("page", "前\n\n[[一則筆記]]\n\n後"),
        ("embed", "前\n\n![[一則筆記]]\n\n後"),
        ("long", (1...14).map { "- 第 \($0) 項" }.joined(separator: "\n") + "\n\n後"),
        ("cards", "[[一則筆記]]\n\n[[另一則筆記]]\n\n後"),
    ]

    private func render(_ view: some View) async throws -> CGImage {
        let host = UIHostingController(rootView: view)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        window = UIWindow(windowScene: scene)
        window.frame = CGRect(x: 0, y: 0, width: 390, height: 500)
        window.rootViewController = host
        host.safeAreaRegions = []
        window.makeKeyAndVisible()
        window.layoutIfNeeded()
        try await Task.sleep(for: .milliseconds(100))
        let format = UIGraphicsImageRendererFormat()
        format.scale = 3
        let image = UIGraphicsImageRenderer(size: window.bounds.size, format: format).image { _ in
            window.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
        }
        return try XCTUnwrap(image.cgImage)
    }

    /// Where something is to be seen in `image`, in points from `top`.
    private func bands(_ image: CGImage, from top: CGFloat = 0) throws -> [ClosedRange<Double>] {
        let (width, height) = (image.width, image.height)
        var pixels = [UInt32](repeating: 0, count: width * height)
        let context = try XCTUnwrap(CGContext(
            data: &pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        var bands: [ClosedRange<Double>] = []
        var start: Int?
        let first = Int(top * 3) + 30
        for y in first..<(first + 1100) {
            let row = pixels[(y * width + 90)..<((y + 1) * width - 60)]
            let isEmpty = row.allSatisfy { $0 == pixels[first * width + 90] }
            if !isEmpty, start == nil { start = y }
            if isEmpty, let begin = start {
                // Whether the gaps inside of a line of characters are seen depends on the pixels of the screen.
                let isSameLine = bands.last.map { Double(begin) / 3 - top - $0.upperBound < 4 } ?? false
                let from = isSameLine ? bands.removeLast().lowerBound : Double(begin) / 3 - top
                bands.append(from...Double(y) / 3 - top)
                start = nil
            }
        }
        return bands
    }

    /// Where there is yellow on each line that has some, in points.
    private func highlights(_ image: CGImage) throws -> [ClosedRange<Double>] {
        let (width, height) = (image.width, image.height)
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let context = try XCTUnwrap(CGContext(
            data: &pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        var lines: [ClosedRange<Double>] = []
        var isInside = false
        for y in 0..<height {
            let row = y * width * 4
            func isMarked(_ x: Int) -> Bool { Int(pixels[row + x * 4]) - Int(pixels[row + x * 4 + 2]) > 80 }
            guard let first = (0..<width).first(where: isMarked), let last = (0..<width).last(where: isMarked) else {
                isInside = false
                continue
            }
            let (from, to) = (Double(first) / 3, Double(last + 1) / 3)
            if isInside, let line = lines.popLast() {
                lines.append(min(line.lowerBound, from)...max(line.upperBound, to))
            } else {
                lines.append(from...to)
            }
            isInside = true
        }
        return lines
    }

    /// Color was left at the end of a line where the word itself had gone to the next, and in reading the
    /// colors broke their lines elsewhere than the words did.
    func testHighlightsStayBehindTheirWords() async throws {
        let text = "這是**粗體**、*斜體*、~~刪除線~~、==螢光 word==，也有後面的字"
        let appearance = Appearance()
        let library = Library()
        let theme = Theme.all[0]
        for size in [16.0, 40] {
            for width in stride(from: 250.0, through: 390, by: 10) {
                let editor = NoteEditor()
                editor.load(text)
                let written = try highlights(try await render(
                    EditorView(editor: editor, theme: theme, textSize: size).frame(width: width).ignoresSafeArea()))
                XCTAssertFalse(written.isEmpty)
                for line in written { XCTAssertGreaterThan(line.upperBound - line.lowerBound, 12, "\(size) \(width)") }
                guard size == 16 else { continue }
                let read = try highlights(try await render(
                    ReadingView(note: DayleafCore.parse(text), folder: Vault.root, target: .constant(nil), toggle: { _ in })
                        .environment(appearance).environment(library).environment(\.theme, theme).frame(width: width)))
                // A space where the line breaks is colored in one and not in the other.
                let isSame = written.count == read.count && zip(written, read).allSatisfy {
                    abs($0.lowerBound - $1.lowerBound) <= 1 && abs($0.upperBound - $1.upperBound) <= 4
                }
                XCTAssertTrue(isSame, "\(width) wide: written at \(written), read at \(read)")
            }
        }
    }

    func testReadingKeepsEveryLineInItsPlace() async throws {
        let appearance = Appearance()
        let library = Library()
        await library.refresh()
        let theme = Theme.all[0]
        for (name, text) in Self.samples {
            let editor = NoteEditor()
            editor.embed = { _ in .missing }
            editor.load(text)
            let written = try await render(EditorView(editor: editor, theme: theme, textSize: 16).ignoresSafeArea())
            let read = try await render(
                ReadingView(note: DayleafCore.parse(text), folder: Vault.root, target: .constant(nil), toggle: { _ in })
                    .environment(appearance).environment(library).environment(\.theme, theme))
            // The editor leaves the top of the screen free by itself.
            let (a, b) = (try bands(written, from: window.safeAreaInsets.top), try bands(read))
            XCTAssertFalse(a.isEmpty, name)
            let isSame = a.count == b.count && zip(a, b).allSatisfy {
                abs($0.lowerBound - $1.lowerBound) <= 1 && abs($0.upperBound - $1.upperBound) <= 1
            }
            if isSame { continue }
            XCTFail("\(name): written at \(a), read at \(b)")
            for (kind, image) in [("w", written), ("r", read)] {
                let shot = XCTAttachment(image: UIImage(cgImage: image), quality: .original)
                shot.name = "\(name)-\(kind)"
                add(shot)
            }
        }
    }
}
