import XCTest

/// Reading, writing and changing one note.
final class NoteTests: FlowTestCase {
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
        read()
        settle()
        capture("04-reading")
        app.swipeUp()
        settle()
        capture("05-reading-end")
        app.buttons["編輯"].tap()
        app.buttons["更多"].firstMatch.tap()
        settle()
        capture("06-menu")
        // A wide window has a button of its own for it.
        if app.navigationBars.buttons["大綱"].exists { at(0.9).tap() }
        app.buttons["大綱"].tap()
        settle()
        capture("07-outline")
        app.buttons["清單"].tap()
        settle()
        back()

        newNote()
        app.typeText("Night rain\nIt rained all week.\n- cat litter\nnew book\n\nThe end")
        settle()
        capture("08-writing")
        app.buttons["格式"].tap()
        XCTAssertTrue(app.buttons["標題 2"].waitForExistence(timeout: 5))
        settle()
        capture("09-format-panel")
        app.buttons["標題 2"].tap()
        settle()
        capture("09-heading")
        app.buttons["關閉格式"].tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        XCTAssertEqual((app.textViews["editor"].value as? String)?.hasSuffix("## The end"), true)
        app.typeText(" ")
        app.buttons["文字樣式"].tap()
        settle()
        capture("09-styles")
        app.buttons["粗體"].tap()
        app.typeText("bold")
        settle()
        capture("09-bold")
        app.buttons["收起鍵盤"].tap()
        settle()
        capture("10-written")
        back()
        XCTAssertTrue(app.buttons["Night rain"].waitForExistence(timeout: 5))

        // In the list: a card that can be dragged keeps the test waiting for its lift to end.
        app.buttons["更多"].firstMatch.tap()
        app.buttons["列表"].tap()
        settle()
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

        app.buttons["搜尋"].tap()
        let search = app.textFields["搜尋"]
        XCTAssertTrue(search.waitForExistence(timeout: 5))
        // It is ready to be typed in without another tap.
        let isReady = app.keyboards.firstMatch.waitForExistence(timeout: 5)
        capture("13-search-empty")
        XCTAssertTrue(isReady)
        search.typeText("黑貓")
        settle()
        capture("13-search")
    }

    func testFindingAndReplacing() {
        launch("--gestures")
        openNote("格式總覽")
        let editor = app.textViews["editor"]
        app.buttons["更多"].firstMatch.tap()
        app.buttons["尋找與取代"].tap()
        settle()
        capture("55-find")
        app.typeText("段")
        XCTAssertTrue(app.staticTexts["1/3"].waitForExistence(timeout: 5))
        capture("56-found")
        XCTAssertFalse(app.buttons["新增"].exists, "the bar at the bottom would cover the text")
        let replacement = app.textFields["find.replaceField"]
        replacement.tap()
        replacement.typeText("部分")
        app.buttons["find.replaceButton"].tap()
        XCTAssertTrue(app.staticTexts["1/2"].waitForExistence(timeout: 5))
        XCTAssertTrue((editor.value as? String ?? "").contains("第一部分\n\n第二段"))
        app.buttons["find.replaceButton"].press(forDuration: 1)
        settle()
        capture("57-replace-all")
        app.buttons["全部取代"].tap()
        settle()
        capture("58-replaced")
        let text = editor.value as? String ?? ""
        XCTAssertTrue(text.contains("第一部分\n\n第二部分") && text.contains("按住一部分就能拖曳"), text)
        app.buttons["find.doneButton"].tap()
        settle()
        // Taken back in one step, and brought back.
        app.buttons["復原"].tap()
        settle()
        XCTAssertTrue((editor.value as? String ?? "").contains("第一部分\n\n第二段"))
        XCTAssertTrue((editor.value as? String ?? "").contains("按住一段就能拖曳"))
        app.buttons["重做"].tap()
        settle()
        back()
        openNote("格式總覽")
        XCTAssertEqual(editor.value as? String, text)
    }

    func testListsAtTheCaret() {
        launch()
        newNote()
        app.typeText("Plan\n/")
        XCTAssertTrue(app.buttons["表格"].waitForExistence(timeout: 3) || app.buttons["標題 1"].exists)
        settle()
        capture("84-slash")
        app.typeText("todo")
        settle()
        // The bar above the keyboard has a button with this name too.
        app.otherElements["suggestions"].buttons["待辦"].tap()
        app.typeText("cat food\n\n[[")
        settle()
        capture("85-links")
        // The list may be too short to show all of them.
        app.typeText("讀")
        app.otherElements["suggestions"].buttons["讀書計畫"].firstMatch.tap()
        settle()
        capture("86-linked")
        app.buttons["收起鍵盤"].tap()
        settle()
        capture("87-link-card")
        XCTAssertEqual(app.textViews["editor"].value as? String, "# Plan\n\n- [ ] cat food\n\n[[讀書計畫]]")
    }

    func testWritingALinkAndAList() {
        launch()
        newNote()
        app.typeText("Trip\nhttps://example.com/\n- one\ntwo")
        settle()
        capture("130-link-and-list")
        XCTAssertTrue(app.buttons["縮排"].exists)
        let editor = app.textViews["editor"]
        XCTAssertEqual(editor.value as? String, "# Trip\n\nhttps://example.com/\n\n- one\n- two")
        app.buttons["縮排"].tap()
        settle()
        XCTAssertEqual(editor.value as? String, "# Trip\n\nhttps://example.com/\n\n- one\n  - two")
        capture("131-indented")

        // While writing, swiping an item does the same, in both directions.
        // The handle stands beside the item with the caret, wherever the screen has that.
        let item = editor.coordinate(withNormalizedOffset: .zero).withOffset(
            CGVector(dx: pageEdge - editor.frame.minX + 150, dy: app.buttons["區塊"].firstMatch.frame.midY - editor.frame.minY))
        item.press(forDuration: 0.05, thenDragTo: item.withOffset(CGVector(dx: -90, dy: 0)))
        settle()
        XCTAssertEqual(editor.value as? String, "# Trip\n\nhttps://example.com/\n\n- one\n- two")
        item.press(forDuration: 0.05, thenDragTo: item.withOffset(CGVector(dx: 90, dy: 0)))
        settle()
        XCTAssertEqual(editor.value as? String, "# Trip\n\nhttps://example.com/\n\n- one\n  - two")
        XCTAssertTrue(app.keyboards.firstMatch.exists)
    }

    func testPictureMenu() {
        launch("--gestures")
        openNote("格式總覽")
        // A tap shows it on the whole screen, its menu is there while writing.
        app.buttons["圖片"].firstMatch.tap()
        // Not later than the screen that it is on.
        XCTAssertTrue(app.images["picture"].waitForExistence(timeout: 2))
        settle()
        capture("59-picture")
        // A tap leaves nothing but the picture, another one brings the buttons back.
        let close = app.buttons["關閉"].firstMatch
        at(0.5).tap()
        settle()
        XCTAssertFalse(close.exists && close.isHittable)
        at(0.5).tap()
        settle()
        XCTAssertTrue(close.isHittable)
        close.tap()
        XCTAssertTrue(app.buttons["圖片"].waitForExistence(timeout: 5))
        settle()
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.7)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        app.buttons["圖片"].firstMatch.tap()
        let remove = app.menuItems["刪除圖片"].firstMatch
        XCTAssertTrue(remove.waitForExistence(timeout: 5))
        capture("60-picture-menu")
        remove.tap()
        settle()
        XCTAssertFalse(app.buttons["圖片"].exists)
        app.buttons["完成"].firstMatch.tap()
        settle()
        // Pulling down scrolls, it does not close the note.
        at(0.3).press(forDuration: 0, thenDragTo: at(0.8))
        settle()
        XCTAssertTrue(app.buttons["分享"].exists)
    }

    /// The bars of a note leave together with it.
    func testBarsDoNotStayBehind() {
        launch()
        XCTAssertTrue(app.buttons["會議記錄"].firstMatch.waitForExistence(timeout: 20))
        for _ in 0..<4 {
            openNote("格式總覽")
            app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.4)).tap()
            XCTAssertTrue(app.buttons["收起鍵盤"].waitForExistence(timeout: 5))
            back()
            XCTAssertTrue(app.buttons["日曆"].firstMatch.waitForExistence(timeout: 5))
            settle()
            XCTAssertFalse(app.buttons["收起鍵盤"].exists)
            XCTAssertFalse(app.buttons["新增"].exists)
        }
        capture("140-no-bars-left")
    }

    func testEmbeddedNotes() { embeddedNotes() }

    func testEmbeddedNotesInTheDark() { embeddedNotes("--theme", "night") }

    private func embeddedNotes(_ theme: String...) {
        let suffix = theme.isEmpty ? "" : "-dark"
        app.launchArguments =
            ["--demo", "--embeds", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + theme
        app.launch()
        go(to: "筆記")
        XCTAssertTrue(app.buttons["首頁"].firstMatch.waitForExistence(timeout: 20))
        openNote("首頁")
        capture("190-embeds" + suffix)
        read()
        settle()
        capture("191-embeds-reading" + suffix)

        XCTAssertEqual(app.buttons["還沒寫的"].value as? String, "找不到這則筆記")
        app.buttons["還沒寫的"].tap()
        XCTAssertTrue(app.staticTexts["找不到「還沒寫的」"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.buttons["靈感"].value as? String, "有 2 則同名筆記")
        app.buttons["靈感"].tap()
        XCTAssertTrue(app.staticTexts["選擇筆記"].waitForExistence(timeout: 5))
        settle()
        capture("192-same-name" + suffix)
        app.buttons["取消"].firstMatch.tap()
        settle()
        app.buttons["會議紀錄"].firstMatch.tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        settle()
        XCTAssertEqual((app.textViews["editor"].value as? String)?.contains("結論"), true)
        capture("193-opened" + suffix)
    }

    func testPage() { page() }

    func testPageInTheDark() { page("--theme", "night") }

    private func page(_ theme: String...) {
        let suffix = theme.isEmpty ? "" : "-dark"
        app.launchArguments = ["--demo", "--page", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + theme
        app.launch()
        go(to: "筆記")
        let card = app.buttons["旅行計畫"].firstMatch
        XCTAssertTrue(card.waitForExistence(timeout: 20))
        for _ in 0..<4 where !card.isHittable { app.swipeUp() }
        settle()
        capture("200-page-card" + suffix)
        card.tap()
        XCTAssertTrue(app.staticTexts["旅行計畫"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["原始碼"].waitForExistence(timeout: 5))
        settle()
        capture("201-page" + suffix)
        XCTAssertFalse(app.alerts.firstMatch.exists)
        XCTAssertEqual(app.webViews.count, 0)
        XCTAssertFalse(app.staticTexts["script ran"].exists)

        app.buttons["原始碼"].tap()
        let source = app.textViews["source"]
        XCTAssertTrue(source.waitForExistence(timeout: 5))
        XCTAssertEqual((source.value as? String)?.contains("document.write"), true)
        settle()
        capture("202-source" + suffix)
        app.buttons["預覽"].tap()
        XCTAssertTrue(app.buttons["原始碼"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.textViews["source"].exists)
    }
}
