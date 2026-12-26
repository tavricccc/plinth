import PDFKit
import XCTest

@testable import Dayleaf

@MainActor
final class ExportTests: XCTestCase {
    private let path = "輸出/雨 夜.md"
    private var folder: URL { Vault.url("輸出") }

    override func setUpWithError() throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let picture = UIGraphicsImageRenderer(size: CGSize(width: 40, height: 20)).pngData {
            UIColor.red.setFill()
            $0.fill(CGRect(x: 0, y: 0, width: 40, height: 20))
        }
        try picture.write(to: folder.appending(path: "a.png"))
    }

    override func tearDownWithError() throws { try FileManager.default.removeItem(at: folder) }

    private func keep(_ url: URL, _ name: String) {
        let kept = XCTAttachment(contentsOfFile: url)
        kept.name = name
        kept.lifetime = .keepAlways
        add(kept)
    }

    func testPagesOfPaper() async throws {
        let text = "---\nday: 1\n---\n\n第一段 **粗體**\n\n![](a.png)\n\n- [x] 做完\n\n"
            + "> [!TIP]\n> 引用 ==重點==\n\n| 甲 | 乙 |\n| - | - |\n| 1 | 2 |\n\n```\nlet a = 1\n```\n\n"
            + String(repeating: "每一頁都有字，直到最後。\n\n", count: 80) + "結尾在這裡"
        let url = try await NoteExport.file(of: text, path: path, as: .pdf)
        XCTAssertEqual(url.lastPathComponent, "雨 夜.pdf")
        let pdf = try XCTUnwrap(PDFDocument(url: url))
        XCTAssertGreaterThan(pdf.pageCount, 2)
        XCTAssertEqual(try XCTUnwrap(pdf.page(at: 0)).bounds(for: .mediaBox).width, 595.2, accuracy: 1)
        // The font draws a radical and its character alike, so a PDF can name either.
        let first = try XCTUnwrap(pdf.page(at: 0)?.string).precomposedStringWithCompatibilityMapping
        XCTAssertTrue(first.contains("雨 夜") && first.contains("粗體"), first)
        XCTAssertFalse(first.contains("day: 1"))
        XCTAssertTrue(try XCTUnwrap(pdf.page(at: pdf.pageCount - 1)?.string).contains("結尾在這裡"))
        let page = try XCTUnwrap(pdf.page(at: 0)).thumbnail(of: CGSize(width: 1190, height: 1684), for: .mediaBox)
        let shot = XCTAttachment(image: page)
        (shot.name, shot.lifetime) = ("80-pdf", .keepAlways)
        add(shot)
    }

    func testOneLongPicture() async throws {
        let text = "# 題\n\n![](a.png)\n\n" + String(repeating: "一行字\n\n", count: 400) + "結尾"
        let url = try await NoteExport.file(of: text, path: path, as: .image)
        let picture = try XCTUnwrap(UIImage(contentsOfFile: url.path)?.cgImage)
        XCTAssertGreaterThanOrEqual(picture.width, 600)
        // All of it is there: the page is far longer than one PDF page or one texture may be.
        XCTAssertGreaterThan(Double(picture.height) / Double(picture.width), 25)
        let short = try await NoteExport.file(
            of: "# 題\n\n![](a.png)\n\n- 甲\n- 乙\n\n> 引用 ==重點==", path: path, as: .image)
        XCTAssertEqual(UIImage(contentsOfFile: short.path)?.cgImage?.width, 1200)
        XCTAssertLessThan(try XCTUnwrap(UIImage(contentsOfFile: short.path)?.cgImage).height, 1200)
        keep(short, "81-image")
        do {
            _ = try await NoteExport.file(of: String(repeating: "字\n\n", count: 5000), path: path, as: .image)
            XCTFail("too long")
        } catch NoteExport.Failure.tooLong {}
    }

    func testFilesWithPictures() async throws {
        let page = try await NoteExport.file(of: "![](a.png)", path: path, as: .html)
        XCTAssertTrue(try String(contentsOf: page, encoding: .utf8).contains("data:image/png;base64,"))
        let plain = try await NoteExport.file(of: "a", path: path, as: .markdown)
        XCTAssertEqual(plain.lastPathComponent, "雨 夜.md")
        XCTAssertEqual(try String(contentsOf: plain, encoding: .utf8), "a")
        XCTAssertFalse(FileManager.default.fileExists(atPath: page.path), "the last export is gone")
        let zip = try await NoteExport.file(of: "![](a.png)", path: path, as: .markdown)
        XCTAssertEqual(zip.lastPathComponent, "雨 夜.zip")
        XCTAssertEqual(try Data(contentsOf: zip).prefix(2), Data("PK".utf8))
    }
}
