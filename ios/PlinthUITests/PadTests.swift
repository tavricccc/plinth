import XCTest

/// The layout of a wide window: the sidebar, what stands beside it, and the keyboard.
final class PadTests: FlowTestCase {
    private var sidebar: XCUIElement { app.otherElements["sidebar"] }
    private var editor: XCUIElement { app.textViews["editor"].firstMatch }

    override func setUp() async throws {
        try await super.setUp()
        try XCTSkipUnless(UIDevice.current.userInterfaceIdiom == .pad, "only for an iPad")
        XCUIDevice.shared.orientation = .landscapeLeft
    }

    override func tearDown() async throws { XCUIDevice.shared.orientation = .portrait }

    private func start(_ arguments: String...) {
        app.launchArguments = ["--demo", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + arguments
        app.launch()
        XCTAssertTrue(sidebar.waitForExistence(timeout: 20))
        settle()
    }

    /// The simulator does not deliver the first key after the start.
    private func connectKeyboard() {
        app.typeKey(.escape, modifierFlags: [])
        settle()
    }

    private func goBack() {
        app.navigationBars.buttons["BackButton"].firstMatch.tap()
        settle()
    }

    /// Under load the simulator holds a key for so long that it counts twice, which can undo what it did.
    private func press(
        _ key: String, _ modifiers: XCUIElement.KeyModifierFlags, line: UInt = #line, until isDone: () -> Bool
    ) {
        for _ in 0..<3 {
            app.typeKey(key, modifierFlags: modifiers)
            for _ in 0..<5 {
                if isDone() { return }
                Thread.sleep(forTimeInterval: 0.5)
            }
        }
        capture("399-\(key)-does-nothing")
        XCTFail("\(key) does nothing", line: line)
    }

    func testSidebar() {
        start()
        capture("300-home")
        XCTAssertFalse(app.tabBars.firstMatch.exists)
        XCTAssertTrue(sidebar.buttons["主頁"].isSelected)
        sidebar.buttons["日曆"].tap()
        XCTAssertTrue(app.buttons["寫今天的日記"].waitForExistence(timeout: 5))
        settle()
        capture("301-calendar")
        sidebar.buttons["待辦"].tap()
        XCTAssertTrue(app.buttons["交英文作業"].waitForExistence(timeout: 5))
        settle()
        capture("302-tasks")
        sidebar.buttons["小說"].tap()
        XCTAssertTrue(main("第三章 雨夜").waitForExistence(timeout: 5))
        XCTAssertTrue(sidebar.buttons["小說"].isSelected)
        settle()
        capture("303-folder")
        sidebar.buttons["展開日記"].tap()
        XCTAssertTrue(sidebar.buttons["隨手記"].waitForExistence(timeout: 3))
        sidebar.buttons["搜尋"].tap()
        XCTAssertTrue(app.textFields["搜尋"].waitForExistence(timeout: 5))
        // Return puts the keyboard away, which covers the end of the sidebar.
        app.typeText("黑貓\n")
        settle()
        capture("304-search")
        sidebar.buttons["設定"].tap()
        XCTAssertTrue(app.navigationBars["設定"].waitForExistence(timeout: 5))
        settle()
        capture("305-settings")
        // It is a sheet on top of the app, not a screen of its own.
        XCTAssertLessThan(app.navigationBars["設定"].frame.width, app.frame.width * 0.75)
        app.buttons["完成"].tap()
        settle()
        sidebar.buttons["最近刪除"].tap()
        XCTAssertTrue(app.navigationBars["最近刪除"].waitForExistence(timeout: 5))
        app.buttons["完成"].tap()
        settle()

        // It stays away until it is asked for, also the next time.
        app.buttons["隱藏側邊欄"].tap()
        settle()
        capture("306-without-sidebar")
        XCTAssertFalse(sidebar.exists)
        app.terminate()
        app.launchArguments.removeAll { $0 == "--demo" }
        app.launch()
        XCTAssertTrue(app.buttons["顯示側邊欄"].waitForExistence(timeout: 20))
        XCTAssertFalse(sidebar.exists)
        app.buttons["顯示側邊欄"].tap()
        XCTAssertTrue(sidebar.waitForExistence(timeout: 5))
    }

    func testANoteAndTheWayBack() {
        start("--embeds", "--long")
        let card = main("會議記錄")
        app.swipeUp()
        settle()
        let place = card.frame
        card.tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        settle()
        capture("310-note")
        XCTAssertTrue(sidebar.exists)
        XCTAssertGreaterThanOrEqual(editor.frame.minX, sidebar.frame.maxX - 1)
        // Another note goes on top of this one.
        let first = editor.value as? String
        sidebar.buttons["讀書計畫"].tap()
        settle()
        capture("311-another-note")
        XCTAssertNotEqual(editor.value as? String, first)
        goBack()
        capture("312-back-to-the-note")
        XCTAssertEqual(editor.value as? String, first)
        goBack()
        capture("313-back-home")
        XCTAssertFalse(editor.exists)
        XCTAssertEqual(main("會議記錄").frame.minY, place.minY, accuracy: 2)
    }

    func testOutline() {
        start()
        main("格式總覽").tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        settle()
        app.navigationBars.buttons["大綱"].tap()
        let outline = app.otherElements["outline"]
        XCTAssertTrue(outline.waitForExistence(timeout: 5))
        settle()
        capture("320-outline")
        XCTAssertGreaterThan(outline.frame.minX, editor.frame.midX)
        outline.buttons["清單"].tap()
        settle()
        capture("321-at-a-heading")
        // It follows what is written.
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.13)).tap()
        settle()
        app.typeText("\n\n## Later\n")
        XCTAssertTrue(outline.buttons["Later"].waitForExistence(timeout: 5))
        capture("322-outline-follows")
        app.navigationBars.buttons["大綱"].tap()
        settle()
        XCTAssertFalse(outline.exists)
    }

    func testMovingNotes() {
        start()
        let note = main("會議記錄")
        note.press(forDuration: 0.9, thenDragTo: sidebar.buttons["小說"], withVelocity: .slow, thenHoldForDuration: 0.6)
        settle()
        capture("330-dropped")
        sidebar.buttons["小說"].tap()
        XCTAssertTrue(main("會議記錄").waitForExistence(timeout: 5))
        settle()
        capture("331-in-the-folder")
        main("會議記錄").press(forDuration: 1)
        settle()
        capture("332-menu")
        app.buttons["移到⋯"].tap()
        settle()
        capture("333-where-to")
        app.collectionViews.buttons["主頁"].firstMatch.tap()
        settle()
        XCTAssertFalse(app.buttons["會議記錄"].exists)
        sidebar.buttons["主頁"].tap()
        XCTAssertTrue(main("會議記錄").waitForExistence(timeout: 5))
        sidebar.buttons["小說"].press(forDuration: 1)
        settle()
        capture("334-folder-menu")
    }

    func testShortcuts() {
        start()
        connectKeyboard()
        let outline = app.otherElements["outline"]
        press("\\", .command) { !self.sidebar.exists }
        press("\\", .command) { self.sidebar.exists }
        press("3", .option) { self.app.buttons["交英文作業"].exists }
        press("1", .option) { self.main("格式總覽").exists }
        press("n", .command) { self.editor.exists }
        settle()
        app.typeText("Keys\nfirst ")
        let bold = "# Keys\n\nfirst ****"
        press("b", .command) { self.editor.value as? String == bold }
        app.typeText("bold")
        let text = "# Keys\n\nfirst **bold**"
        XCTAssertEqual(editor.value as? String, text)
        // From inside the text it goes away as well, and types nothing.
        press("3", .option) { self.app.buttons["交英文作業"].exists }
        press("[", .command) { self.editor.exists }
        XCTAssertEqual(editor.value as? String, text)
        press("l", [.command, .option]) { outline.exists }
        press("p", .command) { self.app.textFields["搜尋"].exists }
        settle()
        press("[", .command) { self.editor.exists }
        settle()
        capture("340-back-in-the-note")
        XCTAssertEqual(editor.value as? String, text)
        press("[", .command) { !self.editor.exists }
        press("]", .command) { self.editor.exists }
        settle()
        // The bar for that makes the button at the bottom go away.
        XCTAssertTrue(main("新增").exists)
        press("f", .command) { !self.app.buttons["新增"].exists }
        settle()
        capture("341-find")
        app.typeKey(.escape, modifierFlags: [])
        settle()
        press(",", .command) { self.app.navigationBars["設定"].exists }
        app.navigationBars["設定"].buttons["完成"].tap()
        settle()
        press("d", .option) { self.app.buttons["還圖書館的書"].exists }
        settle()
        capture("342-diary")
    }

    func testTurningWhileWriting() {
        start()
        main("會議記錄").tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        settle()
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.4)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText(" one")
        capture("350-writing")
        for (index, side) in [UIDeviceOrientation.portrait, .landscapeRight].enumerated() {
            XCUIDevice.shared.orientation = side
            settle()
            XCTAssertTrue(app.keyboards.firstMatch.exists)
            app.typeText(" more")
            settle()
            capture("35\(index + 1)-turned")
        }
        XCTAssertEqual((editor.value as? String)?.contains(" one more more"), true)
    }

    /// Drags the corner of the window, as far as this iPad has windows.
    private func resize(to width: CGFloat) {
        let origin = XCUIApplication(bundleIdentifier: "com.apple.springboard").coordinate(withNormalizedOffset: .zero)
        let (window, screen) = (app.frame, XCUIScreen.main.screenshot().image.size)
        // The app does not know where its window is: one that is not as wide as the screen is in its middle.
        let edge = (max(screen.width, screen.height) + window.width) / 2
        origin.withOffset(CGVector(dx: edge - 6, dy: window.maxY - 6)).press(
            forDuration: 0.2, thenDragTo: origin.withOffset(CGVector(dx: edge - window.width + width, dy: window.maxY - 8)),
            withVelocity: 400, thenHoldForDuration: 0.4)
        settle()
        settle()
    }

    /// A narrow window is an iPhone, and the note in it is the same one.
    func testANarrowWindow() throws {
        start()
        let full = app.frame.width
        addTeardownBlock { @MainActor in
            for _ in 0..<3 where self.app.frame.width < full { self.resize(to: full * 1.2) }
        }
        main("格式總覽").tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        settle()
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.13)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText("one")
        app.buttons["收起鍵盤"].tap()
        settle()
        let text = editor.value as? String
        resize(to: 390)
        try XCTSkipIf(app.frame.width == full, "no windows on this iPad")
        capture("370-narrow-note")
        XCTAssertLessThan(app.frame.width, 500)
        XCTAssertFalse(sidebar.exists)
        XCTAssertEqual(editor.value as? String, text)
        XCTAssertTrue(app.buttons["復原"].isHittable)
        goBack()
        XCTAssertTrue(app.buttons["待辦"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["隱藏側邊欄"].exists || app.buttons["顯示側邊欄"].exists)
        capture("371-narrow-home")
        app.buttons["待辦"].firstMatch.tap()
        settle()
        capture("372-narrow-tasks")
        resize(to: full * 0.72)
        capture("373-in-between")
        XCTAssertTrue(sidebar.waitForExistence(timeout: 5))
        XCTAssertTrue(sidebar.buttons["待辦"].isSelected)
    }

    func testPortraitInTheDark() {
        XCUIDevice.shared.orientation = .portrait
        start("--theme", "night")
        capture("360-home-dark")
        main("格式總覽").tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        settle()
        capture("361-note-dark")
        app.navigationBars.buttons["大綱"].tap()
        XCTAssertTrue(app.otherElements["outline"].waitForExistence(timeout: 5))
        settle()
        capture("362-outline-dark")
        XCTAssertGreaterThan(editor.frame.width, 400)
        goBack()
        if !sidebar.exists { app.buttons["顯示側邊欄"].tap() }
        XCTAssertTrue(sidebar.waitForExistence(timeout: 5))
        sidebar.buttons["日曆"].tap()
        settle()
        capture("363-calendar-dark")
        sidebar.buttons["設定"].tap()
        settle()
        capture("364-settings-dark")
    }
}
