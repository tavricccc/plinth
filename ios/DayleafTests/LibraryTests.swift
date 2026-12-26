import LinkPresentation
import XCTest

@testable import Dayleaf

@MainActor
final class LibraryTests: XCTestCase {
    private let library = Library()

    override func setUp() async throws {
        let files = FileManager.default
        for folder in [Vault.root, Vault.support] {
            for name in (try? files.contentsOfDirectory(atPath: folder.path)) ?? [] {
                try files.removeItem(at: folder.appending(path: name))
            }
        }
        library.folder = nil
        for file in library.localFiles { library.forget(file) }
        for path in library.pinned { library.togglePin(path) }
    }

    /// Reading the files takes a moment, in which something may be deleted.
    func testDeletedNotesDoNotComeBack() async throws {
        for i in 0..<80 { try Vault.write(Data("# 筆記\(i)\n\n內容".utf8), to: "筆記\(i).md") }
        await library.refresh()
        for i in 0..<20 {
            // The files changed, so that all of them are read again.
            for j in 0..<80 where j >= i { try Vault.write(Data("# 筆記\(j)\n\n內容\(i)".utf8), to: "筆記\(j).md") }
            let reading = Task { await library.refresh() }
            try await Task.sleep(for: .milliseconds(i))
            library.delete("筆記\(i).md")
            await reading.value
            XCTAssertFalse(library.notes.contains { $0.id == "筆記\(i).md" })
        }
        XCTAssertEqual(library.notes.count, 60)
    }

    /// A font file becomes one of the fonts to choose from, and goes away again.
    func testOwnFonts() throws {
        defer { Typeface.current = .builtIn }
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "DayleafTest", withExtension: "ttf"))
        let added = try FontFiles.add(file)
        XCTAssertEqual(added.id, "Dayleaf Test")
        XCTAssertTrue(added.isChinese)
        XCTAssertTrue(added.lacksBold)
        XCTAssertEqual(FontFiles.families, ["Dayleaf Test"])
        Typeface.current = added
        XCTAssertEqual(UIFont.document(17, bold: true).fontName, "DayleafTest-Regular")
        // The same file again takes the place of the first.
        XCTAssertEqual(try FontFiles.add(file), added)
        XCTAssertEqual(FontFiles.families, ["Dayleaf Test"])
        XCTAssertFalse(Typeface.installed().contains { $0.id == added.id })

        try FontFiles.remove(added)
        XCTAssertEqual(FontFiles.families, [])
        XCTAssertNil(Typeface.with(id: added.id))
        XCTAssertThrowsError(try FontFiles.add(outside("not a font", "broken.ttf")))
        XCTAssertEqual(FontFiles.families, [])
    }

    func testFontsOfTheSystem() throws {
        let installed = Typeface.installed()
        let georgia = try XCTUnwrap(installed.first { $0.id == "Georgia" })
        XCTAssertFalse(georgia.isChinese)
        XCTAssertEqual(georgia.font(17).fontName, "Georgia")
        XCTAssertEqual(georgia.font(17, bold: true).fontName, "Georgia-Bold")
        XCTAssertEqual(installed.first { $0.id == "PingFang TC" }?.isChinese, true)
        XCTAssertFalse(installed.contains { $0.id == "Apple Color Emoji" || $0.id == "Zapf Dingbats" })
        XCTAssertEqual(Typeface.system.font(17), UIFont.systemFont(ofSize: 17))
        XCTAssertFalse(installed.contains { $0.id.contains("Han Rounded") || $0.id == "Swei Inter" })
    }

    /// The default writes letters in the round font of the system and Chinese in one that matches.
    func testBundledFonts() {
        func face(_ text: String, bold: Bool) -> String {
            let font = Typeface.builtIn.font(17, bold: bold) as CTFont
            let range = CFRange(location: 0, length: text.utf16.count)
            return CTFontCopyPostScriptName(CTFontCreateForString(font, text as CFString, range)) as String
        }
        XCTAssertEqual(face("中", bold: false), "DayleafHanRounded-Regular")
        XCTAssertEqual(face("中", bold: true), "DayleafHanRounded-Bold")
        XCTAssertFalse(face("a", bold: false).contains("Dayleaf"))
        // Punctuation is as wide as any other character.
        let text = NSAttributedString(string: "項目，長到。", attributes: [.font: Typeface.builtIn.font(20)])
        XCTAssertEqual(text.size().width, 120, accuracy: 0.5)
        XCTAssertNotEqual(Typeface.builtIn.font(17).fontName, Typeface.system.font(17).fontName)
        XCTAssertEqual(Typeface.with(id: "Swei Inter")?.font(17, bold: true).fontName, "SweiInter-Bold")
    }

    func testFolderIcons() {
        XCTAssertEqual(library.icon(of: "日記"), .diary)
        XCTAssertEqual(library.icon(of: "小說"), .folder)
        library.setIcon(.star, of: "小說")
        XCTAssertEqual(library.icon(of: "小說"), .star)
        UserDefaults.standard.removeObject(forKey: "folderIcons")
    }

    /// A file that does not belong to the vault.
    private func outside(_ text: String, _ name: String) throws -> URL {
        let folder = URL.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let url = folder.appending(path: name)
        try Data(text.utf8).write(to: url)
        return url
    }

    private func write(_ text: String, _ path: String) throws { try Vault.write(Data(text.utf8), to: path) }
    private func read(_ path: String) -> String? { try? String(contentsOf: Vault.url(path), encoding: .utf8) }
    private var files: [String] {
        (FileManager.default.enumerator(atPath: Vault.root.path)?.compactMap { $0 as? String } ?? [])
            .map(\.precomposedStringWithCanonicalMapping).filter { !$0.hasPrefix(".dayleaf") && $0.contains(".") }.sorted()
    }

    func testNewNotesAreNamedAfterTheirFirstLineAndEmptyOnesDisappear() throws {
        library.create()
        XCTAssertEqual(files, ["未命名.md"])
        library.close()
        XCTAssertEqual(files, [])
        library.create()
        library.document?.editor.textView.insertText("雨夜: 第一稿")
        library.close()
        XCTAssertEqual(files, ["雨夜 第一稿.md"])
        XCTAssertEqual(read("雨夜 第一稿.md"), "# 雨夜: 第一稿")
    }

    func testBlocksGoToOtherNotesAndComeBack() async throws {
        try write("一\n\n二\n\n- [ ] 三\n\n![](assets/x.png)\n", "a/甲.md")
        try write("png", "a/assets/x.png")
        try write("- 舊", "乙.md")
        await library.refresh()
        let made = try XCTUnwrap(library.makeNote("二", in: "a"))
        XCTAssertEqual(read("a/二.md"), "二\n")
        XCTAssertEqual(Links.markdown(to: made.path, in: library.notes.map(\.id)), "[[二]]")
        made.undo()
        XCTAssertNil(read("a/二.md"))

        let undo = try XCTUnwrap(library.append("- [ ] 三", to: "乙.md"))
        XCTAssertEqual(read("乙.md"), "- 舊\n- [ ] 三\n")
        undo()
        XCTAssertEqual(read("乙.md"), "- 舊")
        XCTAssertEqual(Links.adjusted("![](assets/x.png)", from: "a", to: ""), "![](a/assets/x.png)")
        XCTAssertEqual("  - 一\n    - 二".dedented, "- 一\n  - 二")
    }

    func testPagesAreListedButNeverWritten() async throws {
        let html = "<title>報告</title>\r\n<style>p{}</style><p onclick='f()'>內容 <a href='b.html'>乙</a></p>\n- [ ] 不是待辦<script>秘密()</script>"
        try write(html, "a/報告.html")
        try write("[[報告]]", "甲.md")
        await library.refresh()
        let page = try XCTUnwrap(library.notes.first { $0.isPage })
        XCTAssertEqual(page.name, "報告")
        XCTAssertTrue(page.excerpt.hasPrefix("內容 乙"))
        XCTAssertTrue(library.todos.isEmpty)
        let hits = await library.search("秘密")
        XCTAssertTrue(hits.isEmpty)
        // Links by name mean notes.
        XCTAssertNil(Links.resolve("報告", from: "甲.md", in: library.notes.map(\.id)))
        XCTAssertEqual(Links.resolve("a/報告.html", from: "甲.md", in: library.notes.map(\.id)), "a/報告.html")

        library.open("a/報告.html")
        XCTAssertEqual(library.document?.isPage, true)
        XCTAssertEqual(library.document?.editor.spans, [])
        library.close()
        XCTAssertEqual(read("a/報告.html"), html)
        library.move("a/報告.html", to: "")
        XCTAssertEqual(read("報告.html"), html)
    }

    func testEmbedsTakeTheOnlyNoteOfThatName() {
        let notes = ["a/甲.md", "a/乙.md", "乙.md", "a/b/丙.md", "a/丁.markdown", "é.md"]
        XCTAssertEqual(Links.embed("甲", in: "", of: notes), .found("a/甲.md"))
        XCTAssertEqual(Links.embed("甲.md#一", in: "x", of: notes), .found("a/甲.md"))
        XCTAssertEqual(Links.embed("乙", in: "a", of: notes), .ambiguous(["a/乙.md", "乙.md"]))
        XCTAssertEqual(Links.embed("a/乙", in: "", of: notes), .found("a/乙.md"))
        XCTAssertEqual(Links.embed("./乙", in: "a", of: notes), .found("a/乙.md"))
        XCTAssertEqual(Links.embed("../甲", in: "a/b", of: notes), .found("a/甲.md"))
        XCTAssertEqual(Links.embed("../../../甲", in: "a/b", of: notes), .missing)
        XCTAssertEqual(Links.embed("b/丙", in: "a", of: notes), .missing)
        XCTAssertEqual(Links.embed("a/丁", in: "", of: notes), .found("a/丁.markdown"))
        XCTAssertEqual(Links.embed("e\u{0301}", in: "", of: notes), .found("é.md"))
        XCTAssertEqual(Links.embed("丁", in: "", of: notes), .found("a/丁.markdown"))
        XCTAssertEqual(Links.embed("戊", in: "", of: notes), .missing)
        XCTAssertEqual(NoteEmbed.found("a/甲.md").detail, "a")
        XCTAssertNil(NoteEmbed.found("乙.md").detail)
        XCTAssertEqual(NoteEmbed.missing.detail, "找不到這則筆記")
        XCTAssertEqual(NoteEmbed.ambiguous(["a/乙.md", "乙.md"]).detail, "有 2 則同名筆記")
        // Self-embeds resolve to the note itself without recursing.
        XCTAssertEqual(Links.embed("a/甲", in: "a", of: notes), .found("a/甲.md"))
        XCTAssertEqual(Vault.path(of: Vault.url("a/b")), "a/b")
        XCTAssertEqual(Vault.path(of: Vault.root), "")
    }

    func testTasksOfAllNotesAreTickedOff() async throws {
        try write("\u{FEFF}# 題🐈\r\n\r\n- [ ] 買**貓砂**\r\n- [x] 好了\r\n- [ ] \r\n", "a.md")
        library.addTasks("澆花")
        await library.refresh()
        let open = library.todos.filter { !$0.isDone }
        XCTAssertEqual(open.map(\.text), ["澆花", "買貓砂"])
        let task = try XCTUnwrap(open.last)
        library.toggle(task)
        // Bytes, as reading a string leaves out the mark at the start.
        XCTAssertEqual(
            try Data(contentsOf: Vault.url("a.md")),
            Data("\u{FEFF}# 題🐈\r\n\r\n- [x] 買**貓砂**\r\n- [x] 好了\r\n- [ ] \r\n".utf8))
        library.toggle(task)
        XCTAssertTrue(read("a.md")?.contains("- [ ] 買") == true)
        try write("全部改掉了，這裡沒有待辦\n\n", "a.md")
        library.toggle(task)
        XCTAssertEqual(read("a.md"), "全部改掉了，這裡沒有待辦\n\n")
    }

    func testTasksHaveDatesAndTags() async throws {
        let monday = try XCTUnwrap(Day.date(from: "2026-12-21"))
        let friday = Day.adding(4, to: monday)
        library.addTasks("買**禮物** @2026-12-25 #生活 a#b #12\n\n 讀書 ", tags: ["學校"])
        XCTAssertEqual(
            read("待辦.md"), "- [ ] 買**禮物** a#b #12 #生活 #學校 @2026-12-25\n- [ ] 讀書 #學校\n")
        try write("- [ ] 寫在日記裡\n- [x] 好了 @2026-12-21\n", "日記/2026-12-20.md")
        await library.refresh()
        XCTAssertEqual(library.tags, ["學校", "生活"])
        let gift = try XCTUnwrap(library.todos.first)
        XCTAssertEqual(gift.text, "買禮物 a#b #12")
        XCTAssertEqual(gift.day, friday)
        // Today has what is left from yesterday; what is done stays on its own day.
        XCTAssertEqual(library.todos.due(on: monday, now: monday).map(\.text), ["寫在日記裡", "好了"])
        XCTAssertEqual(library.todos.due(on: friday, now: monday).map(\.text), ["買禮物 a#b #12"])

        library.change(gift, body: gift.body, tags: [], day: nil)
        XCTAssertEqual(read("待辦.md")?.hasPrefix("- [ ] 買**禮物** a#b #12\n"), true)
        await library.refresh()
        let last = try XCTUnwrap(library.todos.first { $0.text == "讀書" })
        library.delete(last)
        XCTAssertEqual(read("待辦.md"), "- [ ] 買**禮物** a#b #12\n")
        library.notice?.undo?()
        XCTAssertEqual(read("待辦.md"), "- [ ] 買**禮物** a#b #12\n- [ ] 讀書 #學校\n")
        // In the diary, the day goes without saying.
        let written = try XCTUnwrap(library.todos.first { $0.text == "寫在日記裡" })
        library.change(written, body: "改過", tags: ["生活"], day: written.day)
        XCTAssertEqual(read("日記/2026-12-20.md"), "- [ ] 改過 #生活\n- [x] 好了 @2026-12-21\n")
    }

    /// The same lines as in the test of `crates/dayleaf-markdown/src/todos.rs`.
    func testTagsAndDatesAreReadInAnyOrder() throws {
        let day = try XCTUnwrap(Day.date(from: "2026-12-24"))
        for line in [
            "買貓砂 #家務 @2026-12-24", "買貓砂 @2026-12-24 #家務", "買貓砂 #家務 📅 2026-12-24", "買貓砂 📅 2026-12-24 #家務",
            "📅 2026-12-24 #家務 買貓砂", "買貓砂 📅2026-12-24 #家務", "買貓砂 📅\u{FE0F} 2026-12-24 #家務",
        ] {
            let todo = try XCTUnwrap(Todo.all(in: "- [ ] \(line)\n", of: "a.md").first, line)
            XCTAssertEqual(todo.body, "買貓砂", line)
            XCTAssertEqual(todo.tags, ["家務"], line)
            XCTAssertEqual(todo.day, day, line)
            // What is no part of the text steps back in the note.
            let faded = Todo.tokens(in: line).map { String(line[$0]) }
            XCTAssertEqual(faded.count, 2, line)
            XCTAssertEqual(Set(faded.joined(separator: " ").split(separator: " ")), Set(line.split(separator: " ")).subtracting(["買貓砂"]))
        }
        // Without a date the sign is ordinary text.
        for line in ["看 📅 行事曆", "看 📅", "看 📅 2026-13-01", "看 @2026-13-01"] {
            let todo = try XCTUnwrap(Todo.all(in: "- [ ] \(line)\n", of: "a.md").first)
            XCTAssertEqual(todo.body, line)
            XCTAssertNil(todo.day)
            XCTAssertTrue(Todo.tokens(in: line).isEmpty)
        }
    }

    func testADateKeepsItsForm() async throws {
        try write(
            "- [ ] 甲 📅 2026-12-24 #家務\n- [ ] 乙 #家務 📅2026-12-24\n- [ ] 丙 @2026-12-24 #家務\n- [ ] 丁 #家務\n", "a.md")
        await library.refresh()
        let day = try XCTUnwrap(Day.date(from: "2027-01-02"))
        for name in ["甲", "乙", "丙", "丁"] {
            let todo = try XCTUnwrap(library.todos.first { $0.text == name })
            library.change(todo, body: todo.body, tags: todo.tags, day: day)
        }
        XCTAssertEqual(
            read("a.md"),
            "- [ ] 甲 📅 2027-01-02 #家務\n- [ ] 乙 #家務 📅2027-01-02\n- [ ] 丙 @2027-01-02 #家務\n- [ ] 丁 #家務 @2027-01-02\n")
        await library.refresh()
        let first = try XCTUnwrap(library.todos.first { $0.text == "甲" })
        library.change(first, body: "甲甲", tags: ["家務", "急"], day: day)
        XCTAssertEqual(read("a.md")?.hasPrefix("- [ ] 甲甲 #家務 #急 📅 2027-01-02\n"), true)
        await library.refresh()
        let last = try XCTUnwrap(library.todos.first { $0.text == "乙" })
        library.change(last, body: last.body, tags: last.tags, day: nil)
        XCTAssertEqual(read("a.md")?.contains("- [ ] 乙 #家務\n"), true)
    }

    func testWordsForDays() throws {
        let monday = try XCTUnwrap(Day.date(from: "2026-12-21"))
        XCTAssertEqual(
            [-2, -1, 0, 1, 3, 7].map { Day.label(of: Day.adding($0, to: monday), now: monday) },
            ["12月19日", "昨天", "今天", "明天", "星期四", "12月28日"])
        for (offset, next) in [(-1, 0), (0, 7), (1, 7), (5, 7)] {
            XCTAssertEqual(Day.nextMonday(after: Day.adding(offset, to: monday)), Day.adding(next, to: monday))
        }
        XCTAssertEqual(Day.label(of: Day.adding(2, to: monday), now: monday), "後天")
        XCTAssertEqual(Day.time(of: monday.addingTimeInterval(14 * 3600 + 5 * 60)), "14:05")
        XCTAssertEqual(Todo.tag(from: " #新 專案 "), "新-專案")
        XCTAssertNil(Todo.tag(from: "#12"))
    }

    func testThoughtsGoWhereTheyBelong() async throws {
        let capture = Capture(library: library)
        capture.text = ""
        let today = Day.path(for: .now, .thoughts)
        try write("早上的日記。", Day.path(for: .now))
        capture.open()
        XCTAssertEqual(capture.mode, .day)
        capture.text = "走廊的聲音"
        capture.send()
        XCTAssertFalse(capture.isOpen)
        XCTAssertNotNil(read(today)?.wholeMatch(of: /\d\d:\d\d 走廊的聲音\n/), read(today) ?? "")
        XCTAssertEqual(read(Day.path(for: .now)), "早上的日記。")
        library.notice?.undo?()
        XCTAssertNil(read(today))

        library.go(to: .tasks)
        capture.open()
        capture.text = "背稿"
        capture.day = Day.date(from: "2030-01-02")
        capture.send(goesOn: true)
        XCTAssertTrue(capture.isOpen)
        XCTAssertEqual(capture.text, "")
        capture.close()
        XCTAssertEqual(read("待辦.md"), "- [ ] 背稿 @2030-01-02\n")

        // What was begun is still there after a task was changed, and after the app was closed.
        capture.text = "寫到一半"
        await library.refresh()
        capture.open(try XCTUnwrap(library.todos.first))
        XCTAssertEqual(capture.text, "背稿")
        capture.text = "背講稿"
        capture.day = nil
        capture.send()
        XCTAssertEqual(read("待辦.md"), "- [ ] 背講稿\n")
        XCTAssertEqual(capture.text, "寫到一半")
        XCTAssertEqual(Capture(library: library).text, "寫到一半")

        capture.mode = .note
        capture.text = "片名\n第一段"
        capture.send()
        XCTAssertEqual(read("片名.md"), "# 片名\n\n第一段\n")
    }

    func testANewNoteInTheDiaryIsTheOneOfToday() throws {
        let today = Day.path(for: .now)
        library.tab = .notes
        library.create(in: Day.Part.diary.folder)
        XCTAssertEqual(library.tab, .today)
        XCTAssertNil(library.document)
        XCTAssertEqual(library.current?.path, today)
        XCTAssertEqual(library.current?.editor.wantsFocus, true)
        library.current?.editor.textView.insertText("早上")
        library.save()

        // The panel writes there too, while the diary is on screen.
        let capture = Capture(library: library)
        library.open(folder: Day.Part.diary.folder)
        XCTAssertEqual(capture.title(of: .note), "日記")
        capture.open(.note)
        capture.text = "下午"
        capture.send()
        XCTAssertEqual(read(today), "早上\n\n下午\n")
        XCTAssertEqual(library.notice?.text, "已放進日記")
        XCTAssertEqual(files.filter { !$0.hasPrefix("日記/") }, [])
        capture.open(.note)
        capture.text = "晚上"
        capture.expand()
        XCTAssertEqual(library.current?.path, today)
        XCTAssertEqual(library.current?.editor.text, "早上\n\n下午\n\n晚上\n")
        XCTAssertEqual(library.current?.editor.textView.selectedRange.location, "早上\n\n下午\n\n晚上\n".utf16.count)

        library.open(folder: nil)
        XCTAssertEqual(capture.title(of: .note), "新筆記")
    }

    func testTemplatesKeepTheDraftAndUseTheFolderOnScreen() async throws {
        UserDefaults.standard.removeObject(forKey: "recentTemplates")
        try write("# 週會 {{date}}\n\n- [ ] 準備\n", "templates/週會.md")
        try write("a", "工作/a.md")
        await library.refresh()
        XCTAssertEqual(library.todos, [])
        XCTAssertEqual(Capture.templates.map(\.name).prefix(2), ["週會", "每日筆記"])

        library.tab = .notes
        let capture = Capture(library: library)
        capture.open(.note)
        capture.text = "寫到一半"
        library.folder = "工作"
        capture.start(from: try XCTUnwrap(Capture.templates.first { $0.name == "會議記錄" }))
        XCTAssertFalse(capture.isOpen)
        XCTAssertEqual(capture.text, "寫到一半")
        XCTAssertEqual(library.document?.path, "工作/未命名.md")
        XCTAssertEqual(library.document?.editor.text.hasPrefix("# 會議記錄 · \(Day.stamp(of: .now))\n"), true)
        XCTAssertEqual(Capture.templates.first?.name, "會議記錄")
        library.close()
        XCTAssertNotNil(read("工作/會議記錄 · \(Day.stamp(of: .now)).md"))

        // The next note goes into the folder on screen, too.
        library.folder = nil
        capture.open(.note)
        XCTAssertEqual(capture.folder, "")
        library.folder = "工作"
        capture.send()
        XCTAssertEqual(read("工作/寫到一半.md"), "# 寫到一半\n")

        // An empty note in the diary is a note of its own.
        library.folder = "日記"
        capture.open(.note)
        capture.start(from: nil)
        XCTAssertEqual(library.document?.path, "日記/未命名.md")
        library.close()
        XCTAssertNil(read("日記/未命名.md"))
        XCTAssertEqual(read("templates/週會.md"), "# 週會 {{date}}\n\n- [ ] 準備\n")
    }

    func testTemplatesHandleDeletionDatesAndNameCollisions() async throws {
        UserDefaults.standard.removeObject(forKey: "recentTemplates")
        let today = Day.stamp(of: .now)
        try write("# {{title}} {{date}}\n", "templates/Q&A (2026) v1.2.md")
        try write("# 舊內容\n", "工作/Q&A (2026) v1.2 \(today).md")
        await library.refresh()

        let custom = try XCTUnwrap(Capture.templates.first { $0.name == "Q&A (2026) v1.2" })
        XCTAssertEqual(custom.text, "# Q&A (2026) v1.2 \(today)\n")

        library.tab = .notes
        let capture = Capture(library: library)
        capture.open(.note)
        library.folder = "工作"
        capture.start(from: custom)
        library.close()
        XCTAssertEqual(read("工作/Q&A (2026) v1.2 \(today).md"), "# 舊內容\n")
        XCTAssertEqual(read("工作/Q&A (2026) v1.2 \(today) 2.md"), "# Q&A (2026) v1.2 \(today)\n")

        // Deleted custom template disappears immediately from the list.
        try FileManager.default.removeItem(at: Vault.url("templates/Q&A (2026) v1.2.md"))
        XCTAssertNil(Capture.templates.first { $0.name == "Q&A (2026) v1.2" })
    }

    func testShortcutsWriteWithoutOpeningTheApp() async throws {
        let previous = Entry.library
        defer { Entry.library = previous }
        Entry.library = library
        let thought = AddThoughtIntent()
        thought.text = "走廊的聲音"
        _ = try await thought.perform()
        let task = AddTaskIntent()
        (task.text, task.day) = ("買牛奶", Day.date(from: "2026-12-23"))
        _ = try await task.perform()
        XCTAssertEqual(read(Day.path(for: .now, .thoughts))?.contains(" 走廊的聲音"), true)
        XCTAssertEqual(read(Todo.inbox)?.contains("- [ ] 買牛奶 @2026-12-23"), true)
    }

    func testThoughtsAreTakenApart() {
        let text = "沒有時間的\n\n09:05 第一則\n10:00 還是第一則\n\n第二段\n\n14:20 https://example.com/a\n"
        let thoughts = Thought.all(in: text, of: "a.md")
        XCTAssertEqual(thoughts.map(\.time), [nil, "09:05", "14:20"])
        XCTAssertEqual(
            thoughts.map(\.text), ["沒有時間的", "第一則\n10:00 還是第一則\n\n第二段", "https://example.com/a"])
        XCTAssertEqual((text as NSString).substring(with: thoughts[2].range), "14:20 https://example.com/a")
        XCTAssertEqual(Thought.all(in: "\n09:05 \n", of: "a.md"), [])
    }

    func testThoughtsAreSortedOut() async throws {
        let day = try XCTUnwrap(Day.date(from: "2026-02-03"))
        let (path, diary) = (Day.path(for: day, .thoughts), Day.path(for: day))
        let text = "09:05 走廊的聲音\n\n10:00 借展示櫃\n問老師\n\n14:20 走廊的聲音\n"
        try write(text, path)
        await library.refresh()
        var thoughts = library.thoughts(on: day)
        XCTAssertEqual(library.writtenDays, [day])

        library.change(thoughts[2], text: "腳步聲")
        XCTAssertEqual(read(path), text.replacing("14:20 走廊的聲音", with: "14:20 腳步聲"))
        await library.refresh()
        thoughts = library.thoughts(on: day)

        library.moveToDiary(thoughts[0], of: day)
        XCTAssertEqual(read(diary), "走廊的聲音\n")
        XCTAssertEqual(read(path), "10:00 借展示櫃\n問老師\n\n14:20 腳步聲\n")
        library.notice?.undo?()
        XCTAssertNil(read(diary))
        XCTAssertEqual(read(path), "09:05 走廊的聲音\n\n10:00 借展示櫃\n問老師\n\n14:20 腳步聲\n")

        library.makeTask(of: thoughts[1])
        XCTAssertEqual(read(Todo.inbox), "- [ ] 借展示櫃 問老師\n")
        library.delete(thoughts[0])
        XCTAssertEqual(read(path), "14:20 腳步聲\n")
        // Nothing is left behind by the last one, and it comes back, too.
        library.delete(thoughts[2])
        XCTAssertNil(read(path))
        library.notice?.undo?()
        XCTAssertEqual(read(path), "14:20 腳步聲\n")
        // One that is gone by now takes nothing else with it.
        library.delete(thoughts[0])
        XCTAssertEqual(read(path), "14:20 腳步聲\n")

        // Its note is no page of its own, but a part of its day.
        library.open(path)
        XCTAssertNil(library.document)
        XCTAssertEqual(library.tab, .today)
        XCTAssertEqual(library.day, day)
        XCTAssertEqual(library.current?.path, diary)
    }

    func testLinksInThoughtsGetTheTitleOfTheirPage() async throws {
        let fetch = LinkPreviews.shared.fetch
        defer { LinkPreviews.shared.fetch = fetch }
        LinkPreviews.shared.fetch = { _ in
            let data = LPLinkMetadata()
            data.title = "書店"
            return data
        }
        let day = try XCTUnwrap(Day.date(from: "2026-02-03"))
        library.jot("https://example.com/b", on: day, at: day.addingTimeInterval(3600))
        for _ in 0..<50 where read(Day.path(for: day, .thoughts))?.contains("書店") != true {
            try await Task.sleep(for: .milliseconds(20))
        }
        XCTAssertEqual(read(Day.path(for: day, .thoughts)), "01:00 [書店](https://example.com/b)\n")
    }

    func testLinksInThoughtsStandOnTheirOwn() {
        XCTAssertEqual("看這個\nhttps://example.com/a\n很好".withLinksApart, "看這個\n\nhttps://example.com/a\n\n很好")
        XCTAssertEqual("看 https://example.com/a".loneAddresses, [])
    }

    /// The same colors as in the test of `crates/dayleaf-theme/src/accent.rs`.
    func testAccentsAreThoseOfTheOtherApps() {
        let expected: [(hue: Hue, light: [UInt32], dark: [UInt32])] = [
            (.leaf, [0x417452, 0xFCFDFB, 0xE1EBE3, 0x345940], [0x72A180, 0x1F2521, 0x2C3D31, 0xB4CDBB]),
            (.blue, [0x236AD6, 0xFCFDFB, 0xDDEBFE, 0x1E5190], [0x5A9BFF, 0x1F2521, 0x253D55, 0xA9CCFF]),
            (.cyan, [0x007A9B, 0xFCFDFB, 0xDEEDF1, 0x16596A], [0x54A7C7, 0x1F2521, 0x243F45, 0xA8D1E2]),
            (.teal, [0x007D73, 0xFCFDFB, 0xDEEDE9, 0x165A51], [0x54AA9F, 0x1F2521, 0x24403A, 0xA9D2CC]),
            (.green, [0x017F55, 0xFCFDFB, 0xDEEEE4, 0x175C3E], [0x54AD83, 0x1F2521, 0x244132, 0xA9D4BC]),
            (.yellow, [0x8F6700, 0xFCFDFB, 0xFBF2DF, 0x6B561D], [0xF4C15C, 0x1F2521, 0x50462A, 0xFADFAF]),
            (.orange, [0xBE4B01, 0xFCFDFB, 0xFFE9DD, 0x87421A], [0xFF8B53, 0x1F2521, 0x553926, 0xFFC4A8]),
            (.pink, [0xD02980, 0xFCFDFB, 0xFFE3EC, 0x8D2F59], [0xFE69AD, 0x1F2521, 0x54313D, 0xFFB4D3]),
            (.magenta, [0x74007C, 0xFCFDFB, 0xEDDBEC, 0x581B5D], [0xB770BC, 0x1F2521, 0x3B283D, 0xD1A1D4]),
            (.purple, [0x5D05C3, 0xFCFDFB, 0xE3E0FC, 0x46238D], [0x9675F5, 0x1F2521, 0x312C51, 0xBBACFC]),
            (.gray, [0x44444C, 0xFCFDFB, 0xE0E1E1, 0x36393C], [0x8C8C93, 0x1F2521, 0x2C302F, 0xB2B2B7]),
        ]
        XCTAssertEqual(expected.count, Hue.allCases.count)
        for (hue, light, dark) in expected {
            for (isDark, colors) in [(false, light), (true, dark)] {
                let accent = Accent.of(hue, dark: isDark)
                XCTAssertEqual(
                    [accent.fill, accent.onFill, accent.soft, accent.text].map(\.hex), colors, "\(hue) dark: \(isDark)")
            }
        }
    }

    func testAccentsCanBeRead() {
        for hue in Hue.allCases {
            for theme in Theme.all {
                let accent = Accent.of(hue, dark: theme.dark)
                XCTAssertGreaterThan(accent.text.contrast(to: accent.soft), 6, "\(hue) \(theme.id)")
                XCTAssertGreaterThan(accent.fill.contrast(to: accent.onFill), 4.4, "\(hue) \(theme.id)")
            }
        }
    }

    func testDaysHaveTheirNotes() async throws {
        let day = try XCTUnwrap(Day.date(of: "日記/2026-02-03.md"))
        XCTAssertEqual(Day.path(for: day), "日記/2026-02-03.md")
        XCTAssertNil(Day.date(of: "日記/2026-02-30.md"))
        XCTAssertNil(Day.date(of: "2026-02-03.md"))
        XCTAssertEqual(Day.title(of: day, now: day), "2月3日 星期二")
        XCTAssertEqual(Day.week(of: day).map(Day.number), [1, 2, 3, 4, 5, 6, 7])

        // Days without a word leave nothing behind, and one screen shows them all.
        library.open(day: day)
        XCTAssertEqual(library.day, day)
        XCTAssertTrue(library.routes.isEmpty)
        library.open(day: day.addingTimeInterval(86_400))
        XCTAssertTrue(library.routes.isEmpty)
        XCTAssertEqual(files, [])
        library.current?.editor.textView.insertText("散步")
        library.open(day: day)
        XCTAssertEqual(files, ["日記/2026-02-04.md"])
        XCTAssertEqual(read("日記/2026-02-04.md"), "散步")
        // What is taken out again leaves nothing behind either.
        library.open(day: day.addingTimeInterval(86_400))
        let text = try XCTUnwrap(library.current?.editor.textView)
        text.selectAll(nil)
        text.deleteBackward()
        XCTAssertTrue(library.putAwayDiary())
        XCTAssertEqual(files, [])
        XCTAssertEqual(Links.markdown(to: "日記/2026-02-04.md", in: []), "[[2026-02-04|\(Vault.displayName(of: "日記/2026-02-04.md"))]]")
    }

    func testLinksFollowRenamedNotes() async throws {
        try write("見 [[讀書]]、[[讀書#節|這裡]] 和 [[小說/人物]]", "a.md")
        try write("", "讀書.md")
        try write("", "小說/人物.md")
        await library.refresh()
        XCTAssertEqual(library.mentions(of: "讀書.md").map(\.id), ["a.md"])
        library.rename("讀書.md", to: "閱讀")
        await library.refresh()
        library.renameFolder("小說", to: "長篇")
        XCTAssertEqual(read("a.md"), "見 [[閱讀]]、[[閱讀#節|這裡]] 和 [[長篇/人物]]")
    }

    func testChangesOnBothSidesAreMerged() throws {
        try write("一\r\n\r\n二\r\n", "a.md")
        library.open("a.md")
        let document = try XCTUnwrap(library.document)
        document.editor.textView.selectedRange = NSRange(location: 4, length: 0)
        document.editor.textView.insertText("B")
        try write("一 A\r\n\r\n二\r\n", "a.md")
        document.reload()
        XCTAssertEqual(read("a.md"), "一 A\r\n\r\n二B\r\n")
        XCTAssertEqual(document.editor.text, "一 A\n\n二B\n")
    }

    func testConflictingChangesAreBothKept() throws {
        try write("原文", "a.md")
        library.open("a.md")
        library.document?.editor.textView.insertText("我的")
        try write("別人的", "a.md")
        library.document?.save()
        XCTAssertEqual(read("a.md"), "原文我的")
        let copy = try XCTUnwrap(files.first { $0.contains(".sync-conflict-") })
        XCTAssertEqual(read(copy), "別人的")
        XCTAssertEqual(Vault.displayName(of: copy), "a 衝突副本")
    }

    func testOneOfTwoVersionsIsKept() async throws {
        let copy = "一/a.sync-conflict-1700000000.md"
        for (opened, keepsCopy) in [("一/a.md", false), ("一/a.md", true), (copy, false), (copy, true)] {
            try write("這台", "一/a.md")
            try write("那台", copy)
            await library.refresh()
            XCTAssertNil(library.versions(of: "一/b.md"))
            library.open(opened)
            let versions = try XCTUnwrap(library.versions(of: opened))
            XCTAssertEqual(versions, .init(note: "一/a.md", copy: copy))
            library.keep(keepsCopy ? copy : "一/a.md", of: versions)
            XCTAssertEqual(files, ["一/a.md"])
            XCTAssertEqual(read("一/a.md"), keepsCopy ? "那台" : "這台")
            XCTAssertEqual(library.document?.path, "一/a.md")
            XCTAssertEqual(library.document?.editor.text, keepsCopy ? "那台" : "這台")
            let item = try XCTUnwrap(Trash.items().first)
            XCTAssertEqual(Trash.items().count, 1)
            XCTAssertEqual(read(".dayleaf/trash/\(item.id)/\(item.path)"), keepsCopy ? "這台" : "那台")
            library.purge(item)
            library.open(nil)
        }
    }

    func testBothVersionsAreKept() async throws {
        try write("這台", "a.md")
        try write("那台", "a.sync-conflict-1700000000.md")
        await library.refresh()
        library.keepBoth(try XCTUnwrap(library.versions(of: "a.md")))
        XCTAssertEqual(files, ["a 2.md", "a.md"])
        XCTAssertEqual(read("a 2.md"), "那台")
        await library.refresh()
        XCTAssertNil(library.versions(of: "a.md"))
    }

    func testVersionsThatAreNotSyncedAreKept() throws {
        let start = Date.now
        func texts(_ path: String) -> [String] {
            LocalVersions.all(of: path).map { (try? String(contentsOf: $0.url, encoding: .utf8)) ?? "?" }
        }
        func add(_ text: String, minutes: Double, apart: Bool = false) {
            LocalVersions.add(Data(text.utf8), of: "a/甲.md", apart: apart, now: start.addingTimeInterval(minutes * 60))
        }
        add("1", minutes: 0)
        add("2", minutes: 3)
        add("3", minutes: 6)
        add("3", minutes: 20)
        add("4", minutes: 7, apart: true)
        XCTAssertEqual(texts("a/甲.md"), ["4", "3", "2"])
        for i in 0..<40 { add("n\(i)", minutes: Double(30 + i * 6)) }
        XCTAssertEqual(texts("a/甲.md").count, 30)
        XCTAssertEqual(texts("a/甲.md").first, "n39")

        LocalVersions.move("a", to: "b")
        XCTAssertEqual(texts("a/甲.md"), [])
        XCTAssertEqual(texts("b/甲.md").count, 30)

        // Only what the server has now goes away.
        try write("n39", "b/甲.md")
        LocalVersions.prune(syncedAt: .now.addingTimeInterval(1), trashed: [])
        XCTAssertEqual(texts("b/甲.md").first, "n38")
        LocalVersions.prune(syncedAt: .distantPast, trashed: [])
        XCTAssertEqual(texts("b/甲.md").count, 29)

        let item = try Trash.add("b/甲.md")
        LocalVersions.prune(syncedAt: .now, trashed: [item])
        XCTAssertEqual(texts("b/甲.md").count, 29)
        LocalVersions.prune(syncedAt: .now, trashed: [])
        XCTAssertEqual(texts("b/甲.md"), [])
    }

    func testAnEarlierVersionComesBackAsAnEdit() throws {
        UserDefaults.standard.removeObject(forKey: "syncedAt")
        let old = "\u{FEFF}# 一\r\n\r\n舊\r\n"
        try write(old, "a.md")
        library.open("a.md")
        let document = try XCTUnwrap(library.document)
        document.editor.load("# 一\n\n新\n")
        XCTAssertTrue(document.save())
        XCTAssertEqual(library.versionsOnPhone(of: "a.md").count, 2)
        XCTAssertEqual(library.versionsOnPhone(of: "a.md").first?.hash, document.savedHash)

        XCTAssertTrue(document.restore("# 一\n\n舊\n"))
        XCTAssertEqual(try Data(contentsOf: Vault.url("a.md")), Data(old.utf8))
        // The text from before the restore is not lost, not even when one goes on writing right away.
        document.editor.load("# 一\n\n舊的再改\n")
        document.save()
        let texts = LocalVersions.all(of: "a.md").compactMap { try? TextFormat.decode(Data(contentsOf: $0.url)).0 }
        XCTAssertEqual(texts, ["# 一\n\n舊的再改\n", "# 一\n\n新\n", "# 一\n\n舊\n"])
    }

    func testHistoryOfTheServer() async throws {
        let vault = try XCTUnwrap(SyncService.vaultURL(from: "sync.example"))
        XCTAssertEqual(
            HistoryClient.address(vault, ["path": "a+b/貓 &.md", "version": "2"]).absoluteString,
            "https://sync.example/v1/vaults/default/history?path=a%2Bb/%E8%B2%93%20%26.md&version=2")
        let versions = HistoryClient.versions(from: [(5, "b", 50), (4, "b", 40), (3, nil, 30), (2, "a", 20), (1, "a", 10)])
        XCTAssertEqual(versions.map(\.source), [.server(4), .server(1)])
        let phone = [("c", 60.0), ("b", 41)].map {
            NoteVersion(source: .phone(URL(filePath: "/" + $0.0)), date: Date(timeIntervalSince1970: $0.1), hash: $0.0)
        }
        XCTAssertEqual(Library.merged(phone: phone, server: versions).map(\.hash), ["c", "b", "a"])

        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [StubProtocol.self]
        let client = HistoryClient(vault: vault, token: "t", session: URLSession(configuration: configuration))
        func failure(_ status: Int, _ body: String) async -> HistoryClient.Failure? {
            StubProtocol.reply = (status, Data(body.utf8))
            do { _ = try await client.versions(of: "a.md") } catch { return error as? HistoryClient.Failure }
            return nil
        }
        for (status, body, expected) in [
            (200, #"{"versions":[{"version":1,"sha256":null,"author":"sync","at":1,"size":null}]}"#, nil),
            (200, "<html>", .unsupported), (404, "No such object", .unsupported), (401, "", .unauthorized), (500, "", .offline),
        ] as [(Int, String, HistoryClient.Failure?)] {
            let found = await failure(status, body)
            XCTAssertEqual(found, expected, "\(status) \(body)")
        }
    }

    func testANoteDeletedElsewhereClosesUnlessItHasUnsavedText() async throws {
        try write("a", "a.md")
        library.open("a.md")
        try FileManager.default.removeItem(at: Vault.url("a.md"))
        await library.reload()
        XCTAssertNil(library.document)

        try write("b", "b.md")
        library.open("b.md")
        library.document?.editor.textView.insertText("!")
        try FileManager.default.removeItem(at: Vault.url("b.md"))
        await library.reload()
        XCTAssertEqual(read("b.md"), "b!")
    }

    func testDeletedNotesComeBackWithoutReplacingNewOnes() throws {
        try write("舊", "日記/a.md")
        library.delete("日記/a.md")
        XCTAssertEqual(files, [])
        let item = try XCTUnwrap(Trash.items().first)
        XCTAssertEqual(read(".dayleaf/trash/\(item.id)/日記/a.md"), "舊")
        try write("新", "日記/a.md")
        library.notice?.undo?()
        XCTAssertEqual(files, ["日記/a 2.md", "日記/a.md"])
        XCTAssertEqual(read("日記/a 2.md"), "舊")
        XCTAssertEqual(Trash.items(), [])
    }

    @MainActor
    func testPicturesAreCompressedInOneFolder() async throws {
        let format = UIGraphicsImageRendererFormat()
        (format.scale, format.opaque) = (1, false)
        // The left half is clear, and the right half has colors that a PNG needs a lot of space for.
        let image = UIGraphicsImageRenderer(size: CGSize(width: 200, height: 100), format: format).image {
            for x in 100..<200 {
                for y in 0..<100 {
                    UIColor(red: 1, green: CGFloat((x * 7 + y * 13) % 50) / 255, blue: 0, alpha: 1).setFill()
                    $0.fill(CGRect(x: x, y: y, width: 1, height: 1))
                }
            }
        }
        let data = try XCTUnwrap(image.pngData())
        let link = try await Photo.store(data, for: "一/二/a.md")
        XCTAssertTrue(link.hasSuffix(".webp"), link)
        let file = try XCTUnwrap(files.first { $0.hasSuffix(".webp") })
        let stored = try Data(contentsOf: Vault.url(file))
        XCTAssertLessThan(stored.count, data.count)
        let read = try XCTUnwrap(UIImage(data: stored)?.cgImage)
        XCTAssertEqual([read.width, read.height], [200, 100])
        var pixels = [UInt8](repeating: 0, count: 200 * 100 * 4)
        let context = try XCTUnwrap(CGContext(
            data: &pixels, width: 200, height: 100, bitsPerComponent: 8, bytesPerRow: 800,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.draw(read, in: CGRect(x: 0, y: 0, width: 200, height: 100))
        XCTAssertEqual(pixels[50 * 800 + 50 * 4 + 3], 0)
        XCTAssertGreaterThan(pixels[50 * 800 + 150 * 4], 230)
        XCTAssertEqual(pixels[50 * 800 + 150 * 4 + 3], 255)
        XCTAssertTrue(link.hasPrefix("../../assets/"), link)
        XCTAssertNotNil(NoteEditor.localImage(link, in: Vault.url("一/二")))
        let other = try await Photo.store(data, for: "b.md")
        XCTAssertTrue(other.hasPrefix("assets/"))
    }

    @MainActor
    func testAPictureOnTheWebIsShownAndCanBeKept() async throws {
        let link = "https://example.com/\(UUID().uuidString)/cover%20(1).png?w=2"
        let image = UIGraphicsImageRenderer(size: CGSize(width: 8, height: 8)).image { _ in }
        let data = try XCTUnwrap(image.pngData())
        let fetch = RemotePicture.fetch
        defer { RemotePicture.fetch = fetch }
        var requests = 0
        RemotePicture.fetch = { _ in requests += 1; return data }
        XCTAssertNil(RemotePicture.file(link))
        XCTAssertNil(RemotePicture.address("http://example.com/a.png"))

        let editor = NoteEditor()
        editor.load("![圖](\(link))\n\n後文")
        for _ in 0..<100 where RemotePicture.file(link) == nil { try await Task.sleep(for: .milliseconds(10)) }
        let file = try XCTUnwrap(RemotePicture.file(link))
        XCTAssertEqual(file.lastPathComponent, "cover--1.png")
        _ = await RemotePicture.load(link)
        XCTAssertEqual(requests, 1)
        XCTAssertEqual(editor.text, "![圖](\(link))\n\n後文")

        let span = try XCTUnwrap(editor.spans.first { $0.kind == .image })
        XCTAssertEqual(editor.imageLink(span), link)
        let kept = try await Photo.store(Data(contentsOf: file), named: "cover--1", for: "一/a.md")
        editor.relinkImage(span, to: kept)
        XCTAssertEqual(editor.text, "![圖](\(kept))\n\n後文")
        XCTAssertTrue(kept.hasPrefix("../assets/cover--1."), kept)
    }

    func testMovingANoteKeepsItsPictures() throws {
        try write("![](assets/x.png) ![](https://a.tw/y.png)", "一/a.md")
        try write("png", "一/assets/x.png")
        library.open("一/a.md")
        library.move("一/a.md", to: "二/三")
        XCTAssertEqual(read("二/三/a.md"), "![](../../一/assets/x.png) ![](https://a.tw/y.png)")
        XCTAssertEqual(library.document?.path, "二/三/a.md")
        library.document?.editor.textView.insertText("!")
        library.close()
        XCTAssertEqual(files, ["一/assets/x.png", "二/三/a.md"])
    }

    func testMovingAFolderKeepsItsNotesAndPictures() async throws {
        try write("![](a.png) ![](../圖/b.png)", "小說/草稿/a.md")
        try write("png", "小說/草稿/a.png")
        try write("png", "小說/圖/b.png")
        try write("![](小說/草稿/a.png)", "外面.md")
        try write("", "日記/b.md")
        await library.refresh()
        library.open(folder: "小說/草稿")
        library.open("小說/草稿/a.md")
        library.togglePin("小說/草稿/a.md")

        library.moveFolder("小說/草稿", to: "日記")
        XCTAssertEqual(read("日記/草稿/a.md"), "![](a.png) ![](../../小說/圖/b.png)")
        XCTAssertEqual(read("外面.md"), "![](日記/草稿/a.png)")
        XCTAssertEqual(library.document?.path, "日記/草稿/a.md")
        XCTAssertEqual(library.folder, "日記/草稿")
        XCTAssertEqual(library.pinned, ["日記/草稿/a.md"])
        XCTAssertEqual(library.routes.count, 3)

        // Neither into itself nor over another folder.
        library.moveFolder("日記", to: "日記/草稿")
        XCTAssertEqual(read("日記/b.md"), "")
        library.renameFolder("日記", to: "小說")
        XCTAssertEqual(library.folder, "小說 2/草稿")
        XCTAssertEqual(read("外面.md"), "![](小說%202/草稿/a.png)")
        library.togglePin("小說 2/草稿/a.md")
        library.close()
    }

    func testADeletedFolderComesBackWithEverythingInIt() async throws {
        try write("1", "小說/a.md")
        try write("2", "小說/深/b.md")
        try write("3", "c.md")
        await library.refresh()
        library.folder = "小說/深"
        library.delete(notes: ["小說/a.md", "c.md"], folders: ["小說", "小說/深"])
        XCTAssertEqual(files, [])
        XCTAssertNil(library.folder)
        XCTAssertEqual(Set(Trash.items().map(\.name)), ["小說", "c"])
        library.notice?.undo?()
        XCTAssertEqual(files, ["c.md", "小說/a.md", "小說/深/b.md"])
        XCTAssertEqual(Trash.items(), [])
    }

    func testCardsShowHowANoteBegins() async throws {
        let text = "# 題\n\n字\n\n- 一\n  - 二\n- [x] 三\n\n![](a.png)\n\n> 引\n"
        try write(text, "夾/題.md")
        try write("png", "夾/a.png")
        await library.refresh()
        let note = try XCTUnwrap(library.notes.first)
        XCTAssertEqual(note.excerpt.split(separator: "\n").map(String.init), ["字", "•  一 二", "•  三", "引"])
    }

    func testDaysAndTheInboxHavePlacesOfTheirOwn() async throws {
        for path in ["a.md", "日記/2026-02-03.md", "日記/隨手記/2026-02-03.md", "日記/a.md", Todo.inbox] { try write("字", path) }
        await library.refresh()
        XCTAssertEqual(Set(library.notes.filter(\.isOwn).map(\.id)), ["a.md", "日記/a.md"])
    }

    /// The names are stored on devices.
    func testPlacesKeepTheirNames() {
        XCTAssertEqual(Library.Tab.allCases.map(\.rawValue), ["today", "calendar", "tasks", "notes"])
        XCTAssertEqual(Library().tab, .today)
    }

    /// Who comes from a version without 今天 begins there, and is back where one was from then on.
    func testComingBackAfterTheUpdate() throws {
        defer { UserDefaults.standard.removeObject(forKey: "place") }
        try write("字", "a.md")
        let old = #"{"tab":"home","note":"a.md","dayPart":"diary","caret":0}"#
        UserDefaults.standard.set(Data(old.utf8), forKey: "place")
        library.restore()
        XCTAssertEqual(library.tab, .today)
        XCTAssertNil(library.document)
        XCTAssertEqual(library.current?.path, Day.path(for: .now))

        library.go(to: .notes)
        library.open("a.md")
        library.remember()
        let next = Library()
        next.restore()
        XCTAssertEqual(next.tab, .notes)
        XCTAssertEqual(next.document?.path, "a.md")
    }

    func testTheWeeksOfAMonth() throws {
        let december = try XCTUnwrap(Day.date(from: "2026-12-27"))
        let weeks = Day.weeks(ofMonth: december)
        XCTAssertEqual(weeks.count, 5)
        XCTAssertEqual(weeks.first?.map(Day.number), [29, 30, 1, 2, 3, 4, 5])
        XCTAssertEqual(weeks.last?.map(Day.number), [27, 28, 29, 30, 31, 1, 2])
        XCTAssertEqual(Day.months(from: december, to: Day.addingMonths(-14, to: december)), -14)
        XCTAssertEqual(Day.monthName(of: december), "12月")
        XCTAssertEqual(Day.year(of: december), "2026")
        // Neither a week too few nor one too many.
        XCTAssertEqual(Day.weeks(ofMonth: try XCTUnwrap(Day.date(from: "2026-02-01"))).count, 4)
        XCTAssertEqual(Day.weeks(ofMonth: try XCTUnwrap(Day.date(from: "2026-08-15"))).count, 6)
    }

    func testTheEntryLine() async throws {
        let capture = Capture(library: library)
        (capture.line, capture.linesAreThoughts) = ("", false)
        defer { (capture.line, capture.linesAreThoughts) = ("", false) }
        let day = Day.start(of: .now)
        capture.line = "   "
        XCTAssertFalse(capture.sendLine(on: day))
        capture.line = "交作業 #學校"
        XCTAssertTrue(capture.sendLine(on: day))
        XCTAssertEqual(capture.line, "")
        XCTAssertNil(library.notice)
        // What goes to another day says so.
        capture.line = "買票 明天"
        XCTAssertTrue(capture.sendLine(on: day))
        XCTAssertEqual(library.notice?.text, "已加到明天")
        capture.line = "整理桌面"
        XCTAssertTrue(capture.sendLine(on: nil))
        XCTAssertEqual(
            read(Todo.inbox),
            "- [ ] 交作業 #學校 @\(Day.stamp(of: day))\n- [ ] 買票 @\(Day.stamp(of: Day.adding(1, to: day)))\n- [ ] 整理桌面\n")
        capture.linesAreThoughts = true
        capture.line = "明天的天空"
        XCTAssertTrue(capture.sendLine(on: day))
        XCTAssertEqual(read(Day.path(for: day, .thoughts))?.hasSuffix(" 明天的天空\n"), true)
        // There are only tasks where no day is on screen.
        capture.line = "背稿"
        XCTAssertTrue(capture.sendLine(on: nil))
        XCTAssertEqual(read(Todo.inbox)?.hasSuffix("- [ ] 背稿\n"), true)
    }

    func testRenamingNeverReplacesAnotherNote() throws {
        try write("1", "a.md")
        try write("2", "b.md")
        library.rename("a.md", to: "B")
        XCTAssertEqual(files, ["B 2.md", "b.md"])
        library.rename("b.md", to: "B")
        XCTAssertEqual(files, ["B 2.md", "B.md"])
        library.rename("B.md", to: "///")
        XCTAssertEqual(library.notice?.text, "這個名稱不能用")
    }

    func testSearchFindsEveryWordAndPrefersNames() async throws {
        try write("黑貓在雨中", "a.md")
        try write("只有雨", "b.md")
        try write("雨", "黑貓.md")
        await library.refresh()
        let hits = await library.search("黑貓 雨")
        XCTAssertEqual(hits.map(\.id), ["黑貓.md", "a.md"])
    }

    func testLinksLeadToNotes() async throws {
        try write("", "小說/a.md")
        try write("", "設定/角色 一.md")
        await library.refresh()
        library.follow("../%E8%A8%AD%E5%AE%9A/角色%20一.md#老闆", from: "小說/a.md")
        XCTAssertEqual(library.document?.path, "設定/角色 一.md")
        library.follow("A", from: "設定/角色 一.md")
        XCTAssertEqual(library.document?.path, "小說/a.md")
        library.follow("沒有", from: "小說/a.md")
        XCTAssertEqual(library.notice?.text, "找不到「沒有」")
    }

    func testFilesOutsideOfTheVaultAreEditedInPlaceUntilTheyAreImported() throws {
        let url = try outside("原稿", "稿子.md")
        library.open(file: url)
        library.document?.editor.textView.insertText("！")
        XCTAssertTrue(library.close())
        XCTAssertEqual(try String(contentsOf: url, encoding: .utf8), "原稿！")
        XCTAssertEqual(files, [])
        XCTAssertEqual(library.localFiles.map(\.name), ["稿子"])

        let file = try XCTUnwrap(library.localFiles.first)
        library.open(file.id)
        XCTAssertEqual(library.document?.editor.text, "原稿！")
        library.addOpenFile()
        XCTAssertEqual(library.document?.path, "稿子.md")
        XCTAssertEqual(read("稿子.md"), "原稿！")
        XCTAssertTrue(library.localFiles.isEmpty)
        XCTAssertTrue(FileManager.default.fileExists(atPath: url.path), "the original stays")
    }

    func testSeveralFilesAreImportedWithoutReplacingNotes() throws {
        try write("舊", "a.md")
        library.add([try outside("新", "a.md"), try outside("文字", "b.txt")])
        XCTAssertEqual(files, ["a 2.md", "a.md", "b.txt"])
        XCTAssertEqual(read("a.md"), "舊")
        XCTAssertEqual(read("a 2.md"), "新")
    }

    func testANoteThatCannotBeSavedStaysOpen() throws {
        try write("a", "資料夾/a.md")
        library.open("資料夾/a.md")
        library.document?.editor.textView.insertText("!")
        // A file where the folder was: there is no place to write to.
        try FileManager.default.removeItem(at: Vault.url("資料夾"))
        try write("", "資料夾")
        library.open(nil)
        XCTAssertEqual(library.document?.editor.text, "a!")
        XCTAssertNotNil(library.document?.problem)
        library.delete("資料夾/a.md")
        XCTAssertEqual(library.document?.editor.text, "a!")
    }

    func testAFileThatIsNoTextAnyMoreIsNotOverwritten() throws {
        try write("a", "a.md")
        library.open("a.md")
        library.document?.editor.textView.insertText("!")
        let binary = Data([0xFF, 0xFE, 0x00])
        try Vault.write(binary, to: "a.md")
        XCTAssertTrue(library.close())
        XCTAssertEqual(try Data(contentsOf: Vault.url("a.md")), binary)
        let copy = try XCTUnwrap(files.first { $0.contains(".sync-conflict-") })
        XCTAssertEqual(read(copy), "a!")
    }

    func testAnEmptyNoteFilledElsewhereIsKept() throws {
        library.create()
        try write("# 來自電腦", "未命名.md")
        library.close()
        XCTAssertEqual(read("未命名.md"), "# 來自電腦")
    }

    func testWordsBeingComposedAreNotInterrupted() async throws {
        try write("a\n\nb\n", "a.md")
        library.open("a.md")
        let document = try XCTUnwrap(library.document)
        document.editor.textView.selectedRange = NSRange(location: 1, length: 0)
        document.editor.textView.setMarkedText("ㄇㄠ", selectedRange: NSRange(location: 2, length: 0))
        try write("a\n\nb 電腦\n", "a.md")
        document.reload()
        XCTAssertTrue(document.isComposing)
        XCTAssertEqual(read("a.md"), "a\n\nb 電腦\n")
        document.editor.textView.setMarkedText("貓", selectedRange: NSRange(location: 1, length: 0))
        document.editor.textView.unmarkText()
        try await Task.sleep(for: .milliseconds(1200))
        XCTAssertEqual(read("a.md"), "a貓\n\nb 電腦\n")
        XCTAssertEqual(document.editor.text, "a貓\n\nb 電腦\n")
    }

    func testServerAddress() {
        let vault = "https://x.workers.dev/v1/vaults/default"
        for text in ["x.workers.dev", " https://x.workers.dev/ ", vault] {
            XCTAssertEqual(SyncService.vaultURL(from: text)?.absoluteString, vault)
        }
        XCTAssertNil(SyncService.vaultURL(from: ""))
    }

    func testGroups() {
        let now = ISO8601DateFormatter().date(from: "2026-12-20T12:00:00Z")!
        let notes = [0.0, 1, 5, 20, 60, 500].enumerated().map { i, days in
            Note(id: "\(i).md", excerpt: "", modified: now.addingTimeInterval(-days * 86_400))
        }
        XCTAssertEqual(
            NoteGroup.groups(of: notes, pinned: ["5.md"], now: now).map(\.title),
            ["已釘選", "今天", "昨天", "過去 7 天", "過去 30 天", "10 月"])
    }
}

/// Answers every request with `reply`.
private final class StubProtocol: URLProtocol {
    nonisolated(unsafe) static var reply = (200, Data())
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let response = HTTPURLResponse(url: request.url!, statusCode: Self.reply.0, httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Self.reply.1)
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}

    func testPreviewsLeaveOutWhatIsForTheApp() async throws {
        try Vault.write(Data("- [ ] 還書 #生活 @2026-12-21\n- 一般 #字\n\n看[這裡](https://example.com/x)的東西\n".utf8), to: "預覽.md")
        let index = NoteIndex()
        let note = await index.refresh().notes.first { $0.id == "預覽.md" }
        XCTAssertEqual(note?.excerpt.hasPrefix("•  還書\n"), true, note?.excerpt ?? "")
        XCTAssertFalse(note?.excerpt.contains("@2026") ?? true)
        XCTAssertTrue(note?.excerpt.contains("#字") ?? false)
        let hit = await index.search("東西").first { $0.id == "預覽.md" }
        XCTAssertEqual(hit?.excerpt, "看這裡的東西")
        let address = await index.search("example.com").first { $0.id == "預覽.md" }
        XCTAssertTrue(address?.excerpt.contains("example.com") ?? false)
    }
}

private extension UIColor {
    /// As it is written down, rounded to whole steps.
    var hex: UInt32 {
        var (red, green, blue, alpha): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
        getRed(&red, green: &green, blue: &blue, alpha: &alpha)
        return [red, green, blue].reduce(0) { $0 << 8 | UInt32(($1 * 255).rounded()) }
    }
}
