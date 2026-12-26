import PDFKit
import XCTest

@testable import Dayleaf

/// Typst documents in the core, in the editor and in the library.
@MainActor
final class TypstTests: XCTestCase {
    private var window: UIWindow!
    private let library = Library()

    override func setUp() async throws {
        Typeface.current = .builtIn
        for folder in [Vault.root, Vault.support] {
            for name in (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? [] {
                try FileManager.default.removeItem(at: folder.appending(path: name))
            }
        }
        library.folder = nil
    }

    private func editor(_ text: String, caret: Int? = nil) -> NoteEditor {
        let editor = NoteEditor(language: .typst)
        window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 800))
        window.rootViewController = UIViewController()
        window.rootViewController?.view.addSubview(editor.textView)
        editor.textView.frame = window.bounds
        window.makeKeyAndVisible()
        editor.load(text)
        if let caret {
            XCTAssertTrue(editor.textView.becomeFirstResponder())
            editor.textView.selectedRange = NSRange(location: caret, length: 0)
        }
        return editor
    }

    private func wait(_ what: String, until isDone: () -> Bool) async {
        for _ in 0..<200 where !isDone() { try? await Task.sleep(for: .milliseconds(50)) }
        XCTAssertTrue(isDone(), what)
    }

    // MARK: Core

    func testPlacesGoThereAndBack() throws {
        let text = "= 旅行 🐈\n\n第一段文字。\n\n#pagebreak()\n\n第二頁 *粗體* 的句子。\n"
        let engine = TypstEngine(path: "a.typ")
        let result = engine.typeset(text)
        XCTAssertTrue(result.typeset)
        XCTAssertFalse(result.files)
        XCTAssertEqual(result.messages, [])
        XCTAssertEqual(result.pages.count, 2)
        XCTAssertEqual(result.pages[0].width, 595.28, accuracy: 0.1)
        for word in ["旅行", "一段", "粗體", "句子"] {
            let at = (text as NSString).range(of: word).location
            let spot = try XCTUnwrap(engine.find(at), word)
            XCTAssertEqual(spot.page, at > 30 ? 1 : 0)
            let back = engine.click(TypstSpot(page: spot.page, x: spot.x + 3, y: spot.y - 3))
            guard case .text(let found)? = back else { return XCTFail("\(word) leads to \(String(describing: back))") }
            XCTAssertEqual(found, at, accuracy: 3, word)
        }
        let picture = try XCTUnwrap(engine.picture(of: 0, from: .zero, scale: 1, width: 595, height: 842))
        XCTAssertEqual(picture.width, 595)
    }

    func testAnErrorKeepsTheLastPages() throws {
        let engine = TypstEngine(path: "a.typ")
        XCTAssertTrue(engine.typeset("好\n").typeset)
        let text = "好的 #沒有這個 \n"
        let result = engine.typeset(text)
        XCTAssertFalse(result.typeset)
        XCTAssertEqual(result.pages.count, 1)
        let message = try XCTUnwrap(result.messages.first)
        XCTAssertTrue(message.error)
        XCTAssertEqual((text as NSString).substring(with: try XCTUnwrap(message.range)), "沒有這個")
        XCTAssertEqual(message.words, message.text)

        let package = try XCTUnwrap(engine.typeset("#import \"@preview/cetz:0.3.0\"\n").messages.first)
        XCTAssertEqual(package.reason, "package")
        XCTAssertTrue(package.words.hasPrefix("不支援線上套件"))
        XCTAssertEqual(package.advice, [])
    }

    func testFilesComeFromTheLibraryOnly() throws {
        let picture = UIGraphicsImageRenderer(size: CGSize(width: 40, height: 20)).pngData { $0.fill(CGRect(x: 0, y: 0, width: 40, height: 20)) }
        try Vault.write(picture, to: "assets/a.png")
        try Vault.write(Data("*分章*".utf8), to: "書/一.typ")
        let engine = TypstEngine(path: "書/主.typ")
        let result = engine.typeset("#image(\"/assets/a.png\")\n#image(\"../assets/a.png\")\n#include \"一.typ\"\n")
        XCTAssertEqual(result.messages, [])
        XCTAssertTrue(result.typeset && result.files)

        let outside = FileManager.default.temporaryDirectory.appending(path: "secret.txt")
        try Data("x".utf8).write(to: outside)
        for path in ["../../../tmp/secret.txt", outside.path] {
            XCTAssertFalse(engine.typeset("#read(\"\(path)\")").typeset, path)
        }
        // A file that was opened where it is may use nothing.
        let local = TypstEngine(path: Vault.url("書/主.typ").path)
        XCTAssertTrue(local.typeset("好").typeset)
        XCTAssertFalse(local.typeset("#include \"一.typ\"").typeset)
    }

    // MARK: Editor

    func testTheKeyboardChangesNothing() {
        let view = editor("").textView
        XCTAssertEqual(view.autocorrectionType, .no)
        XCTAssertEqual(view.spellCheckingType, .no)
        XCTAssertEqual(view.autocapitalizationType, .none)
        XCTAssertEqual(view.smartQuotesType, .no)
        XCTAssertEqual(view.smartDashesType, .no)
        XCTAssertTrue(view.bar is TypstBar)
        XCTAssertTrue(NoteEditor().textView.bar is KeyboardBar)
        XCTAssertEqual(NoteEditor().textView.autocorrectionType, .default)
    }

    /// What Markdown would hide, complete or change is only text here.
    func testNoRuleOfMarkdownApplies() {
        let text = "# 一\n- [ ] 二 **三** [[四]]\n> 五\n\n| a | b |\n| - | - |\n![](x.png)\nhttps://typst.app\n"
        let editor = editor(text, caret: 0)
        var hidden = false
        editor.textView.textStorage.enumerateAttribute(.collapsed, in: NSRange(location: 0, length: text.utf16.count)) { value, _, _ in
            if value != nil { hidden = true }
        }
        XCTAssertFalse(hidden)
        for location in 0..<text.utf16.count {
            editor.textView.selectedRange = NSRange(location: location, length: 0)
            XCTAssertFalse(editor.suggestions.isOpen)
        }
        XCTAssertFalse(editor.perform(.toggleTask))
        XCTAssertFalse(editor.perform(.quote))
        XCTAssertFalse(editor.perform(.delete))
        XCTAssertEqual(editor.text, text)
        XCTAssertNil(editor.target(at: CGPoint(x: 40, y: 40)))
        let link = (text as NSString).range(of: "typst.app").location
        XCTAssertEqual(editor.link(at: link), "https://typst.app")
    }

    private func enter(_ editor: NoteEditor) {
        let view = editor.textView
        if view.delegate?.textView?(view, shouldChangeTextIn: view.selectedRange, replacementText: "\n") != false {
            view.insertText("\n")
        }
    }

    func testFormattingAndUndo() {
        let editor = editor("一二三", caret: 0)
        editor.textView.selectedRange = NSRange(location: 1, length: 1)
        editor.perform(.bold)
        XCTAssertEqual(editor.text, "一*二*三")
        XCTAssertTrue(editor.state.isOn(.bold))
        editor.perform(.bold)
        XCTAssertEqual(editor.text, "一二三")
        editor.perform(.heading2)
        XCTAssertEqual(editor.text, "== 一二三")
        editor.textView.undoManager?.undo()
        XCTAssertEqual(editor.text, "一二三")
        editor.textView.selectedRange = NSRange(location: 3, length: 0)
        editor.perform(.bullet)
        enter(editor)
        editor.textView.insertText("四")
        XCTAssertEqual(editor.text, "- 一二三\n- 四")
        enter(editor)
        enter(editor)
        XCTAssertEqual(editor.text, "- 一二三\n- 四\n")
    }

    private func look(_ editor: NoteEditor) -> [String] {
        let storage = editor.textView.textStorage
        var parts: [String] = []
        storage.enumerateAttributes(in: NSRange(location: 0, length: storage.length)) { attributes, range, _ in
            let color = (attributes[.foregroundColor] as? UIColor)?.description ?? "-"
            let font = (attributes[.font] as? UIFont)?.fontDescriptor.symbolicTraits.contains(.traitBold) == true
            parts.append("\(range) \(color) \(font) \(attributes[.obliqueness] ?? 0) \(attributes[.underlineStyle] ?? 0)")
        }
        return parts
    }

    func testTypingColorsLikeAFreshStart() {
        let text = "= 標題\n#let a = 1 // 註\n*粗* _斜_ `x`\n```rust\nlet b = 2;\n```\n$ x + 1 $\n尾\n"
        let editor = editor(text, caret: 0)
        XCTAssertGreaterThan(Set(look(editor).map { $0.split(separator: "}").last }).count, 4)
        for (at, word) in [(0, "="), (12, "\""), (30, "```\n"), (20, "/*"), (3, "字"), (text.utf16.count, "*/")] {
            editor.textView.selectedRange = NSRange(location: at, length: 0)
            editor.textView.insertText(word)
            let fresh = NoteEditor(language: .typst)
            fresh.load(editor.text)
            XCTAssertEqual(look(editor), look(fresh), "after \(word)")
        }
    }

    func testProblemsMoveAndGoAway() {
        let editor = editor("一二三 #x 四", caret: 0)
        editor.show(problems: [Problem(message: 0, range: NSRange(location: 5, length: 1), isError: true)])
        func underlined() -> [NSRange] {
            var found: [NSRange] = []
            let storage = editor.textView.textStorage
            storage.enumerateAttribute(.underlineStyle, in: NSRange(location: 0, length: storage.length)) { value, range, _ in
                if value != nil { found.append(range) }
            }
            return found
        }
        XCTAssertEqual(underlined(), [NSRange(location: 5, length: 1)])
        XCTAssertEqual(editor.problemAtCaret?.message, 0)
        editor.textView.insertText("零零")
        XCTAssertEqual(underlined(), [NSRange(location: 7, length: 1)])
        editor.textView.selectedRange = NSRange(location: 7, length: 1)
        editor.textView.insertText("y")
        XCTAssertEqual(underlined(), [])
        XCTAssertNil(editor.problemAtCaret)
    }

    // MARK: Host

    func testMessagesWaitForAPause() async {
        let host = TypstHost(path: "a.typ")
        var said: [Int] = []
        host.onMessages = { messages, _ in said.append(messages.count) }
        host.typeset("好")
        await wait("pages") { host.isReady }
        XCTAssertEqual(host.pages.count, 1)
        let start = ContinuousClock.now
        host.typeset("好 #沒", isBeingWritten: true)
        await wait("an error") { !host.messages.isEmpty }
        XCTAssertGreaterThan(ContinuousClock.now - start, .milliseconds(480))
        XCTAssertEqual(host.pages.count, 1)
        // It goes at once.
        host.typeset("好 #", isBeingWritten: true)
        host.typeset("好 好", isBeingWritten: true)
        let again = ContinuousClock.now
        await wait("no error") { host.messages.isEmpty }
        XCTAssertLessThan(ContinuousClock.now - again, .milliseconds(480))
    }

    // MARK: Library

    func testDocumentsAreNotesWithoutMarkdown() async throws {
        let source = "#set page(paper: \"a5\")\n= 報告\n內文有 [[甲]] 和 - [ ] 字。\n- [ ] 不是待辦 \\#標籤\n![](assets/a.png)\n"
        try Vault.write(Data(source.utf8), to: "報告.typ")
        try Vault.write(Data("# 甲\n\n看 [報告](報告.typ) 和 [[報告.typ]] 和 [[報告]]。\n".utf8), to: "甲.md")
        await library.refresh()
        let note = try XCTUnwrap(library.notes.first { $0.id == "報告.typ" })
        XCTAssertTrue(note.excerpt.hasPrefix("內文有"), note.excerpt)
        XCTAssertFalse(note.lines.contains { $0.text.contains("#set") })
        XCTAssertEqual(note.links, [])
        XCTAssertEqual(library.todos, [])
        XCTAssertEqual(library.mentions(of: "報告.typ").map(\.id), ["甲.md"])
        let found = await library.search("不是待辦")
        XCTAssertEqual(found.map(\.id), ["報告.typ"])
        XCTAssertTrue(try XCTUnwrap(found.first).excerpt.contains("- [ ] 不是待辦"))

        // Nothing in it changes when notes and folders get other names.
        library.rename("甲.md", to: "乙")
        await library.refresh()
        library.createFolder("夾")
        library.move("報告.typ", to: "夾")
        await library.refresh()
        library.rename("夾/報告.typ", to: "結案")
        await library.refresh()
        library.renameFolder("夾", to: "檔案")
        XCTAssertEqual(try Vault.read("檔案/結案.typ").map { String(decoding: $0, as: UTF8.self) }, source)
        let linking = try XCTUnwrap(Vault.text(of: "乙.md"))
        XCTAssertTrue(linking.contains("[[結案.typ]]"), linking)
        XCTAssertTrue(linking.contains("[[報告]]"), linking)
    }

    func testNewDocuments() throws {
        library.create(text: "", as: Vault.typst, onItsOwn: true)
        XCTAssertEqual(library.document?.path, "未命名.typ")
        XCTAssertEqual(library.document?.isTypst, true)
        XCTAssertTrue(library.close())
        XCTAssertNil(try Vault.read("未命名.typ"))
        library.create(text: "", as: Vault.typst, onItsOwn: true)
        library.document?.editor.textView.insertText("#set text(12pt)\n= 春天 *來了*\n")
        library.document?.editor.textChanged()
        XCTAssertTrue(library.close())
        XCTAssertNotNil(try Vault.read("春天 來了.typ"))
    }

    // MARK: Export

    func testExport() async throws {
        let text = "= 春\n#pagebreak()\n夏"
        XCTAssertEqual(ExportFormat.all(for: "季節.typ"), [.pdf, .image])
        let pdf = try await NoteExport.files(of: text, path: "季節.typ", as: .pdf)
        XCTAssertEqual(pdf.map(\.lastPathComponent), ["季節.pdf"])
        let document = try XCTUnwrap(PDFDocument(url: pdf[0]))
        XCTAssertEqual(document.pageCount, 2)
        XCTAssertEqual(document.page(at: 1)?.string?.contains("夏"), true)
        let pictures = try await NoteExport.files(of: text, path: "季節.typ", as: .image)
        XCTAssertEqual(pictures.map(\.lastPathComponent), ["季節-1.png", "季節-2.png"])
        XCTAssertEqual(try XCTUnwrap(UIImage(contentsOfFile: pictures[0].path)?.cgImage).width, 1786, accuracy: 1)
        do {
            _ = try await NoteExport.files(of: "#沒", path: "季節.typ", as: .pdf)
            XCTFail("has an error")
        } catch NoteExport.Failure.notTypeset(let message) {
            XCTAssertEqual(message?.error, true)
        }
    }

    // MARK: Room

    func testWhatGoesFirstWithoutRoom() {
        let desk = Desk()
        defer { for key in ["sidebar", "outline", "typst"] { UserDefaults.standard.removeObject(forKey: key) } }
        (desk.isWide, desk.showsSidebar, desk.showsOutline, desk.hasTypst) = (true, true, false, true)
        desk.width = 1133
        desk.show(.split)
        XCTAssertEqual(desk.typst, .split)
        XCTAssertTrue(desk.hasSidebar)
        // The outline takes the place of the sidebar.
        desk.toggleOutline()
        XCTAssertTrue(desk.hasOutline && !desk.hasSidebar)
        XCTAssertEqual(desk.typst, .split)
        // With the sidebar back, the outline waits.
        desk.toggleSidebar()
        XCTAssertFalse(desk.hasOutline)
        XCTAssertEqual(desk.typst, .split)
        // Upright, both of them give way to the pages beside the source.
        desk.width = 744
        XCTAssertEqual(desk.typst, .source)
        desk.show(.split)
        XCTAssertEqual(desk.typst, .split)
        XCTAssertFalse(desk.hasSidebar || desk.hasOutline)
        desk.showsOutline = false
        desk.toggleOutline()
        XCTAssertTrue(desk.hasOutline)
        XCTAssertEqual(desk.typst, .source)
        // Notes have the room they always had.
        desk.hasTypst = false
        desk.width = 264 + 280 + 420
        desk.showsSidebar = true
        XCTAssertTrue(desk.hasOutline)
    }

    // MARK: Speed

    private var chapters: String {
        let chapter = "== 第一章 <c>\n\n" + String(repeating: "雨下了*整整*一個禮拜，街燈把 $x^2$ 水窪照成 #emph[鏡子]。", count: 12) + "\n\n"
        return String(repeating: chapter.replacing(" <c>", with: ""), count: 300)
    }

    func testLongDocumentsStayFast() {
        // The first one is what the test of long Markdown notes writes in.
        let plain = "== 第一章\n\n" + String(repeating: "雨下了*整整*一個禮拜，街燈把水窪照成鏡子。", count: 12) + "\n\n"
        for (name, text) in [("prose", String(repeating: plain, count: 400)), ("dense", chapters)] {
            let editor = editor(text, caret: 100_000)
            XCTAssertGreaterThan(editor.text.utf16.count, 100_000)
            let start = ContinuousClock.now
            for _ in 0..<20 { editor.textView.insertText("字") }
            let each = (ContinuousClock.now - start) / 20
            print("typing in a long document (\(name)): \(each) per character")
            XCTAssertLessThan(each, .milliseconds(name == "prose" ? 60 : 120))
        }
    }

    func testSpeedOfThePages() {
        for (name, text) in [("2 pages", String(chapters.prefix(1800))), ("many pages", chapters)] {
            let engine = TypstEngine(path: "a.typ")
            func measure(_ text: String) -> (Duration, Int) {
                let start = ContinuousClock.now
                let result = engine.typeset(text)
                _ = engine.picture(of: 0, from: .zero, scale: 2, width: 1190, height: 1684)
                return (ContinuousClock.now - start, result.pages.count)
            }
            let first = measure(text)
            let next = measure(text + "字")
            print("typesetting \(name) (\(first.1)): first \(first.0), after an edit \(next.0)")
        }
    }
}
