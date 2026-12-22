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

    private func read() {
        app.buttons["更多"].firstMatch.tap()
        app.buttons["閱讀"].tap()
    }

    private func back() {
        app.navigationBars.buttons.element(boundBy: 0).tap()
        settle()
    }

    /// Starts a note from the "+" button and goes on with it on the whole screen.
    private func newNote() {
        app.buttons["新增"].firstMatch.tap()
        XCTAssertTrue(app.buttons["新筆記"].waitForExistence(timeout: 10))
        app.buttons["新筆記"].tap()
        app.buttons["展開"].tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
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

    func testSettingsInTheDark() {
        launch("--theme", "night")
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        capture("20-list-dark")
        app.buttons["小說"].firstMatch.tap()
        settle()
        capture("20-folder-dark")
        back()
        app.buttons["日曆"].tap()
        XCTAssertTrue(app.buttons["寫今天的日記"].waitForExistence(timeout: 5))
        settle()
        capture("20-calendar-dark")
        app.buttons["待辦"].firstMatch.tap()
        XCTAssertTrue(app.buttons["交英文作業"].waitForExistence(timeout: 5))
        settle()
        capture("20-tasks-dark")
        app.buttons["新增"].firstMatch.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        capture("20-panel-dark")
        at(0.2).tap()
        settle()
        app.buttons["主頁"].firstMatch.tap()
        settle()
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
        settle()
        app.buttons["更多"].firstMatch.tap()
        app.buttons["最近刪除"].tap()
        settle()
        capture("24-trash-empty")
    }

    func testChoosingBetweenTwoVersions() {
        launch("--versions")
        XCTAssertTrue(app.buttons["會議"].waitForExistence(timeout: 20))
        openNote("會議")
        capture("60-two-versions")
        app.buttons["選擇"].tap()
        XCTAssertTrue(app.buttons["保留這個版本"].waitForExistence(timeout: 5))
        app.buttons["另一個版本"].tap()
        settle()
        capture("61-other-version")
        app.buttons["保留這個版本"].tap()
        settle()
        XCTAssertFalse(app.buttons["選擇"].exists)
        XCTAssertTrue((app.textViews["editor"].value as? String ?? "").contains("星期五"))
        capture("62-version-kept")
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

    /// Changes the open note without knowing where its text is on screen.
    private func replace(_ old: String, with new: String) {
        app.buttons["更多"].firstMatch.tap()
        app.buttons["尋找與取代"].tap()
        settle()
        app.typeText(old)
        XCTAssertTrue(app.staticTexts["1/1"].waitForExistence(timeout: 5))
        let field = app.textFields["find.replaceField"]
        field.tap()
        settle()
        field.typeText(new)
        app.buttons["find.replaceButton"].tap()
        settle()
        app.buttons["find.doneButton"].tap()
        settle()
    }

    private func openHistory() {
        app.buttons["更多"].firstMatch.tap()
        app.buttons["版本紀錄"].tap()
        XCTAssertTrue(app.navigationBars["版本紀錄"].waitForExistence(timeout: 5))
        settle()
    }

    private func versions() -> XCUIElementQuery {
        app.collectionViews.firstMatch.buttons.matching(NSPredicate(format: "label CONTAINS ':'"))
    }

    /// Without a server the phone has the versions, also the text from before the first change.
    func testHistoryOnThePhone() {
        launch("--gestures", "--theme", "night")
        openNote("格式總覽")
        let editor = app.textViews["editor"]
        let old = editor.value as? String ?? ""
        replace("第一段", with: "開頭")
        let new = editor.value as? String ?? ""
        XCTAssertTrue(new.contains("開頭"))

        openHistory()
        capture("65-history")
        XCTAssertEqual(versions().count, 2)
        XCTAssertTrue(versions().element(boundBy: 0).label.contains("目前版本"))
        versions().element(boundBy: 1).tap()
        XCTAssertTrue(app.staticTexts["第一段"].waitForExistence(timeout: 5))
        capture("66-earlier-version")
        app.buttons["還原這個版本"].tap()
        XCTAssertTrue(app.staticTexts["已還原"].waitForExistence(timeout: 5))
        XCTAssertEqual(editor.value as? String, old)
        capture("67-restored")
        openHistory()
        XCTAssertEqual(versions().count, 3)
        app.buttons["完成"].tap()
        settle()
        app.buttons["復原"].firstMatch.tap()
        settle()
        XCTAssertEqual(editor.value as? String, new)
    }

    func testProperties() {
        launch("--properties")
        openNote("雨夜")
        let editor = app.textViews["editor"]
        let old = editor.value as? String ?? ""
        app.buttons["更多"].firstMatch.tap()
        app.buttons["屬性"].tap()
        XCTAssertTrue(app.switches["done"].waitForExistence(timeout: 5))
        app.navigationBars["屬性"].swipeUp()
        settle()
        capture("68-properties")
        app.switches["done"].switches.firstMatch.tap()
        let title = app.textFields["title"]
        title.coordinate(withNormalizedOffset: CGVector(dx: 0.99, dy: 0.5)).tap()
        title.typeText(" 2")
        settle()
        app.staticTexts["tags"].tap()
        app.buttons["新增項目"].tap()
        app.typeText("cat")
        settle()
        capture("68-property-list")
        back()
        app.buttons["新增屬性"].tap()
        app.buttons["數字"].tap()
        XCTAssertTrue(app.alerts.textFields.firstMatch.waitForExistence(timeout: 5))
        app.typeText("words")
        app.alerts.buttons["新增"].tap()
        let words = app.textFields["words"]
        XCTAssertTrue(words.waitForExistence(timeout: 5))
        words.tap()
        words.typeText("x")
        app.buttons["完成"].firstMatch.tap()
        XCTAssertTrue(app.alerts["這個值不符合「數字」"].waitForExistence(timeout: 5))
        app.alerts.buttons["好"].tap()
        app.buttons["完成"].firstMatch.tap()
        settle()
        let new = old.replacingOccurrences(of: "title: 雨夜 #", with: "title: \"雨夜 2\" #")
            .replacingOccurrences(of: "  - 草稿\n", with: "  - 草稿\n  - cat\n")
            .replacingOccurrences(of: "done: false", with: "done: true")
            .replacingOccurrences(of: "[1, 2]}\n", with: "[1, 2]}\n\"words\": 0\n")
        XCTAssertEqual(editor.value as? String, new)
        read()
        settle()
        capture("69-properties-while-reading")
        launch("--properties", "--theme", "night")
        openNote("雨夜")
        read()
        settle()
        capture("69-properties-while-reading-night")
        app.buttons.matching(NSPredicate(format: "label CONTAINS 'title'")).firstMatch.tap()
        XCTAssertTrue(app.navigationBars["屬性"].waitForExistence(timeout: 5))
        settle()
        capture("69-properties-night")
        app.navigationBars["屬性"].swipeUp()
        app.switches["done"].switches.firstMatch.tap()
        app.buttons["完成"].firstMatch.tap()
        settle()
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'title' AND label CONTAINS '是'")).firstMatch.exists)
        XCTAssertFalse(app.staticTexts.matching(NSPredicate(format: "label CONTAINS '來自桌面'")).firstMatch.exists)
    }

    func testSharing() {
        launch("--properties", "--theme", "night")
        openNote("雨夜")
        for (format, file) in [("PDF", "雨夜.pdf"), ("圖片", "雨夜.png"), ("HTML", "雨夜.html"), ("Markdown", "雨夜.md")] {
            app.buttons["分享"].tap()
            XCTAssertTrue(app.buttons[format].waitForExistence(timeout: 5))
            if format == "PDF" {
                settle()
                capture("70-share-menu")
            }
            app.buttons[format].tap()
            let sheet = app.otherElements["ActivityListView"]
            XCTAssertTrue(sheet.waitForExistence(timeout: 20), file)
            settle()
            capture("70-share-\(format == "圖片" ? "image" : format.lowercased())")
            app.swipeDown(velocity: .fast)
            if sheet.exists { app.buttons["header.closeButton"].firstMatch.tap() }
            XCTAssertTrue(sheet.waitForNonExistence(timeout: 5), file)
        }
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

    private func at(_ y: CGFloat, x: CGFloat = 0.3) -> XCUICoordinate {
        app.coordinate(withNormalizedOffset: CGVector(dx: x, dy: y))
    }

    private func chooseBlocks() {
        app.buttons["更多"].firstMatch.tap()
        app.buttons["選取區塊"].tap()
        settle()
    }

    /// Where blocks of the note are on screen; their marks tell while blocks are being chosen.
    private func places(of blocks: String...) -> [XCUICoordinate] {
        chooseBlocks()
        let places = blocks.map { block in
            app.coordinate(withNormalizedOffset: .zero)
                .withOffset(CGVector(dx: 60, dy: app.buttons[block].frame.midY))
        }
        app.buttons["完成"].tap()
        settle()
        return places
    }

    func testBlocks() {
        launch("--gestures")
        openNote("格式總覽")
        let start = places(of: "第一段", "第二段")

        // Hold and drag one block below the other.
        start[0].press(
            forDuration: 0.6, thenDragTo: start[1].withOffset(CGVector(dx: 60, dy: 34)),
            withVelocity: 120, thenHoldForDuration: 0.6)
        settle()
        capture("61-dropped")
        XCTAssertFalse(app.keyboards.firstMatch.exists)
        let next = places(of: "第二段", "第一段")
        XCTAssertLessThan(next[0].screenPoint.y, next[1].screenPoint.y)

        // Swipe to choose, tap the next one, and look at what can be done with both.
        next[0].press(forDuration: 0.05, thenDragTo: next[0].withOffset(CGVector(dx: 150, dy: 0)))
        XCTAssertTrue(app.staticTexts["已選 1 項"].waitForExistence(timeout: 3))
        next[1].tap()
        XCTAssertTrue(app.staticTexts["已選 2 項"].waitForExistence(timeout: 3))
        settle()
        capture("62-chosen")
        app.buttons["格式"].tap()
        settle()
        app.buttons["標題 2"].tap()
        settle()
        capture("63-formatted")
        app.buttons["關閉格式"].tap()
        settle()

        // Both travel together, to the top of the note.
        next[0].press(forDuration: 0.6, thenDragTo: at(0.19, x: 0.6), withVelocity: 160, thenHoldForDuration: 0.5)
        settle()
        capture("64-both-moved")
        let last = places(of: "第二段", "格式總覽")
        XCTAssertLessThan(last[0].screenPoint.y, last[1].screenPoint.y)

        chooseBlocks()
        app.buttons["全選"].tap()
        app.buttons["刪除"].firstMatch.tap()
        XCTAssertTrue(app.buttons["復原"].firstMatch.waitForExistence(timeout: 3))
        settle()
        capture("65-all-deleted")
    }

    /// A drag is over too soon for a screenshot after it, so one is taken while it goes on.
    func testDragInTheAir() {
        launch("--gestures")
        openNote("格式總覽")
        chooseBlocks()
        let first = app.buttons["第一段"]
        first.tap()
        app.buttons["第二段"].tap()
        let y = first.frame.midY
        let start = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 80, dy: y))
        DispatchQueue.global().asyncAfter(deadline: .now() + 3.5) {
            let image = XCUIScreen.main.screenshot()
            DispatchQueue.main.async {
                let shot = XCTAttachment(screenshot: image)
                shot.name = "66-in-the-air"
                shot.lifetime = .keepAlways
                self.add(shot)
            }
        }
        start.press(
            forDuration: 0.6, thenDragTo: start.withOffset(CGVector(dx: 110, dy: 150)),
            withVelocity: 200, thenHoldForDuration: 5)
        settle()
    }

    func testBlocksBecomeNotesAndGoToOthers() {
        launch("--gestures")
        openNote("格式總覽")
        chooseBlocks()
        app.buttons["第一段"].tap()
        settle()
        capture("80-selection-bar")
        app.buttons["變成筆記"].tap()
        XCTAssertTrue(app.buttons["復原"].firstMatch.waitForExistence(timeout: 3))
        settle()
        capture("81-page-card")

        chooseBlocks()
        app.buttons["第二段"].tap()
        app.buttons["移到筆記"].tap()
        settle()
        capture("82-note-picker")
        app.swipeUp()
        settle()
        app.buttons["讀書計畫"].firstMatch.tap()
        settle()
        back()
        XCTAssertTrue(app.buttons["第一段"].waitForExistence(timeout: 5))
        openNote("讀書計畫")
        capture("83-sent")
        XCTAssertTrue((app.textViews["editor"].value as? String)?.hasSuffix("第二段\n") == true)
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
        app.buttons["讀書計畫"].firstMatch.tap()
        settle()
        capture("86-linked")
        app.buttons["收起鍵盤"].tap()
        settle()
        capture("87-link-card")
        XCTAssertEqual(app.textViews["editor"].value as? String, "# Plan\n\n- [ ] cat food\n\n[[讀書計畫]]")
    }

    func testTodayAndTheCalendar() throws {
        launch()
        app.buttons["日曆"].tap()
        XCTAssertTrue(app.buttons["寫今天的日記"].waitForExistence(timeout: 20))
        settle()
        capture("90-calendar")
        // It begins with this month; what was before is further up, and every day to come further down.
        XCTAssertFalse(app.buttons["11月2日 星期一"].isHittable)
        let today = app.buttons["寫今天的日記"].frame
        let names = DateFormatter()
        names.locale = Locale(identifier: "zh_Hant_TW")
        names.dateFormat = "M月d日 EEEE"
        app.swipeUp()
        settle()
        capture("90-calendar-ahead")
        XCTAssertTrue(app.buttons[names.string(from: .now.addingTimeInterval(2 * 86_400))].isHittable)
        app.buttons["日曆"].tap()
        settle()
        XCTAssertEqual(app.buttons["寫今天的日記"].frame.minY, today.minY, accuracy: 2)
        app.buttons["寫今天的日記"].tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        settle()
        capture("91-today")
        // The tasks stand above the diary, but are not part of it.
        XCTAssertTrue(app.buttons["還圖書館的書"].exists)
        XCTAssertEqual((app.textViews["editor"].value as? String)?.contains("還圖書館"), false)
        app.buttons["未完成"].firstMatch.tap()
        XCTAssertTrue(app.buttons["已完成"].waitForExistence(timeout: 3))
        XCTAssertFalse(app.keyboards.firstMatch.exists)
        app.buttons["新增待辦"].tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText("pack the bag")
        settle()
        capture("92-task-for-today")
        app.buttons["加入"].tap()
        XCTAssertTrue(app.buttons["pack the bag"].waitForExistence(timeout: 5))
        settle()
        capture("93-ticked-and-added")
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.6)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        capture("94-writing-today")
        app.buttons["收起鍵盤"].tap()
        settle()

        // The other days take the place of this one.
        let isLateInTheWeek = Calendar.current.component(.weekday, from: .now) > 5
        let other = Date.now.addingTimeInterval(isLateInTheWeek ? -2 * 86_400 : 2 * 86_400)
        let day = names.string(from: other)
        app.buttons[day].firstMatch.tap()
        settle()
        XCTAssertTrue(app.staticTexts[day].exists)
        XCTAssertEqual(app.textViews["editor"].value as? String, "")
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.6)).tap()
        app.typeText("a walk")
        settle()
        capture("95-writing-a-day")
        app.buttons["收起鍵盤"].tap()
        settle()
        back()
        capture("96-calendar-after")
    }

    func testTasks() throws {
        launch()
        app.buttons["待辦"].firstMatch.tap()
        XCTAssertTrue(app.buttons["交英文作業"].waitForExistence(timeout: 20))
        settle()
        capture("100-tasks")
        let open = app.buttons.matching(NSPredicate(format: "label == '未完成'"))
        let count = open.count
        open.element(boundBy: 0).tap()
        settle()
        XCTAssertEqual(open.count, count - 1)
        app.buttons["學校"].tap()
        settle()
        capture("101-one-tag")
        XCTAssertFalse(app.buttons["整理桌面"].exists)
        app.buttons["全部"].tap()

        // Return goes on with the next task.
        app.buttons["新增"].tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText("water the plants #home\nread\n")
        XCTAssertTrue(app.buttons["加入"].exists)
        app.typeText("call back")
        app.buttons["日期"].tap()
        settle()
        capture("102-dates")
        app.buttons["明天"].tap()
        settle()
        capture("103-dated")
        app.buttons["加入"].tap()
        settle()
        capture("104-added")
        for task in ["water the plants", "read", "call back"] {
            XCTAssertTrue(app.buttons[task].waitForExistence(timeout: 5), task)
        }

        app.buttons["read"].tap()
        XCTAssertTrue(app.buttons["完成"].waitForExistence(timeout: 5))
        app.typeText(" a book")
        settle()
        capture("105-changing")
        app.buttons["標籤"].tap()
        app.buttons["學校"].firstMatch.tap()
        settle()
        capture("106-tagging")
        app.buttons["完成"].tap()
        XCTAssertTrue(app.buttons["read a book"].waitForExistence(timeout: 5))
    }

    func testQuickThought() {
        launch()
        app.buttons["新增"].tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
        app.typeText("a good idea")
        settle()
        capture("110-thought")
        app.buttons["新筆記"].tap()
        settle()
        capture("111-as-a-note")
        app.buttons["隨手記"].tap()
        app.buttons["加入"].tap()
        XCTAssertTrue(app.buttons["復原"].waitForExistence(timeout: 3))
        settle()
        capture("112-sent")
        XCTAssertTrue(app.buttons["格式總覽"].exists)

        // It is on the page of today, next to the diary.
        app.buttons["日曆"].tap()
        XCTAssertTrue(app.buttons["今天的隨手記"].waitForExistence(timeout: 5))
        settle()
        capture("113-calendar")
        app.buttons["寫今天的日記"].tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        settle()
        XCTAssertEqual((app.textViews["editor"].value as? String)?.contains("a good idea"), false)
        app.buttons["隨手記"].firstMatch.tap()
        let thought = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'a good idea'")).firstMatch
        XCTAssertTrue(thought.waitForExistence(timeout: 5))
        settle()
        capture("114-thoughts")
        app.buttons["新增"].firstMatch.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText("another one")
        app.buttons["加入"].tap()
        XCTAssertTrue(
            app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'another one'")).firstMatch
                .waitForExistence(timeout: 5))
        settle()
        thought.tap()
        XCTAssertTrue(app.buttons["完成"].waitForExistence(timeout: 5))
        app.typeText(" indeed")
        settle()
        capture("115-changing")
        app.buttons["完成"].tap()
        let changed = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'a good idea indeed'")).firstMatch
        XCTAssertTrue(changed.waitForExistence(timeout: 5))
        settle()
        changed.press(forDuration: 1)
        settle()
        capture("116-thought-menu")
        app.buttons["放進日記"].tap()
        settle()
        XCTAssertFalse(changed.exists)
        app.buttons["日記"].firstMatch.tap()
        settle()
        capture("117-in-the-diary")
        XCTAssertEqual((app.textViews["editor"].value as? String)?.hasSuffix("a good idea indeed\n"), true)
    }

    func testPage() { page() }

    func testPageInTheDark() { page("--theme", "night") }

    private func page(_ theme: String...) {
        let suffix = theme.isEmpty ? "" : "-dark"
        app.launchArguments = ["--demo", "--page", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + theme
        app.launch()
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

    func testEmbeddedNotes() { embeddedNotes() }

    func testEmbeddedNotesInTheDark() { embeddedNotes("--theme", "night") }

    private func embeddedNotes(_ theme: String...) {
        let suffix = theme.isEmpty ? "" : "-dark"
        app.launchArguments =
            ["--demo", "--embeds", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + theme
        app.launch()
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

    /// The icon on the home screen leads straight to the keyboard.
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

    func testIconOfTheApp() {
        launch()
        XCTAssertTrue(app.buttons["新增"].waitForExistence(timeout: 20))
        for isRunning in [true, false] {
            if isRunning { XCUIDevice.shared.press(.home) } else { app.terminate() }
            let home = XCUIApplication(bundleIdentifier: "com.apple.springboard")
            let icon = home.icons["Plinth"].firstMatch
            XCTAssertTrue(icon.waitForExistence(timeout: 10))
            settle()
            if !icon.isHittable { home.swipeLeft() }
            icon.press(forDuration: 1.2)
            XCTAssertTrue(home.buttons["新增待辦"].waitForExistence(timeout: 5))
            settle()
            capture("120-icon")
            home.buttons["新增待辦"].tap()
            XCTAssertTrue(app.buttons["加入"].waitForExistence(timeout: 20))
            XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
            settle()
            capture(isRunning ? "121-from-the-icon" : "122-started-from-the-icon")
        }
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
        let item = editor.coordinate(withNormalizedOffset: .zero).withOffset(
            CGVector(dx: 150, dy: 277 - editor.frame.minY))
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
        XCTAssertTrue(app.otherElements["QLPreviewControllerView"].waitForExistence(timeout: 10))
        settle()
        capture("59-picture")
        // The buttons go away by themselves, a tap brings them back.
        let close = app.buttons["關閉"].firstMatch
        if !close.isHittable { at(0.5).tap() }
        XCTAssertTrue(close.waitForExistence(timeout: 5))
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

    /// What is on screen is still there after the app was in the background.
    func testComingBack() {
        launch()
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        settle()
        leaveAndReturn()
        capture("160-list-again")
        openNote("會議記錄")
        leaveAndReturn()
        capture("161-note-again")
        XCTAssertTrue(app.buttons["分享"].isHittable)
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.4)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        capture("162-writing")
        leaveAndReturn()
        capture("163-writing-again")
        XCTAssertTrue(app.keyboards.firstMatch.exists)
        XCTAssertTrue(app.buttons["收起鍵盤"].isHittable)
        app.typeText("still here")
        app.buttons["收起鍵盤"].tap()
        settle()
        XCTAssertTrue(app.buttons["復原"].isHittable)
        back()

        app.buttons["日曆"].tap()
        app.buttons["寫今天的日記"].tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        settle()
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.6)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        leaveAndReturn()
        capture("164-day-again")
        XCTAssertTrue(app.buttons["還圖書館的書"].exists)
        XCTAssertTrue(app.buttons["收起鍵盤"].isHittable)
        app.buttons["格式"].tap()
        settle()
        leaveAndReturn()
        capture("165-format-again")
        XCTAssertTrue(app.buttons["關閉格式"].isHittable)
        app.buttons["關閉格式"].tap()
        app.typeText("a walk")

        // The system may end the app while it is in the background.
        XCUIDevice.shared.press(.home)
        Thread.sleep(forTimeInterval: 2.5)
        app.terminate()
        app.launchArguments.removeAll { $0 == "--demo" }
        app.launch()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 10))
        settle()
        capture("166-started-again")
        XCTAssertEqual((app.textViews["editor"].value as? String)?.contains("a walk"), true)
        back()
        XCTAssertTrue(app.buttons["寫今天的日記"].waitForExistence(timeout: 5))
    }

    private func leaveAndReturn() {
        XCUIDevice.shared.press(.home)
        Thread.sleep(forTimeInterval: 2.5)
        app.activate()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 10))
        Thread.sleep(forTimeInterval: 1.5)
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
            XCTAssertTrue(app.buttons["主頁"].waitForExistence(timeout: 5))
            settle()
            XCTAssertFalse(app.buttons["收起鍵盤"].exists)
            XCTAssertEqual(app.buttons.matching(identifier: "新增").count, 1)
        }
        capture("140-no-bars-left")
    }

    /// Another font is in use at once, also in notes that are open.
    func testFonts() {
        launch()
        XCTAssertTrue(app.buttons["格式總覽"].firstMatch.waitForExistence(timeout: 20))
        app.buttons["更多"].firstMatch.tap()
        app.buttons["設定"].tap()
        settle()
        capture("150-settings")
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH '字體'")).firstMatch.tap()
        XCTAssertTrue(app.buttons["系統字體"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["加入字體檔"].exists)
        settle()
        capture("151-fonts")
        let search = app.searchFields.firstMatch
        search.tap()
        search.typeText("Chalkduster")
        app.buttons["Chalkduster"].tap()
        settle()
        capture("152-found")
        XCTAssertTrue(app.buttons["Chalkduster"].isSelected)
        app.terminate()

        launch("--typeface", "Chalkduster")
        openNote("格式總覽")
        capture("153-editor")
        read()
        settle()
        capture("154-reading")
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
        // The examples stay on the phone until they are changed.
        XCTAssertFalse(found.contains("第三章 雨夜"), found)

        // The versions that the server keeps can be read and brought back.
        openNote("來自代理")
        let editor = app.textViews["editor"]
        replace("哈囉", with: "再見")
        for _ in 0..<20 {
            if try await agent("read_note", ["path": "來自代理.md"]).contains("再見") { break }
            try await Task.sleep(for: .seconds(1))
        }
        openHistory()
        XCTAssertTrue(versions().element(boundBy: 1).waitForExistence(timeout: 10))
        capture("42-history-from-the-server")
        XCTAssertEqual(versions().count, 2)
        XCTAssertFalse(app.staticTexts["只在這支手機"].exists)
        versions().element(boundBy: 1).tap()
        XCTAssertTrue(app.staticTexts["哈囉"].waitForExistence(timeout: 10))
        app.buttons["還原這個版本"].tap()
        settle()
        XCTAssertTrue((editor.value as? String ?? "").contains("哈囉"))
    }
}
