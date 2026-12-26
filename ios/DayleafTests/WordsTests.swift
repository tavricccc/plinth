import XCTest

@testable import Dayleaf

/// What the entry line reads out of a task. The same lines as in
/// `cloud/dayleaf-sync-worker/test/words.test.mjs`.
final class WordsTests: XCTestCase {
    /// A Sunday.
    private let now = Day.date(from: "2026-12-27")!

    private func check(
        _ line: String, _ text: String, _ day: String? = nil, _ tags: [String] = [], at place: UInt = #line
    ) {
        let words = Words(line, now: now)
        XCTAssertEqual(words.text, text, line, line: place)
        XCTAssertEqual(words.day.map(Day.stamp), day, line, line: place)
        XCTAssertEqual(words.tags, tags, line, line: place)
    }

    func testDaysAndTags() {
        check("交作業 明天 #學校", "交作業", "2026-12-28", ["學校"])
        check("明天交作業", "交作業", "2026-12-28")
        check("週三 開會", "開會", "2026-12-30")
        check("開會 下週三", "開會", "2026-12-30")
        check("繳費 1/5", "繳費", "2027-01-05")
        check("買票 12月30日", "買票", "2026-12-30")
        check("買票 @2027-02-01", "買票", "2027-02-01")
    }

    func testOrdinaryTextStays() {
        check("準備明天的報告", "準備明天的報告")
        check("明天", "明天")
        check("讀 C#", "讀 C#")
        check("繳費 13/45", "繳費 13/45")
    }
}
