import UIKit
import XCTest

@testable import Dayleaf

/// The window of the app itself becomes narrow and wide, as it does in Split View and Stage Manager.
@MainActor
final class WidthTests: XCTestCase {
    private let path = "寬度.md"
    private var library: Library!
    private var window: UIWindow!
    private var frame = CGRect.zero

    override func setUp() async throws {
        try XCTSkipUnless(UIDevice.current.userInterfaceIdiom == .pad, "only for an iPad")
        library = try XCTUnwrap(Entry.library)
        // Not that of another test.
        window = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            .flatMap(\.windows).first { $0.frame.width > 500 && $0.rootViewController != nil })
        frame = window.frame
        let text = "# 寬度\n\n" + (1...80).map { "第 \($0) 段，寫得夠長，才會在窄的視窗裡換行，寬的時候不會。" }.joined(separator: "\n\n")
        try Vault.write(Data(text.utf8), to: path)
    }

    override func tearDown() async throws {
        guard window != nil else { return }
        library.close()
        try? FileManager.default.removeItem(at: Vault.url(path))
        window.traitOverrides.remove(UITraitHorizontalSizeClass.self)
        window.traitOverrides.remove(UITraitVerticalSizeClass.self)
        window.frame = frame
    }

    private func resize(_ width: CGFloat, isWide: Bool) async throws {
        window.traitOverrides.horizontalSizeClass = isWide ? .regular : .compact
        window.traitOverrides.verticalSizeClass = .regular
        window.frame = CGRect(x: 0, y: 0, width: width, height: frame.height)
        try await Task.sleep(for: .seconds(1))
    }

    func testWritingGoesOnInAnotherWidth() async throws {
        try await resize(1000, isWide: true)
        library.open(path)
        try await Task.sleep(for: .seconds(1))
        let document = try XCTUnwrap(library.document)
        let text = document.editor.textView
        XCTAssertTrue(text.becomeFirstResponder())
        let place = (text.text as NSString).range(of: "第 40 段")
        text.selectedRange = place
        text.scrollRangeToVisible(place)
        text.insertText("第四十段")
        try await Task.sleep(for: .seconds(0.6))
        let caret = text.selectedRange
        let wide = text.bounds.width
        for (width, isWide) in [(CGFloat(375), false), (1000, true), (375, false)] {
            try await resize(width, isWide: isWide)
            XCTAssertTrue(library.document === document)
            XCTAssertTrue(text.window === window, "\(width)")
            XCTAssertTrue(text.isFirstResponder, "\(width)")
            XCTAssertEqual(text.selectedRange, caret, "\(width)")
            XCTAssertEqual(text.bounds.width < wide, !isWide)
            // One still sees what one was writing.
            let line = text.caretRect(for: try XCTUnwrap(text.selectedTextRange).start)
            XCTAssertTrue(text.bounds.insetBy(dx: 0, dy: -1).contains(line), "\(width): \(line) in \(text.bounds)")
        }
        text.insertText("！")
        XCTAssertTrue(document.editor.text.contains("第四十段！，寫得夠長"))
    }
}
