import XCTest

@testable import Dayleaf

@MainActor
final class HeldKeyTests: XCTestCase {
    func testAHeldKeyCountsOnce() {
        var (count, text) = (0, 0)
        func press(_ key: String) { HeldKey.once(key) { text } _: { count += 1 } }
        press("b")
        press("b")
        press("b")
        XCTAssertEqual(count, 1)
        press("i")
        XCTAssertEqual(count, 2)
        // Something was written in between.
        text += 1
        press("i")
        XCTAssertEqual(count, 3)
    }
}
