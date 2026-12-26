import XCTest

/// Goes through the app like a user and keeps a screenshot of every screen.
@MainActor
class FlowTestCase: XCTestCase {
    let app = XCUIApplication()

    override func setUp() async throws {
        continueAfterFailure = false
        XCUIDevice.shared.orientation = .portrait
    }

    /// The button in front, where a wide window has another one with this name in its sidebar.
    func main(_ name: String) -> XCUIElement {
        let sidebar = app.otherElements["sidebar"]
        guard sidebar.exists else { return app.buttons[name].firstMatch }
        let edge = sidebar.frame.maxX
        let found = app.buttons.matching(NSPredicate(format: "label == %@", name)).allElementsBoundByIndex
        // A sheet may be in front of the sidebar.
        let inFront = found.filter(\.isHittable)
        return inFront.first { $0.frame.minX >= edge } ?? inFront.first ?? app.buttons[name].firstMatch
    }

    /// A part of a screen by its name, whichever kind of view it is.
    func part(_ name: String) -> XCUIElement {
        app.descendants(matching: .any).matching(identifier: name).firstMatch
    }

    /// Starts the app and goes to one of its places. It begins with 今天.
    func launch(_ arguments: String..., place: String = "筆記") {
        app.launchArguments =
            ["--demo", "-AppleLanguages", "(zh-Hant)", "-AppleLocale", "zh_TW"] + arguments
        app.launch()
        go(to: place)
    }

    /// Goes to one of the four places. Other buttons have the same names.
    func go(to place: String) {
        XCTAssertTrue(app.buttons["日曆"].firstMatch.waitForExistence(timeout: 20))
        let sidebar = app.otherElements["sidebar"]
        let places = sidebar.exists ? sidebar : part("tabs")
        places.buttons[place].firstMatch.tap()
        settle()
    }

    /// Taps the diary where nothing is written yet, between the week and the tasks below.
    func tapDiary() {
        let week = part("week").frame
        app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: week.midX * 0.8, dy: week.maxY + 60)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        XCTAssertTrue(app.buttons["收起鍵盤"].isHittable, "the tools stand on the keyboard")
    }

    func hideKeyboard() {
        app.buttons["收起鍵盤"].tap()
        settle()
    }

    func capture(_ name: String) {
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    func settle() { Thread.sleep(forTimeInterval: 0.8) }

    /// Drags the corner of the window, as far as this iPad has windows.
    func resize(to width: CGFloat) {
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
        let buttons = app.navigationBars.buttons
        // Beside a sheet or a sidebar the first button of the screen is another one.
        let back = buttons.matching(identifier: "BackButton").allElementsBoundByIndex.last { $0.isHittable }
        (back ?? buttons.element(boundBy: 0)).tap()
        settle()
    }

    /// The settings are in the head of 今天, or in the sidebar of a wide window.
    func openSettings() {
        if !app.buttons["設定"].exists { go(to: "今天") }
        app.buttons["設定"].firstMatch.tap()
        settle()
    }

    func openTrash() {
        go(to: "筆記")
        main("更多").tap()
        app.buttons["最近刪除"].tap()
        settle()
    }

    /// Where the text column of the open note begins, which is narrower than a wide window.
    var pageEdge: CGFloat {
        let editor = app.textViews["editor"].frame
        return editor.minX + max(0, (editor.width - 740) / 2)
    }

    /// Drags the sheet with this title to its full height; a swipe on its bar alone is too short for that.
    func growSheet(_ title: String) {
        let bar = app.navigationBars[title].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        bar.press(forDuration: 0.05, thenDragTo: at(0.08, x: 0.5))
        settle()
    }

    /// Starts a note from the "+" of 筆記 and goes on with it on the whole screen.
    func newNote() {
        main("新增筆記").tap()
        XCTAssertTrue(app.buttons["展開"].waitForExistence(timeout: 10))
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
