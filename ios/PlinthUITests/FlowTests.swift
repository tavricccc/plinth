import XCTest

/// Goes through the app like a user and keeps a screenshot of every screen.
@MainActor
final class FlowTests: XCTestCase {
    private let app = XCUIApplication()

    override func setUp() async throws { continueAfterFailure = false }

    private func launch(_ arguments: String...) {
        app.launchArguments =
            ["--demo", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + arguments
        app.launch()
    }

    private func capture(_ name: String) {
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func settle() { Thread.sleep(forTimeInterval: 0.8) }

    private func openNote(_ name: String) {
        app.buttons[name].firstMatch.tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        settle()
    }

    private func back() {
        app.navigationBars.buttons.element(boundBy: 0).tap()
        settle()
    }

    func testReadingAndWriting() {
        launch()
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        settle()
        capture("01-list")

        openNote("格式總覽")
        capture("02-editor")
        app.swipeUp()
        settle()
        capture("03-editor-end")
        app.buttons["閱讀"].tap()
        settle()
        capture("04-reading")
        app.swipeUp()
        settle()
        capture("05-reading-end")
        app.buttons["編輯"].tap()
        app.buttons["更多"].firstMatch.tap()
        settle()
        capture("06-menu")
        app.buttons["排列區塊"].tap()
        settle()
        capture("06-blocks")
        app.buttons["完成"].tap()
        settle()
        app.buttons["更多"].firstMatch.tap()
        app.buttons["大綱"].tap()
        settle()
        capture("07-outline")
        app.buttons["清單"].tap()
        settle()
        back()

        app.buttons["新增筆記"].firstMatch.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
        app.typeText("Night rain\nIt rained all week.\n- cat litter\nnew book\n\nThe end")
        settle()
        capture("08-writing")
        app.buttons["粗體"].tap()
        app.typeText("bold")
        settle()
        capture("09-bold")
        app.buttons["收起鍵盤"].tap()
        settle()
        capture("10-written")
        back()
        XCTAssertTrue(app.buttons["Night rain"].waitForExistence(timeout: 5))

        app.swipeUp()
        settle()
        app.buttons["會議記錄"].firstMatch.press(forDuration: 1)
        settle()
        capture("11-actions")
        app.buttons["刪除"].firstMatch.tap()
        XCTAssertTrue(app.buttons["復原"].waitForExistence(timeout: 3))
        settle()
        capture("12-deleted")
        app.buttons["復原"].tap()
        XCTAssertTrue(app.buttons["會議記錄"].waitForExistence(timeout: 5))

        app.swipeDown()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.waitForExistence(timeout: 5))
        search.tap()
        search.typeText("黑貓")
        settle()
        capture("13-search")
    }

    func testSettingsInTheDark() {
        launch("--theme", "night")
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        capture("20-list-dark")
        openNote("格式總覽")
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.17)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
        settle()
        capture("21-editor-dark")
        back()
        app.buttons["更多"].firstMatch.tap()
        app.buttons["設定"].tap()
        settle()
        capture("22-settings-dark")
        app.buttons["theme-day"].tap()
        settle()
        capture("23-settings-day")
        app.buttons["完成"].tap()
        app.buttons["更多"].firstMatch.tap()
        app.buttons["最近刪除"].tap()
        settle()
        capture("24-trash-empty")
    }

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

    func testPictureMenuAndBlockDrag() {
        launch("--gestures")
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        openNote("格式總覽")
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.32)).press(forDuration: 1)
        let remove = app.buttons["刪除圖片"].firstMatch
        XCTAssertTrue(remove.waitForExistence(timeout: 5))
        capture("60-picture-menu")
        remove.tap()
        settle()
        XCTAssertTrue(app.buttons["閱讀"].waitForExistence(timeout: 5))
        app.buttons["更多"].firstMatch.tap()
        app.buttons["排列區塊"].tap()
        settle()
        XCTAssertFalse(app.staticTexts["月亮"].exists)
        let first = app.cells.containing(.staticText, identifier: "第一段").firstMatch
        let second = app.cells.containing(.staticText, identifier: "第二段").firstMatch
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        let handle = first.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.5))
        let destination = second.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.9))
        handle.press(forDuration: 0.6, thenDragTo: destination)
        settle()
        capture("61-reordered")
        XCTAssertLessThan(second.frame.midY, first.frame.midY)
        app.buttons["完成"].tap()
        settle()
        app.buttons["閱讀"].tap()
        settle()
        capture("62-after-drag")
        XCTAssertLessThan(app.staticTexts["第二段"].frame.midY, app.staticTexts["第一段"].frame.midY)
    }

    func testEmptyLibrary() {
        launch("--empty")
        XCTAssertTrue(app.staticTexts["還沒有筆記"].waitForExistence(timeout: 20))
        settle()
        capture("30-empty")
    }

    /// Needs the sync worker; see `.github/workflows/ios.yml`.
    func testSyncWithTheWorker() async throws {
        let environment = ProcessInfo.processInfo.environment
        guard let server = environment["PLINTH_SYNC_URL"], let token = environment["PLINTH_SYNC_TOKEN"]
        else { throw XCTSkip("PLINTH_SYNC_URL is not set") }

        func agent(_ tool: String, _ arguments: [String: String]) async throws -> String {
            var request = URLRequest(url: URL(string: server + "/mcp")!)
            request.httpMethod = "POST"
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
            request.httpBody = try JSONSerialization.data(withJSONObject: [
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": ["name": tool, "arguments": arguments],
            ])
            let (data, _) = try await URLSession.shared.data(for: request)
            return String(decoding: data, as: UTF8.self)
        }
        _ = try await agent("create_note", ["path": "來自代理", "content": "# 來自代理\n\n哈囉\n"])

        launch()
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        app.buttons["更多"].firstMatch.tap()
        app.buttons["設定"].tap()
        app.textFields["伺服器"].tap()
        app.textFields["伺服器"].typeText(server)
        app.secureTextFields["金鑰"].tap()
        app.secureTextFields["金鑰"].typeText(token)
        app.buttons["連線"].tap()
        let done = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH '上次同步'")).firstMatch
        XCTAssertTrue(done.waitForExistence(timeout: 30))
        capture("40-synced")
        app.buttons["完成"].tap()
        XCTAssertTrue(app.buttons["來自代理"].waitForExistence(timeout: 10))
        capture("41-from-agent")
        let found = try await agent("search_notes", ["query": "黑貓踩過去"])
        XCTAssertTrue(found.contains("第三章 雨夜"), found)
    }
}
