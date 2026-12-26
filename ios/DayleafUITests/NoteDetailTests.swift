import XCTest

/// What is behind the menu of a note.
final class NoteDetailTests: FlowTestCase {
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
        growSheet("屬性")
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
        growSheet("屬性")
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
            let close = app.buttons["header.closeButton"].firstMatch
            // On an iPad it hangs from its button and goes away with a tap beside it.
            if sheet.exists { close.exists ? close.tap() : at(0.9, x: 0.5).tap() }
            XCTAssertTrue(sheet.waitForNonExistence(timeout: 5), file)
        }
    }
}
