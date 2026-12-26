import XCTest

@testable import Dayleaf

/// What is found without going through all spans is what going through all of them finds.
final class SpanListTests: XCTestCase {
    private static let pieces = [
        "字", " ", "\n", "\n\n", "**粗**", "*斜*", "`碼`", "[連](https://a.b)", "# 題\n", "- 項\n", "- [x] 做\n", "1. 一\n", "> 引\n",
        "> [!TIP]\n> 提\n\n", "```\nlet a\n```\n", "```", "![](a.png)", "![[別]]", "| 甲 | 乙 |\n| - | - |\n| 一 | 二 |\n", "---\n", "$x$",
        "🐈", "==亮==", "[[頁]]",
    ]

    private static func touches(_ span: Span, _ range: NSRange) -> Bool {
        let isMark = span.kind == .marker
        return (isMark ? min(span.start, span.a) : span.start) <= NSMaxRange(range)
            && (isMark ? max(span.end, span.b) : span.end) >= range.location
    }

    private static func shifted(_ span: Span, by delta: Int) -> Span {
        var span = span
        (span.start, span.end) = (span.start + delta, span.end + delta)
        if [.marker, .image, .embed].contains(span.kind) { (span.a, span.b) = (span.a + delta, span.b + delta) }
        return span
    }

    func testFindingAndComparing() {
        var random = SplitMix(state: 7)
        for _ in 0..<150 {
            let old = NSMutableString(string: (0..<Int.random(in: 0...90, using: &random)).map { _ in Self.pieces.randomElement(using: &random)! }.joined())
            let before = DayleafCore.spans(old as String)
            let place = Int.random(in: 0...old.length, using: &random)
            let range = NSRange(location: place, length: min(Int.random(in: 0...6, using: &random), old.length - place))
            let new = Self.pieces.randomElement(using: &random)!
            old.replaceCharacters(in: range, with: new)
            let after = DayleafCore.spans(old as String)
            let delta = new.utf16.count - range.length

            for spans in [before, after] {
                let all = Array(spans)
                let start = Int.random(in: 0...(old.length + 3), using: &random)
                let range = NSRange(location: start, length: Int.random(in: 0...40, using: &random))
                XCTAssertEqual(spans.touching(range), all.filter { Self.touches($0, range) })
                XCTAssertEqual(spans.touching(start), all.filter { Self.touches($0, NSRange(location: start, length: 0)) })
                XCTAssertTrue(all[..<spans.firstIndex(endingAfter: start)].allSatisfy { $0.end <= start })
                XCTAssertEqual(spans.has(.image), all.contains { $0.kind == .image })
            }

            let (head, tail) = after.unchanged(since: before, delta: delta)
            let (a, b) = (Array(before), Array(after))
            let sameHead = zip(a, b).prefix { $0 == $1 }.count
            let limit = min(a.count, b.count) - sameHead
            let sameTail = zip(a.reversed(), b.reversed()).prefix { Self.shifted($0, by: delta) == $1 }.count
            XCTAssertEqual(head, sameHead)
            XCTAssertEqual(tail, min(limit, sameTail))
        }
    }

    func testNothing() {
        let none = DayleafCore.spans("")
        XCTAssertEqual(none, [])
        XCTAssertEqual(none.touching(0), [])
        XCTAssertEqual(none.firstIndex(endingAfter: 0), 0)
        XCTAssertEqual(DayleafCore.spans("**a**").unchanged(since: none, delta: 5).head, 0)
    }
}

/// The same numbers every time.
private struct SplitMix: RandomNumberGenerator {
    var state: UInt64

    mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }
}
