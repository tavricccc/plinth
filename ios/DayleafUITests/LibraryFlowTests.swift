import XCTest

/// The home screen, its folders and files.
final class LibraryFlowTests: FlowTestCase {
    func testFilesOutsideOfTheLibrary() {
        launch()
        XCTAssertTrue(app.buttons["採訪逐字稿"].waitForExistence(timeout: 20))
        app.buttons["更多"].firstMatch.tap()
        settle()
        capture("50-library-menu")
        app.buttons["打開檔案"].tap()
        XCTAssertTrue(app.buttons["取消"].firstMatch.waitForExistence(timeout: 10))
        settle()
        capture("51-file-picker")
        app.buttons["取消"].firstMatch.tap()
        settle()
        openNote("採訪逐字稿")
        capture("52-local-file")
        app.buttons["匯入"].tap()
        settle()
        XCTAssertFalse(app.buttons["匯入"].exists)
        back()
        XCTAssertFalse(app.staticTexts["未同步的檔案"].exists)
        XCTAssertTrue(app.buttons["採訪逐字稿"].exists)
        capture("53-imported")
    }

    func testFolders() {
        launch()
        let novel = app.buttons["小說"].firstMatch
        XCTAssertTrue(novel.waitForExistence(timeout: 20))
        novel.press(forDuration: 1)
        settle()
        capture("70-folder-menu")
        app.buttons["重新命名"].tap()
        let name = app.textFields.firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 5))
        name.typeText(" two")
        app.buttons["重新命名"].tap()
        let renamed = app.buttons["小說 two"].firstMatch
        XCTAssertTrue(renamed.waitForExistence(timeout: 5))
        renamed.tap()
        settle()
        capture("71-folder")
        openNote("角色設定")
        capture("72-note-in-folder")
        back()
        XCTAssertTrue(app.buttons["第三章 雨夜"].waitForExistence(timeout: 5))
        back()

        // Choose a note and a folder, and move the note into it.
        XCTAssertTrue(app.buttons["會議記錄"].firstMatch.waitForExistence(timeout: 5))
        app.buttons["更多"].firstMatch.tap()
        app.buttons["選取"].tap()
        app.buttons["會議記錄"].firstMatch.tap()
        settle()
        capture("73-choosing")
        app.buttons["移到"].tap()
        settle()
        capture("74-move")
        app.collectionViews.buttons["日記"].firstMatch.tap()
        settle()
        XCTAssertFalse(app.buttons["會議記錄"].exists)
        app.buttons["更多"].firstMatch.tap()
        app.buttons["列表"].tap()
        settle()
        capture("75-list")
    }

    /// A folder can have a symbol.
    func testFolderIcon() {
        launch()
        let folder = app.buttons["小說"].firstMatch
        XCTAssertTrue(folder.waitForExistence(timeout: 20))
        folder.press(forDuration: 1)
        app.buttons["圖示"].tap()
        settle()
        capture("160-icons")
        app.buttons["靈感"].tap()
        settle()
        capture("161-icon")
    }

    func testDiaryFolder() {
        launch()
        let folder = app.buttons["日記"].firstMatch
        XCTAssertTrue(folder.waitForExistence(timeout: 20))
        folder.tap()
        XCTAssertTrue(app.buttons["今天的日記"].waitForExistence(timeout: 5))
        settle()
        capture("170-diary-folder")

        // What is written there goes into today.
        app.buttons["新增"].firstMatch.tap()
        XCTAssertTrue(app.buttons["隨手記"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.buttons["新筆記"].exists)
        app.buttons["日記"].firstMatch.tap()
        app.typeText("evening walk")
        settle()
        capture("172-diary-panel")
        app.buttons["加入"].tap()
        XCTAssertTrue(app.staticTexts["已放進日記"].waitForExistence(timeout: 5))

        app.buttons["今天的日記"].tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        XCTAssertEqual((app.textViews["editor"].value as? String)?.hasSuffix("evening walk\n"), true)
        settle()
        app.navigationBars.buttons["選日期"].tap()
        settle()
        capture("173-day-picker")
    }

    func testEmptyLibrary() {
        launch("--empty")
        XCTAssertTrue(app.staticTexts["還沒有筆記"].waitForExistence(timeout: 20))
        settle()
        capture("30-empty")
    }

    func testTemplatesAndPlace() { templatesAndPlace() }

    func testTemplatesAndPlaceInTheDark() { templatesAndPlace("--theme", "night") }

    private func templatesAndPlace(_ theme: String...) {
        let suffix = theme.isEmpty ? "" : "-dark"
        app.launchArguments = ["--demo", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + theme
        app.launch()
        app.buttons["小說"].firstMatch.tap()
        settle()
        app.buttons["新增"].tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
        app.buttons["新筆記"].tap()
        app.typeText("half a thought")
        settle()
        capture("180-note-panel" + suffix)
        app.buttons["每週回顧"].tap()
        let editor = app.textViews["editor"]
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        settle()
        XCTAssertEqual((editor.value as? String)?.contains("每週回顧"), true)
        capture("184-from-a-template" + suffix)
        back()
        // It went into the folder on screen.
        XCTAssertTrue(app.buttons["第三章 雨夜"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS '每週回顧'")).firstMatch.exists)
        app.buttons["新增"].tap()
        XCTAssertTrue(app.buttons["新筆記"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.textViews["隨手記"].exists || app.textFields["隨手記"].exists)
        let draft = app.descendants(matching: .any).matching(NSPredicate(format: "value == 'half a thought'")).firstMatch
        XCTAssertTrue(draft.exists)
        capture("185-draft-kept" + suffix)
    }
}
