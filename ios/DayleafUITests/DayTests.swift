import XCTest

/// Today, the calendar, tasks and thoughts.
final class DayTests: FlowTestCase {
    private var diary: String { app.textViews["editor"].firstMatch.value as? String ?? "" }
    private var entry: XCUIElement { app.textFields["entry"].firstMatch }
    private var week: XCUIElement { part("week") }

    /// A day of this week as it is called on screen, not too close to today.
    private var otherDay: String {
        let names = DateFormatter()
        names.locale = Locale(identifier: "zh_Hant_TW")
        names.dateFormat = "M月d日 EEEE"
        let isLateInTheWeek = Calendar.current.component(.weekday, from: .now) > 5
        return names.string(from: .now.addingTimeInterval(isLateInTheWeek ? -2 * 86_400 : 2 * 86_400))
    }

    private func thought(_ text: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", text)).firstMatch
    }

    private func write(_ text: String) {
        entry.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.typeText(text)
        settle()
    }

    func testToday() throws {
        launch(place: "今天")
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        capture("90-today")
        // The tasks stand below the diary, but are not part of it.
        XCTAssertTrue(app.buttons["還圖書館的書"].exists)
        XCTAssertFalse(diary.contains("還圖書館"))
        app.buttons["未完成"].firstMatch.tap()
        XCTAssertTrue(app.buttons["已完成"].waitForExistence(timeout: 3))
        XCTAssertFalse(app.keyboards.firstMatch.exists)
        XCTAssertTrue(app.buttons["還圖書館的書"].exists, "it stays where it is")
        // Its menu opens here as it does in the list of tasks.
        app.buttons["交英文作業"].press(forDuration: 1)
        XCTAssertTrue(app.buttons["打開筆記"].waitForExistence(timeout: 5))
        capture("91-task-menu")
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.05)).tap()
        settle()

        write("pack the bag")
        capture("92-task-for-today")
        app.buttons["加入"].tap()
        XCTAssertTrue(app.buttons["pack the bag"].waitForExistence(timeout: 5))
        // It says which day it understood, and where the task went.
        write("call back 明天")
        XCTAssertEqual(app.staticTexts["entryDay"].label, "明天")
        capture("93-another-day")
        app.typeText("\n")
        XCTAssertTrue(app.staticTexts["已加到明天"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["call back"].exists)
        // Return in the empty line puts the keyboard away.
        app.typeText("\n")
        settle()
        XCTAssertFalse(app.keyboards.firstMatch.exists)

        tapDiary()
        capture("94-writing-today")
        XCTAssertFalse(entry.exists)
        hideKeyboard()

        // The other days take the place of this one.
        week.buttons[otherDay].tap()
        settle()
        XCTAssertEqual(app.buttons["day"].label, otherDay)
        XCTAssertEqual(diary, "")
        tapDiary()
        app.typeText("a walk")
        settle()
        capture("95-writing-a-day")
        hideKeyboard()
        app.buttons["回到今天"].tap()
        settle()
        XCTAssertNotEqual(app.buttons["day"].label, otherDay)
        XCTAssertFalse(diary.contains("a walk"))
        app.buttons["day"].tap()
        settle()
        capture("96-day-picker")
    }

    func testCalendar() throws {
        launch(place: "今天")
        week.buttons[otherDay].tap()
        settle()
        tapDiary()
        app.typeText("a walk")
        hideKeyboard()
        go(to: "日曆")
        let month = part("month")
        XCTAssertTrue(month.waitForExistence(timeout: 5))
        capture("97-calendar")
        let days = month.buttons.matching(NSPredicate(format: "label == %@", otherDay))
        let day = try XCTUnwrap(days.allElementsBoundByIndex.first(where: \.isHittable))
        XCTAssertEqual((day.value as? String)?.contains("寫過"), true)
        day.tap()
        settle()
        // On a phone the first tap sums the day up.
        let summary = app.buttons["daySummary"]
        if summary.exists {
            XCTAssertTrue(summary.label.contains(otherDay) && summary.label.contains("a walk"), summary.label)
            capture("98-day-chosen")
            summary.tap()
            settle()
        }
        XCTAssertEqual(app.buttons["day"].label, otherDay)
        XCTAssertTrue(diary.contains("a walk"))

        go(to: "日曆")
        app.buttons["下個月"].tap()
        settle()
        capture("99-next-month")
        app.buttons["回到今天"].tap()
        settle()
        XCTAssertFalse(app.buttons["回到今天"].exists)
    }

    func testTasks() throws {
        launch(place: "待辦")
        XCTAssertTrue(app.buttons["交英文作業"].waitForExistence(timeout: 20))
        capture("100-tasks")
        let open = app.buttons.matching(NSPredicate(format: "label == '未完成'"))
        let count = open.count
        open.element(boundBy: 0).tap()
        settle()
        XCTAssertEqual(open.count, count - 1)
        app.buttons["#學校"].tap()
        settle()
        capture("101-one-tag")
        XCTAssertFalse(app.buttons["整理桌面"].exists)
        app.buttons["全部"].tap()

        // Return goes on with the next task.
        write("water the plants #home\nread\n")
        app.typeText("call back 明天\n")
        settle()
        capture("104-added")
        app.typeText("\n")
        settle()
        for task in ["water the plants", "read", "call back"] {
            for _ in 0..<4 where !app.buttons[task].exists { app.swipeUp() }
            XCTAssertTrue(app.buttons[task].exists, task)
            app.swipeDown()
        }

        for _ in 0..<4 where !(app.buttons["read"].exists && app.buttons["read"].isHittable) { app.swipeUp() }
        app.buttons["read"].tap()
        XCTAssertTrue(app.buttons["完成"].waitForExistence(timeout: 5))
        app.typeText(" a book")
        app.buttons["日期"].tap()
        settle()
        capture("102-dates")
        app.buttons["明天"].tap()
        settle()
        capture("105-changing")
        app.buttons["標籤"].tap()
        app.buttons["學校"].firstMatch.tap()
        settle()
        capture("106-tagging")
        app.buttons["完成"].tap()
        XCTAssertTrue(app.buttons["read a book"].waitForExistence(timeout: 5))
    }

    func testThoughts() {
        launch(place: "今天")
        app.buttons["entryKind"].tap()
        write("a good idea")
        capture("110-thought")
        app.buttons["加入"].tap()
        XCTAssertTrue(thought("a good idea").waitForExistence(timeout: 5))
        XCTAssertFalse(diary.contains("a good idea"))
        write("another one")
        app.buttons["加入"].tap()
        XCTAssertTrue(thought("another one").waitForExistence(timeout: 5))
        app.typeText("\n")
        settle()
        capture("114-thoughts")

        thought("a good idea").tap()
        XCTAssertTrue(app.buttons["完成"].waitForExistence(timeout: 5))
        app.typeText(" indeed")
        settle()
        capture("115-changing")
        app.buttons["完成"].tap()
        let changed = thought("a good idea indeed")
        XCTAssertTrue(changed.waitForExistence(timeout: 5))
        settle()
        // The entry line floats over the end of the page.
        for _ in 0..<3 where changed.frame.maxY > entry.frame.minY - 24 { app.swipeUp() }
        settle()
        changed.press(forDuration: 1)
        settle()
        capture("116-thought-menu")
        app.buttons["放進日記"].tap()
        settle()
        XCTAssertFalse(changed.exists)
        capture("117-in-the-diary")
        XCTAssertTrue(diary.hasSuffix("a good idea indeed\n"))
    }

    /// The panel takes what comes to mind in front of any screen.
    func testQuickThought() {
        launch()
        main("新增筆記").tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
        app.typeText("a good idea")
        settle()
        capture("111-as-a-note")
        app.buttons["隨手記"].tap()
        app.buttons["加入"].tap()
        XCTAssertTrue(app.buttons["復原"].waitForExistence(timeout: 3))
        settle()
        capture("112-sent")
        XCTAssertTrue(app.buttons["格式總覽"].exists)
        go(to: "今天")
        XCTAssertTrue(thought("a good idea").waitForExistence(timeout: 5))
    }
}
