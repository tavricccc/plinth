import XCTest

/// Whole blocks under the finger.
final class BlockTests: FlowTestCase {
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
                .withOffset(CGVector(dx: pageEdge + 60, dy: app.buttons[block].frame.midY))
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
        let top = app.coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: pageEdge + 180, dy: app.buttons["格式總覽"].frame.midY - 8))
        next[0].press(forDuration: 0.6, thenDragTo: top, withVelocity: 160, thenHoldForDuration: 0.5)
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
        let start = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: pageEdge + 80, dy: y))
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
        let row = app.collectionViews.buttons["讀書計畫"].firstMatch
        for _ in 0..<5 where !(row.exists && row.isHittable) { app.collectionViews.firstMatch.swipeUp() }
        settle()
        row.tap()
        settle()
        back()
        XCTAssertTrue(app.buttons["第一段"].waitForExistence(timeout: 5))
        openNote("讀書計畫")
        capture("83-sent")
        XCTAssertTrue((app.textViews["editor"].value as? String)?.hasSuffix("第二段\n") == true)
    }
}
