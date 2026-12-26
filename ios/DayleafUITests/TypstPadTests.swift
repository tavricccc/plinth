import XCTest

/// Typst documents in a wide window: the source and the pages side by side.
final class TypstPadTests: FlowTestCase {
    private var editor: XCUIElement { app.textViews["editor"].firstMatch }
    private var text: String { editor.value as? String ?? "" }
    private func page(_ number: Int) -> XCUIElement { app.images["page-\(number)"].firstMatch }
    private var messages: XCUIElement { app.otherElements["messages"].firstMatch }
    private var sidebar: XCUIElement { app.otherElements["sidebar"] }
    private var outline: XCUIElement { app.otherElements["outline"] }
    private func view(_ name: String) -> XCUIElement { app.segmentedControls.buttons[name] }

    override func setUp() async throws {
        try await super.setUp()
        try XCTSkipUnless(UIDevice.current.userInterfaceIdiom == .pad, "only for an iPad")
        XCUIDevice.shared.orientation = .landscapeLeft
    }

    override func tearDown() async throws { XCUIDevice.shared.orientation = .portrait }

    private func launch(into name: String, _ arguments: String...) {
        app.launchArguments = ["--demo", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW", "--typst"] + arguments
        app.launch()
        XCTAssertTrue(sidebar.waitForExistence(timeout: 20))
        go(to: "筆記")
        main(name).tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        XCTAssertTrue(page(1).waitForExistence(timeout: 20))
        settle()
    }

    func testSideBySide() {
        launch(into: "溪谷散步")
        capture("500-split")
        XCTAssertTrue(view("並排").isSelected)
        XCTAssertLessThanOrEqual(editor.frame.maxX, page(1).frame.minX)
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.42)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText(" #lorem(30) ")
        settle()
        capture("501-live")
        XCTAssertFalse(messages.exists)
        app.typeText("#nope ")
        XCTAssertTrue(messages.waitForExistence(timeout: 10))
        settle()
        capture("502-error")
        XCTAssertTrue(page(1).exists)
        app.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 6))
        XCTAssertTrue(messages.waitForNonExistence(timeout: 10))
        // A tap on the pages puts the caret there.
        page(1).coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.078)).tap()
        settle()
        app.typeText("XY")
        settle()
        XCTAssertTrue(text.components(separatedBy: "\n").first { $0.hasPrefix("= ") }?.contains("XY") == true, text)
        capture("503-at-the-title")
    }

    func testTheChoiceIsRemembered() {
        launch(into: "溪谷散步")
        view("頁面").tap()
        settle()
        capture("510-pages")
        XCTAssertFalse(editor.isHittable)
        page(1).coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.2)).doubleTap()
        settle()
        settle()
        capture("511-magnified")
        app.terminate()
        app.launchArguments.removeAll { $0 == "--demo" }
        app.launch()
        XCTAssertTrue(main("溪谷散步").waitForExistence(timeout: 20))
        main("溪谷散步").tap()
        XCTAssertTrue(page(1).waitForExistence(timeout: 20))
        XCTAssertTrue(view("頁面").isSelected)
        view("原始碼").tap()
        settle()
        capture("512-source")
        XCTAssertFalse(page(1).isHittable)
        XCTAssertGreaterThan(editor.frame.width, 700)
    }

    func testWithTheOutline() {
        launch(into: "長篇")
        app.navigationBars.buttons["大綱"].tap()
        XCTAssertTrue(outline.waitForExistence(timeout: 5))
        settle()
        capture("520-outline")
        XCTAssertFalse(sidebar.exists)
        XCTAssertTrue(view("並排").isSelected)
        outline.buttons["第 6 章"].tap()
        settle()
        settle()
        capture("521-chapter")
        XCTAssertFalse(page(1).isHittable)
        app.buttons["顯示側邊欄"].tap()
        settle()
        capture("522-sidebar-again")
        XCTAssertFalse(outline.exists)
        // Upright there is room for two things only.
        XCUIDevice.shared.orientation = .portrait
        settle()
        settle()
        capture("523-upright")
        XCTAssertTrue(view("原始碼").isSelected)
        view("並排").tap()
        settle()
        capture("524-upright-split")
        XCTAssertFalse(sidebar.exists)
        XCTAssertTrue(page(6).exists)
    }

    /// A narrow window is an iPhone: the source or the pages, and one button between them.
    func testANarrowWindow() throws {
        launch(into: "溪谷散步")
        let full = app.frame.width
        addTeardownBlock { @MainActor in
            for _ in 0..<3 where self.app.frame.width < full { self.resize(to: full * 1.2) }
        }
        let before = text
        resize(to: 390)
        try XCTSkipIf(app.frame.width == full, "no windows on this iPad")
        XCTAssertLessThan(app.frame.width, 500)
        capture("540-narrow")
        XCTAssertFalse(view("並排").exists)
        XCTAssertEqual(text, before)
        app.buttons["頁面"].firstMatch.tap()
        XCTAssertTrue(page(1).waitForExistence(timeout: 20))
        settle()
        XCTAssertLessThan(page(1).frame.width, app.frame.width)
        capture("541-narrow-pages")
        resize(to: full * 1.2)
        XCTAssertTrue(view("並排").waitForExistence(timeout: 5))
        XCTAssertTrue(view("並排").isSelected)
        capture("542-wide-again")
    }

    func testInTheDark() {
        launch(into: "溪谷散步", "--theme", "night")
        capture("530-split-dark")
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.75, dy: 0.2)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText(" #nope ")
        XCTAssertTrue(messages.waitForExistence(timeout: 10))
        messages.buttons.firstMatch.tap()
        settle()
        capture("531-message-dark")
    }
}
