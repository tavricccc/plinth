import LinkPresentation
import XCTest

@testable import Dayleaf

@MainActor
final class EditorTests: XCTestCase {
    private var window: UIWindow!

    /// The app around the tests may have been left with another one.
    override func setUp() async throws { Typeface.current = .builtIn }

    /// An editor on screen, with the caret at `caret`.
    private func editor(_ text: String, caret: Int? = nil) -> NoteEditor {
        let editor = NoteEditor()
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

    /// Text without the characters that take no space.
    private func visible(_ editor: NoteEditor) -> String {
        let storage = editor.textView.textStorage
        let text = NSMutableString(string: storage.string)
        storage.enumerateAttribute(
            .collapsed, in: NSRange(location: 0, length: storage.length), options: .reverse
        ) { value, range, _ in
            if value != nil { text.deleteCharacters(in: range) }
        }
        return text as String
    }

    /// Types like the keyboard does, delegate included.
    private func type(_ text: String, into editor: NoteEditor) {
        for character in text { replaceSelection(in: editor, with: String(character)) }
    }

    /// `insertText` alone does not ask the delegate, which the keyboard does.
    private func replaceSelection(in editor: NoteEditor, with text: String) {
        let view = editor.textView
        var range = view.selectedRange
        if text.isEmpty, range.length == 0 {
            guard range.location > 0 else { return }
            range = (view.text as NSString).rangeOfComposedCharacterSequence(at: range.location - 1)
        }
        guard editor.textView(view, shouldChangeTextIn: range, replacementText: text) else { return }
        if text.isEmpty { view.deleteBackward() } else { view.insertText(text) }
    }

    func testPictureDeletionAndUndo() {
        let text = "甲🐈\n\n![圖](a.png)\n\n乙"
        let editor = editor(text, caret: (text as NSString).range(of: ")").location + 1)
        replaceSelection(in: editor, with: "")
        XCTAssertEqual(editor.text, "甲🐈\n\n乙")
        editor.textView.undoManager?.undo()
        XCTAssertEqual(editor.text, text)
    }

    func testRepeatedPictures() throws {
        let text = "甲![](a.png)乙![](a.png)丙"
        let editor = editor(text)
        let note = DayleafCore.parse(text, images: editor.spans.filter { $0.kind == .image })
        guard case .paragraph(let runs) = note.blocks.first else { return XCTFail() }
        editor.removeImage(try XCTUnwrap(runs.compactMap { $0.image?.span }.last))
        XCTAssertEqual(editor.text, "甲![](a.png)乙丙")
    }

    func testEmbeddedNotesAreCards() async throws {
        let text = "![[工作/會議.md#結論|別名]]\n\n![[靈感]]\n\n![[沒有]]\n\n句中 ![[會議]] 和 [[會議]]\n\n尾"
        let editor = editor(text)
        editor.embed = { Links.embed($0, in: "", of: ["工作/會議.md", "a/靈感.md", "靈感.md"]) }
        editor.embedsChanged()
        try await Task.sleep(for: .milliseconds(50))
        XCTAssertEqual(visible(editor), "別名\n\n靈感\n\n沒有\n\n句中 會議 和 會議\n\n尾")

        func card(at word: String) -> LineStyle.Card? {
            let at = (text as NSString).range(of: word).location
            return (editor.textView.textStorage.attribute(.line, at: at, effectiveRange: nil) as? LineStyle)?.card
        }
        XCTAssertEqual(card(at: "別名"), .note(.found("工作/會議.md")))
        XCTAssertEqual(card(at: "靈感"), .note(.ambiguous(["a/靈感.md", "靈感.md"])))
        XCTAssertEqual(card(at: "沒有"), .note(.missing))
        XCTAssertNil(card(at: "句中"))
        XCTAssertEqual(editor.link(at: 0).flatMap(NoteLink.embed), "工作/會議.md#結論")
        let inline = (text as NSString).range(of: "![[會議]]").location + 4
        XCTAssertEqual(editor.link(at: inline).flatMap(NoteLink.embed), "會議")
        let link = (text as NSString).range(of: " [[會議]]").location + 4
        XCTAssertEqual(editor.link(at: link), "會議")
    }

    func testBlockMove() throws {
        let editor = editor("甲🐈\n\n乙\n")
        let blocks = DayleafCore.blocks(editor.text)
        XCTAssertEqual(blocks.count, 2)
        let last = try XCTUnwrap(blocks.last)
        editor.apply(try XCTUnwrap(DayleafCore.move(editor.text, from: [last.start], to: 0, after: false)))
        XCTAssertEqual(editor.text, "乙\n\n甲🐈\n")
    }

    func testTheIconOfACalloutChangesItsKind() throws {
        let editor = editor("甲\n\n> [!TIP]\n> 丙\n", caret: 0)
        let line = editor.area(of: (editor.text as NSString).range(of: "丙"))
        let tag = editor.area(of: (editor.text as NSString).range(of: "TIP"))
        XCTAssertLessThan(tag.height, 4)
        let icon = CGPoint(x: editor.textView.textContainerInset.left + ListMetrics.quoteWidth + 8, y: line.midY)
        editor.activate(try XCTUnwrap(editor.target(at: icon)))
        XCTAssertEqual(editor.text, "甲\n\n> [!IMPORTANT]\n> 丙\n")
        XCTAssertNil(editor.target(at: CGPoint(x: line.minX + 40, y: line.midY)))
    }

    func testBlockMovesToTheEdgeOfACallout() throws {
        let editor = editor("甲\n\n乙\n\n> [!TIP]\n> 丙\n")
        let blocks = DayleafCore.blocks(editor.text).filter { $0.depth == 0 }
        XCTAssertEqual(blocks.count, 3)
        editor.apply(try XCTUnwrap(
            DayleafCore.move(editor.text, from: [blocks[0].start], to: blocks[2].start, after: false)))
        XCTAssertEqual(editor.text, "乙\n\n甲\n\n> [!TIP]\n> 丙\n")
    }

    func testChosenBlocksAreChangedTogether() throws {
        let editor = editor("甲\n\n- 一\n  - 二\n\n乙🐈\n\n丙\n")
        var takeBack: (@MainActor () -> Void)?
        editor.onNotice = { takeBack = $1 }
        editor.blocks.beginSelection(at: 0)
        XCTAssertTrue(editor.state.isSelecting)
        XCTAssertFalse(editor.textView.canBecomeFirstResponder)
        XCTAssertEqual(editor.state.selectedCount, 1)

        editor.blocks.duplicateSelection()
        XCTAssertEqual(editor.text, "甲\n\n甲\n\n- 一\n  - 二\n\n乙🐈\n\n丙\n")
        // Undo takes back what happened in one go, like between two taps.
        RunLoop.current.run(until: .now.addingTimeInterval(0.05))
        editor.blocks.deleteSelection()
        XCTAssertEqual(editor.text, "甲\n\n- 一\n  - 二\n\n乙🐈\n\n丙\n")
        XCTAssertFalse(editor.state.isSelecting)
        try XCTUnwrap(takeBack)()
        XCTAssertEqual(editor.text, "甲\n\n甲\n\n- 一\n  - 二\n\n乙🐈\n\n丙\n")

        editor.blocks.beginSelection()
        editor.blocks.toggleAll()
        XCTAssertEqual(editor.state.selectedCount, 5)
        editor.blocks.deleteSelection()
        XCTAssertEqual(editor.text.trimmingCharacters(in: .newlines), "")
    }

    func testFormattingKeepsTheBlocksChosen() {
        let editor = editor("甲\n\n乙\n\n丙\n")
        editor.blocks.beginSelection(at: 0)
        editor.blocks.format(.heading2)
        XCTAssertEqual(editor.text, "## 甲\n\n乙\n\n丙\n")
        XCTAssertEqual(editor.state.selectedCount, 1)
        XCTAssertTrue(editor.state.isOn(.heading2))
        editor.blocks.format(.body)
        editor.blocks.toggleAll()
        editor.blocks.format(.quote)
        XCTAssertTrue(editor.state.isOn(.quote), editor.text)
        XCTAssertFalse(editor.state.isOn(.body))
    }

    func testInsertedBlocksStandOnTheirOwn() {
        let editor = editor("甲\n\n乙", caret: 1)
        editor.insertBlock(Insertion.task.template)
        XCTAssertEqual(editor.text, "甲\n\n- [ ] \n\n乙")
        XCTAssertEqual(editor.selection.location, 9)
        editor.insertBlock(Insertion.code.template, atEnd: true)
        XCTAssertTrue(editor.text.hasSuffix("乙\n\n```\n\n```"), editor.text)
    }

    func testChosenBlocksLeaveALink() {
        let editor = editor("甲\n\n乙\n\n丙\n")
        var takeBack: (@MainActor () -> Void)?
        var isUndone = false
        editor.onNotice = { takeBack = $1 }
        editor.blocks.beginSelection(at: 3)
        XCTAssertEqual(editor.blocks.selectedText, "乙")
        editor.blocks.take(leaving: "[[乙]]", notice: "") { isUndone = true }
        XCTAssertEqual(editor.text, "甲\n\n[[乙]]\n\n丙\n")
        XCTAssertEqual(visible(editor), "甲\n\n乙\n\n丙\n")
        let line = editor.textView.textStorage.attribute(.line, at: 3, effectiveRange: nil) as? LineStyle
        XCTAssertEqual(line?.card, .page)
        takeBack?()
        XCTAssertEqual(editor.text, "甲\n\n乙\n\n丙\n")
        XCTAssertTrue(isUndone)
    }

    func testLinksOnTheirOwnLineAreCards() throws {
        let address = "https://www.example.com/a"
        XCTAssertEqual(WebLink(address)?.host, "example.com")
        XCTAssertEqual(WebLink("[頁](\(address))")?.isTitled, true)
        for text in ["見 \(address)", "[頁](貓.md)", "https://example", "[a](\(address)) [b](\(address))"] {
            XCTAssertNil(WebLink(text), text)
        }
        XCTAssertEqual(WebLink.markdown(" A [b]\n c ", address), "[A (b) c](\(address))")

        let editor = editor("甲\n\n[頁](\(address))\n\n\(address)\n\n見 [頁](\(address)) 乙", caret: 0)
        XCTAssertEqual(visible(editor), "甲\n\n頁\n\nexample.com\n\n見 頁 乙")
        XCTAssertEqual(editor.link(at: 5), address)
        // With the caret in it, it is text that can be changed.
        editor.textView.selectedRange = NSRange(location: 5, length: 0)
        XCTAssertTrue(visible(editor).hasPrefix("甲\n\n[頁](\(address))\n"), visible(editor))
    }

    func testAddressesGetTheTitleOfTheirPage() async throws {
        let fetch = LinkPreviews.shared.fetch
        defer { LinkPreviews.shared.fetch = fetch }
        LinkPreviews.shared.fetch = { _ in
            let data = LPLinkMetadata()
            data.title = "一頁"
            return data
        }
        let address = "https://example.com/a"
        let editor = editor("甲\n\n\(address)\n\n乙", caret: 3 + address.utf16.count + 3)
        editor.addTitle(to: address)
        for _ in 0..<50 where !editor.text.contains("一頁") { try await Task.sleep(for: .milliseconds(20)) }
        XCTAssertEqual(editor.text, "甲\n\n[一頁](\(address))\n\n乙")
        XCTAssertEqual(editor.selection.location, editor.text.utf16.count)
        editor.textView.undoManager?.undo()
        XCTAssertEqual(editor.text, "甲\n\n\(address)\n\n乙")
    }

    func testIndentingKeepsTheCaretInItsItem() {
        let editor = editor("甲\n\n- 一\n- 二", caret: 1)
        editor.textView.selectedRange = NSRange(location: 9, length: 0)
        editor.perform(.indent)
        XCTAssertEqual(editor.text, "甲\n\n- 一\n  - 二")
        XCTAssertEqual(editor.selection.location, 11)
        editor.perform(.outdent)
        XCTAssertEqual(editor.text, "甲\n\n- 一\n- 二")
    }

    func testListsAtTheCaretCompleteWhatIsTyped() {
        let editor = editor("", caret: 0)
        editor.suggestions.notes = { [Note(id: "貓.md", excerpt: "", modified: .now)] }
        editor.textView.becomeFirstResponder()
        type("/h2", into: editor)
        XCTAssertTrue(editor.suggestions.isOpen)
        type("\n", into: editor)
        XCTAssertEqual(editor.text, "## ")
        XCTAssertFalse(editor.suggestions.isOpen)
        type("見 [[貓", into: editor)
        XCTAssertTrue(editor.suggestions.accept())
        XCTAssertEqual(editor.text, "## 見 [[貓]]")
        type(" 1/2", into: editor)
        XCTAssertFalse(editor.suggestions.isOpen)
        type(" /", into: editor)
        XCTAssertTrue(editor.suggestions.isOpen)
        editor.suggestions.dismiss()
        type("t", into: editor)
        XCTAssertFalse(editor.suggestions.isOpen)
    }

    func testMarksAreHiddenUntilTheCaretTouchesThem() {
        let editor = editor("# 標題\n\n這是**粗體**字\n")
        XCTAssertEqual(visible(editor), "標題\n\n這是粗體字\n")
        editor.textView.becomeFirstResponder()
        editor.textView.selectedRange = NSRange(location: 11, length: 0)
        XCTAssertEqual(visible(editor), "標題\n\n這是**粗體**字\n")
        editor.textView.selectedRange = NSRange(location: 3, length: 0)
        XCTAssertEqual(visible(editor), "標題\n\n這是粗體字\n")
    }

    func testTypingMarkdownFormatsIt() {
        let editor = editor("", caret: 0)
        type("# 標題\n- 一\n二\n\n內文", into: editor)
        XCTAssertEqual(editor.text, "# 標題\n\n- 一\n- 二\n\n內文")
        XCTAssertEqual(visible(editor), "標題\n\n一\n二\n\n內文")
        editor.textView.selectedRange = NSRange(location: 2, length: 0)
        replaceSelection(in: editor, with: "")
        XCTAssertTrue(editor.text.hasPrefix("標題"), editor.text)
    }

    func testCompositionIsNotInterrupted() {
        let editor = editor("**字**", caret: 5)
        editor.textView.setMarkedText("ㄇㄠ", selectedRange: NSRange(location: 2, length: 0))
        XCTAssertNotNil(editor.textView.markedTextRange)
        editor.textView.setMarkedText("貓", selectedRange: NSRange(location: 1, length: 0))
        XCTAssertNotNil(editor.textView.markedTextRange, "styling must not end the composition")
        editor.textView.unmarkText()
        XCTAssertEqual(editor.text, "**字**貓")
        editor.textView.selectedRange = NSRange(location: 6, length: 0)
        XCTAssertEqual(visible(editor), "字貓")
    }

    /// Styling only what changed must look the same as styling everything.
    func testIncrementalStylingMatchesAFreshStart() {
        let editor = editor("# 甲\n\n段落 **粗** 字\n\n- 一\n- [x] 二\n\n> 引\n\n```\ncode\n```\n\n尾", caret: 0)
        let edits = ["\n", "*", "**", "`", "```\n", "- ", "> ", "[", "](a)", "# ", "字", "", "", ""]
        var random = SeededGenerator()
        for step in 0..<300 {
            let length = editor.text.utf16.count
            let start = Int.random(in: 0...length, using: &random)
            let range = NSRange(location: start, length: Int.random(in: 0...min(4, length - start), using: &random))
            let new = edits.randomElement(using: &random)!
            editor.textView.selectedRange = range
            replaceSelection(in: editor, with: new)
            let fresh = NoteEditor()
            fresh.load(editor.text)
            editor.textView.resignFirstResponder()
            XCTAssertEqual(visible(editor), visible(fresh), "step \(step): \(editor.text.debugDescription)")
            XCTAssertEqual(lines(editor), lines(fresh), "step \(step): \(editor.text.debugDescription)")
            editor.textView.becomeFirstResponder()
        }
    }

    /// Makes the same edits in every run (SplitMix64).
    private struct SeededGenerator: RandomNumberGenerator {
        private var state: UInt64 = 20_261_220

        mutating func next() -> UInt64 {
            state &+= 0x9E37_79B9_7F4A_7C15
            var z = state
            z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
            z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
            return z ^ (z >> 31)
        }
    }

    private func lines(_ editor: NoteEditor) -> [String] {
        let storage = editor.textView.textStorage
        var found: [String] = []
        storage.mutableString.enumerateSubstrings(
            in: NSRange(location: 0, length: storage.length), options: [.byParagraphs, .substringNotRequired]
        ) { _, _, range, _ in
            guard range.length > 0,
                let line = storage.attribute(.line, at: range.location, effectiveRange: nil) as? LineStyle
            else { return }
            found.append(
                "\(range.location) \(line.height) \(line.before) \(line.indent) \(line.quoteDepth) "
                    + "\(String(describing: line.marker)) \(String(describing: line.code?.rawValue))")
        }
        return found
    }

    func testLatinAndChineseLinesAreEquallyTall() {
        let editor = editor("plain text\n\n中文字\n\n混排 mixed\n")
        let layout = editor.textView.layoutManager
        layout.ensureLayout(for: editor.textView.textContainer)
        let text = editor.text as NSString
        let heights = ["plain", "中文", "混排"].map {
            layout.lineFragmentRect(
                forGlyphAt: layout.glyphIndexForCharacter(at: text.range(of: $0).location),
                effectiveRange: nil
            ).height
        }
        XCTAssertEqual(Set(heights).count, 1, "\(heights)")
    }

    func testCheckboxTapTogglesTheTask() throws {
        let editor = editor("- [ ] 買貓砂\n")
        editor.textView.layoutIfNeeded()
        let inset = editor.textView.textContainerInset
        let target = editor.target(at: CGPoint(x: inset.left + 12, y: inset.top + 14))
        guard case .task = target else { return XCTFail("\(String(describing: target))") }
        editor.activate(try XCTUnwrap(target))
        XCTAssertEqual(editor.text, "- [x] 買貓砂\n")
        XCTAssertFalse(editor.textView.isFirstResponder)
    }

    func testUndoRestoresTextAndStyle() {
        let editor = editor("字", caret: 1)
        editor.textView.selectedRange = NSRange(location: 0, length: 1)
        editor.perform(.bold)
        XCTAssertEqual(editor.text, "**字**")
        editor.textView.undoManager?.undo()
        XCTAssertEqual(editor.text, "字")
        XCTAssertEqual(visible(editor), "字")
    }

    func testExternalUpdateKeepsTheCaret() {
        let editor = editor("一\n\n二🐈", caret: 5)
        editor.update(to: "一 A\n\n二🐈")
        XCTAssertEqual(editor.selection, NSRange(location: 7, length: 0))
        editor.update(to: "一 A\n\n二🐕")
        XCTAssertEqual(editor.text, "一 A\n\n二🐕")
    }

    func testPropertiesAreChangedWithoutMovingTheCaret() throws {
        let text = "---\na: 1 # one\nx: {y: !z 2}\n---\n\n貓🐈咪"
        let properties = DayleafCore.properties(text)
        XCTAssertEqual(properties.fields.map(\.kind), [.number, .text])
        XCTAssertEqual(properties.fields.map(\.editable), [true, false])
        try Vault.write(Data(text.utf8), to: "屬性.md")
        let document = NoteDocument(path: "屬性.md")
        document.editor.textView.selectedRange = NSRange(location: text.utf16.count - 1, length: 0)
        XCTAssertTrue(document.change(.set(properties.fields[0], "250")))
        XCTAssertFalse(document.change(.set(properties.fields[0], "x")))
        XCTAssertFalse(document.change(.add("x", .text)))
        XCTAssertEqual(document.editor.text, text.replacingOccurrences(of: "a: 1", with: "a: 250"))
        XCTAssertEqual(document.editor.selection.location, document.editor.text.utf16.count - 1)
        XCTAssertTrue(document.save())
        for kind in NoteProperties.Kind.addable { XCTAssertTrue(document.change(.add("new \(kind)", kind)), "\(kind)") }
        for field in DayleafCore.properties(document.editor.text).fields { XCTAssertTrue(document.change(.remove(field)), field.name) }
        XCTAssertEqual(document.editor.text, "貓🐈咪")
        document.editor.textView.undoManager?.undo()
        XCTAssertNotEqual(document.editor.text, "貓🐈咪")
    }

    func testFindingAndReplacingSkipsCollapsedText() {
        let text = "看到 secret 了\n\n![圖](assets/secret.png)\n\n[連結](https://secret.example)\n\n# 標題"
        let editor = editor(text, caret: 0)
        let matches = editor.textView.visibleMatches(for: "secret")
        XCTAssertEqual(matches.count, 1)
        let found = (text as NSString).substring(with: matches[0])
        XCTAssertEqual(found, "secret")
        XCTAssertEqual(matches[0].location, (text as NSString).range(of: "secret").location)
        // Collapsed heading prefix is never matched either.
        XCTAssertTrue(editor.textView.visibleMatches(for: "# ").isEmpty)

        editor.textView.replaceVisibleMatches(for: "secret", with: "秘密")
        let expected = "看到 秘密 了\n\n![圖](assets/secret.png)\n\n[連結](https://secret.example)\n\n# 標題"
        XCTAssertEqual(editor.text, expected)
        editor.textView.undoManager?.undo()
        XCTAssertEqual(editor.text, text)
    }

    func testLongNotesStayFast() {
        let chapter = "## 第一章\n\n" + String(repeating: "雨下了**整整**一個禮拜，街燈把水窪照成鏡子。", count: 12) + "\n\n"
        let editor = editor(String(repeating: chapter, count: 400), caret: 120_000)
        XCTAssertGreaterThan(editor.text.utf16.count, 100_000)
        let start = ContinuousClock.now
        for _ in 0..<20 { editor.textView.insertText("字") }
        let each = (ContinuousClock.now - start) / 20
        print("typing in a long note: \(each) per character")
        XCTAssertLessThan(each, .milliseconds(60))
    }
}
