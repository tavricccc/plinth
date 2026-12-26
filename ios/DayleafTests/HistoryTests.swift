import XCTest

@testable import Dayleaf

/// Where one was in a wide window, and how one gets back there.
@MainActor
final class HistoryTests: XCTestCase {
    private let library = Library()
    private lazy var history = History(library: library)

    override func setUp() async throws {
        for name in (try? FileManager.default.contentsOfDirectory(atPath: Vault.root.path)) ?? [] {
            try FileManager.default.removeItem(at: Vault.root.appending(path: name))
        }
        for path in ["甲.md", "乙.md", "丙.md", "夾/丁.md"] { try Vault.write(Data("# \(path)\n".utf8), to: path) }
        library.folder = nil
        library.stacksNotes = true
        await library.refresh()
        _ = history
    }

    private func go(_ step: () -> Void) {
        step()
        history.arrive()
    }

    private var shown: String? { library.document?.path }

    func testNotesStayBelowEachOther() throws {
        library.open("甲.md")
        let first = try XCTUnwrap(library.document)
        library.open("乙.md")
        XCTAssertEqual(library.routes.count, 2)
        library.search()
        library.open("丙.md")
        XCTAssertEqual(library.routes.count, 4)
        library.show(library.routes.dropLast())
        XCTAssertTrue(library.isSearching)
        XCTAssertNil(shown)
        library.show(library.routes.dropLast())
        XCTAssertEqual(shown, "乙.md")
        XCTAssertFalse(library.isSearching)
        library.show(library.routes.dropLast())
        XCTAssertTrue(library.document === first, "with its caret and its place")
        // The same note is not there twice.
        library.open("乙.md")
        library.open("甲.md")
        XCTAssertEqual(library.trail.count, 1)
        library.go(to: .tasks)
        XCTAssertTrue(library.routes.isEmpty)
    }

    func testANarrowWindowKeepsOneNote() {
        library.stacksNotes = false
        library.open("甲.md")
        library.open("乙.md")
        XCTAssertEqual(library.routes.count, 1)
        library.search()
        XCTAssertEqual(library.routes, [.search])
    }

    func testBackAndForward() async throws {
        go { library.open("甲.md") }
        go { library.go(to: .tasks) }
        go { library.open(folder: "夾") }
        go { library.open("夾/丁.md") }
        history.back()
        XCTAssertEqual(library.folder, "夾")
        XCTAssertNil(shown)
        history.back()
        XCTAssertEqual(library.tab, .tasks)
        history.back()
        XCTAssertEqual(shown, "甲.md")
        history.forward()
        history.forward()
        XCTAssertEqual(library.folder, "夾")
        XCTAssertEqual(history.ahead.count, 1)
        // The button in the bar goes back as well.
        go { library.open("乙.md") }
        XCTAssertTrue(history.ahead.isEmpty)
        go { library.show(library.routes.dropLast()) }
        XCTAssertEqual(history.ahead.count, 1)
        history.forward()
        XCTAssertEqual(shown, "乙.md")
    }

    func testNotesBelowFollowTheirFiles() async throws {
        go { library.open("甲.md") }
        go { library.open("乙.md") }
        library.rename("甲.md", to: "新名")
        await library.refresh()
        go { library.show(library.routes.dropLast()) }
        XCTAssertEqual(shown, "新名.md")
        go { library.open("丙.md") }
        library.delete("新名.md")
        go { library.show(library.routes.dropLast()) }
        XCTAssertNil(shown)
        // What is gone is passed over.
        history.back()
        XCTAssertNotEqual(shown, "新名.md")
    }
}
