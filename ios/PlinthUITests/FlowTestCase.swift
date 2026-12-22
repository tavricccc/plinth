import XCTest

/// Goes through the app like a user and keeps a screenshot of every screen.
@MainActor
class FlowTestCase: XCTestCase {
    let app = XCUIApplication()

    override func setUp() async throws { continueAfterFailure = false }

    func launch(_ arguments: String...) {
        app.launchArguments =
            ["--demo", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + arguments
        app.launch()
    }

    func capture(_ name: String) {
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    func settle() { Thread.sleep(forTimeInterval: 0.8) }

    func openNote(_ name: String) {
        app.buttons[name].firstMatch.tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        settle()
    }

    func read() {
        app.buttons["更多"].firstMatch.tap()
        app.buttons["閱讀"].tap()
    }

    func back() {
        app.navigationBars.buttons.element(boundBy: 0).tap()
        settle()
    }

    /// Drags the sheet with this title to its full height; a swipe on its bar alone is too short for that.
    func growSheet(_ title: String) {
        let bar = app.navigationBars[title].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        bar.press(forDuration: 0.05, thenDragTo: at(0.08, x: 0.5))
        settle()
    }

    /// Starts a note from the "+" button and goes on with it on the whole screen.
    func newNote() {
        app.buttons["新增"].firstMatch.tap()
        XCTAssertTrue(app.buttons["新筆記"].waitForExistence(timeout: 10))
        app.buttons["新筆記"].tap()
        app.buttons["展開"].tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
        settle()
    }

    func at(_ y: CGFloat, x: CGFloat = 0.3) -> XCUICoordinate {
        app.coordinate(withNormalizedOffset: CGVector(dx: x, dy: y))
    }

    /// Changes the open note without knowing where its text is on screen.
    func replace(_ old: String, with new: String) {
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

    func openHistory() {
        app.buttons["更多"].firstMatch.tap()
        app.buttons["版本紀錄"].tap()
        XCTAssertTrue(app.navigationBars["版本紀錄"].waitForExistence(timeout: 5))
        settle()
    }

    func versions() -> XCUIElementQuery {
        app.collectionViews.firstMatch.buttons.matching(NSPredicate(format: "label CONTAINS ':'"))
    }

    func leaveAndReturn() {
        XCUIDevice.shared.press(.home)
        Thread.sleep(forTimeInterval: 2.5)
        app.activate()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 10))
        Thread.sleep(forTimeInterval: 1.5)
    }
}
