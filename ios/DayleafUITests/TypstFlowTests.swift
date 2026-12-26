import XCTest

/// Typst documents where there is room for one thing: the source or the pages.
final class TypstFlowTests: FlowTestCase {
    private var editor: XCUIElement { app.textViews["editor"].firstMatch }
    private var text: String { editor.value as? String ?? "" }
    private func page(_ number: Int) -> XCUIElement { app.images["page-\(number)"].firstMatch }
    private var messages: XCUIElement { app.otherElements["messages"].firstMatch }

    override func setUp() async throws {
        try await super.setUp()
        try XCTSkipUnless(UIDevice.current.userInterfaceIdiom == .phone, "an iPad has room for both")
    }

    private func showPages() {
        app.buttons["頁面"].firstMatch.tap()
        XCTAssertTrue(page(1).waitForExistence(timeout: 20))
        settle()
    }

    private func showSource() {
        app.buttons["原始碼"].firstMatch.tap()
        settle()
    }

    func testANewDocument() {
        launch("--typst")
        app.buttons["新增"].firstMatch.tap()
        XCTAssertTrue(app.buttons["新筆記"].waitForExistence(timeout: 10))
        app.buttons["新筆記"].tap()
        settle()
        capture("400-new")
        app.buttons["Typst"].tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
        settle()
        app.typeText("= Hello\n\nfirst (one) -- \"two\" ")
        let bar = app.otherElements["keyboard-bar"]
        bar.buttons["#"].tap()
        app.typeText("lorem")
        bar.swipeLeft()
        settle()
        capture("401-symbols")
        bar.buttons["("].firstMatch.tap()
        app.typeText("9")
        bar.buttons[")"].firstMatch.tap()
        XCTAssertEqual(text, "= Hello\n\nfirst (one) -- \"two\" #lorem(9)")
        showPages()
        capture("402-pages")
        XCTAssertFalse(app.keyboards.firstMatch.exists)

        // A tap on the title leads to its source, where one goes on writing.
        page(1).coordinate(withNormalizedOffset: CGVector(dx: 0.16, dy: 0.092)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        app.typeText("XY")
        XCTAssertTrue(text.components(separatedBy: "\n")[0].contains("XY"), text)
        capture("403-at-the-title")
        app.buttons["完成"].firstMatch.tap()
        settle()
        capture("404-source")
        back()
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'XY'")).firstMatch.waitForExistence(timeout: 5))
        capture("405-card")
    }

    func testAnError() {
        launch("--typst")
        openNote("溪谷散步")
        capture("410-source")
        showPages()
        capture("411-pages")
        showSource()
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.75, dy: 0.22)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText(" #nope ")
        showPages()
        XCTAssertTrue(messages.waitForExistence(timeout: 10))
        capture("412-error")
        messages.buttons.firstMatch.tap()
        settle()
        capture("413-message")
        messages.buttons.matching(NSPredicate(format: "label CONTAINS '行'")).firstMatch.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        capture("414-at-the-error")
        XCTAssertTrue(messages.exists)
        // The caret is in front of the name.
        app.typeText("strong[x];")
        settle()
        XCTAssertTrue(text.contains("#strong[x];nope"), text)
        XCTAssertFalse(messages.exists)
        showPages()
        settle()
        XCTAssertFalse(messages.exists)
        capture("415-solved")
    }

    func testPagesZoomAndLead() {
        launch("--typst")
        openNote("溪谷散步")
        showPages()
        page(1).coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.2)).doubleTap()
        settle()
        settle()
        capture("420-magnified")
        XCTAssertGreaterThan(page(1).frame.width, app.frame.width * 2)
        page(1).coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.2)).doubleTap()
        settle()
        XCTAssertLessThan(page(1).frame.width, app.frame.width)
        // Where one was in the pages is where the source goes on.
        app.swipeUp()
        app.swipeUp()
        settle()
        capture("421-second-page")
        showSource()
        capture("422-source-there")
        app.buttons["更多"].firstMatch.tap()
        settle()
        capture("423-menu")
        XCTAssertFalse(app.buttons["屬性"].exists || app.buttons["閱讀"].exists || app.buttons["選取區塊"].exists)
        app.buttons["大綱"].tap()
        XCTAssertTrue(app.buttons["回程"].waitForExistence(timeout: 5))
        settle()
        capture("424-outline")
    }

    func testALongDocument() {
        launch("--typst")
        openNote("長篇")
        app.buttons["更多"].firstMatch.tap()
        app.buttons["大綱"].tap()
        XCTAssertTrue(app.buttons["第 1 章"].waitForExistence(timeout: 5))
        growSheet("大綱")
        // The list has only the rows that are on the screen.
        for _ in 0..<4 where !app.buttons["第 14 章"].isHittable {
            at(0.8, x: 0.5).press(forDuration: 0.05, thenDragTo: at(0.45, x: 0.5))
            settle()
        }
        app.buttons["第 14 章"].tap()
        settle()
        settle()
        capture("430-chapter")
        // The pages open at the same chapter.
        showPages()
        XCTAssertFalse(page(1).isHittable)
        settle()
        capture("431-chapter-on-the-page")
    }

    func testExport() {
        launch("--typst")
        openNote("溪谷散步")
        for name in ["PDF", "圖片"] {
            app.buttons["分享"].firstMatch.tap()
            settle()
            XCTAssertFalse(app.buttons["Markdown"].exists)
            app.buttons[name].tap()
            let sheet = app.otherElements["ActivityListView"]
            XCTAssertTrue(sheet.waitForExistence(timeout: 20))
            settle()
            capture("44\(name == "PDF" ? 0 : 1)-share")
            app.swipeDown(velocity: .fast)
            let close = app.buttons["header.closeButton"].firstMatch
            if sheet.exists, close.exists { close.tap() }
            XCTAssertTrue(sheet.waitForNonExistence(timeout: 5))
            settle()
        }
    }

    func testInTheDarkWithLargeText() {
        app.launchArguments = [
            "--demo", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW", "--typst", "--theme", "night",
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL",
        ]
        app.launch()
        openNote("溪谷散步")
        capture("450-source-dark-large")
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.6, dy: 0.3)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText(" #nope ")
        settle()
        capture("451-writing-dark-large")
        showPages0()
        capture("452-error-dark-large")
        messages.buttons.firstMatch.tap()
        settle()
        capture("453-message-dark-large")
    }

    /// With an error from the start there are no pages.
    private func showPages0() {
        app.buttons["頁面"].firstMatch.tap()
        XCTAssertTrue(messages.waitForExistence(timeout: 20))
        settle()
    }
}
