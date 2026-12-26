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

    private func start(_ arguments: String..., place: String = "筆記") {
        app.launchArguments = ["--demo", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + arguments
        app.launch()
        XCTAssertTrue(sidebar.waitForExistence(timeout: 20))
        go(to: place)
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
        start(place: "今天")
        capture("300-today")
        XCTAssertFalse(app.tabBars.firstMatch.exists)
        XCTAssertTrue(sidebar.buttons["今天"].isSelected)
        // The tasks and thoughts stand beside the diary.
        let panel = part("dayPanel")
        XCTAssertGreaterThan(panel.frame.minX, app.frame.midX)
        XCTAssertTrue(app.textFields["entry"].exists)
        // The keyboard leaves with the diary, and the month is there at once.
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.4)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        go(to: "日曆")
        XCTAssertTrue(part("month").waitForExistence(timeout: 5))
        XCTAssertTrue(
            part("month").buttons.matching(NSPredicate(format: "label CONTAINS '月15日'")).firstMatch
                .waitForExistence(timeout: 5))
        capture("301-calendar")
        go(to: "待辦")
        XCTAssertTrue(app.buttons["交英文作業"].waitForExistence(timeout: 5))
        capture("302-tasks")
        go(to: "筆記")
        capture("303-notes")
        main("小說").tap()
        XCTAssertTrue(main("第三章 雨夜").waitForExistence(timeout: 5))
        XCTAssertTrue(sidebar.buttons["筆記"].isSelected)
        settle()
        capture("303-folder")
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
        openTrash()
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
        sidebar.buttons["長待辦"].tap()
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
        note.press(forDuration: 0.9, thenDragTo: main("小說"), withVelocity: .slow, thenHoldForDuration: 0.6)
        settle()
        capture("330-dropped")
        main("小說").tap()
        XCTAssertTrue(main("會議記錄").waitForExistence(timeout: 5))
        settle()
        capture("331-in-the-folder")
        main("會議記錄").press(forDuration: 1)
        settle()
        capture("332-menu")
        app.buttons["移到⋯"].tap()
        settle()
        capture("333-where-to")
        app.collectionViews.buttons["筆記"].firstMatch.tap()
        settle()
        // Its name may still be among the recent notes at the side.
        XCTAssertFalse(app.buttons.matching(identifier: "會議記錄").allElementsBoundByIndex.contains { $0.frame.minX >= sidebar.frame.maxX })
        go(to: "筆記")
        XCTAssertTrue(main("會議記錄").waitForExistence(timeout: 5))
        main("小說").press(forDuration: 1)
        settle()
        capture("334-folder-menu")
    }

    /// Any folder can be reached without dragging, also from the menu of the open note.
    func testMovingTheOpenNote() {
        start()
        main("會議記錄").tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        settle()
        app.navigationBars.buttons["更多"].firstMatch.tap()
        app.buttons["移到⋯"].tap()
        settle()
        capture("335-where-to-from-the-note")
        app.collectionViews.buttons["小說"].firstMatch.tap()
        settle()
        go(to: "筆記")
        main("小說").tap()
        XCTAssertTrue(main("會議記錄").waitForExistence(timeout: 5))
    }

    func testShortcuts() {
        start()
        connectKeyboard()
        let outline = app.otherElements["outline"]
        press("\\", .command) { !self.sidebar.exists }
        press("\\", .command) { self.sidebar.exists }
        press("3", .option) { self.app.buttons["交英文作業"].exists }
        press("4", .option) { self.main("小說").exists }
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
        XCTAssertTrue(app.buttons["待辦"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["隱藏側邊欄"].exists || app.buttons["顯示側邊欄"].exists)
        capture("371-narrow-home")
        go(to: "待辦")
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
