import UIKit

/// Completes what is typed after `/` and `[[`: shows a list at the caret and puts in what is picked.
@MainActor
final class Suggestions {
    struct Item {
        var title: String
        var detail: String?
        /// Name of a symbol, or letters to show instead.
        var symbol: String
        var pick: @MainActor () -> Void
    }

    /// Notes that a link can lead to, newest first.
    var notes: () -> [Note] = { [] }
    /// Markdown of a link to the note at a path.
    var link: (String) -> String = { "[[\(Vault.stem(of: $0))]]" }
    /// Makes an empty note with a name and returns its path.
    var create: (String) -> String? = { _ in nil }

    private unowned let editor: NoteEditor
    private var list: SuggestionList?
    private var view: MarkdownTextView { editor.textView }
    /// Start of something for which the list was closed.
    private var dismissed: Int?
    private var current: Trigger?

    init(editor: NoteEditor) { self.editor = editor }

    var isOpen: Bool { list != nil }

    /// Follows the caret.
    func update() {
        guard editor.language == .markdown, view.isFirstResponder, view.isEditable, view.selectedRange.length == 0,
            !editor.state.isSelecting, !editor.spans.touching(view.selectedRange.location).contains(where: isSource)
        else { return close() }
        let caret = view.selectedRange.location
        let text = view.textStorage.mutableString
        let start = text.lineRange(for: NSRange(location: caret, length: 0)).location
        let before = text.substring(with: NSRange(location: start, length: caret - start))
        guard let trigger = DayleafCore.trigger(before) else {
            dismissed = nil
            return close()
        }
        let range = NSRange(location: start + trigger.start, length: caret - start - trigger.start)
        guard dismissed != range.location else { return close() }
        if trigger == current, isOpen { return place() }
        let items = trigger.link ? links(trigger.query, at: range) : commands(trigger.query, at: range)
        guard !items.isEmpty else { return close() }
        current = trigger
        let list = list ?? open()
        list.show(items)
        place()
    }

    /// Slashes and brackets mean what they say in code.
    private func isSource(_ span: Span) -> Bool {
        let caret = view.selectedRange.location
        return [.codeBlock, .frontMatter, .math, .code].contains(span.kind) && span.start <= caret && caret <= span.end
    }

    private func open() -> SuggestionList {
        let list = SuggestionList(theme: editor.theme)
        view.addSubview(list)
        self.list = list
        list.appear()
        return list
    }

    func close() {
        current = nil
        list?.disappear()
        list = nil
    }

    /// Whether a touch on `view` belongs to the list.
    func contains(_ view: UIView?) -> Bool { list.map { view?.isDescendant(of: $0) == true } ?? false }

    func dismiss() {
        let caret = view.selectedRange.location
        let start = view.textStorage.mutableString.lineRange(for: NSRange(location: caret, length: 0)).location
        dismissed = current.map { start + $0.start }
        close()
    }

    func move(by step: Int) { list?.move(by: step) }

    /// Puts in the chosen item; `false` when no list is open.
    func accept() -> Bool {
        guard let item = list?.chosen else { return false }
        item.pick()
        return true
    }

    /// Below the line of the caret, or above it when there is more room.
    private func place() {
        guard let list, let position = view.selectedTextRange?.start else { return }
        let caret = view.caretRect(for: position)
        let page = view.pageFrame
        let top = view.contentOffset.y + view.adjustedContentInset.top + 4
        let bottom = view.contentOffset.y + view.bounds.height - view.adjustedContentInset.bottom - 4
        let (above, below) = (caret.minY - 8 - top, bottom - caret.maxY - 8)
        let wanted = list.fittingHeight
        let isBelow = below >= wanted || below >= above
        let height = min(wanted, max(isBelow ? below : above, 2 * SuggestionList.row))
        let width = min(300, page.width - 24)
        let x = max(page.minX + 12, min(caret.minX - 22, page.maxX - 12 - width))
        // Not the frame, which means nothing while the list grows into view.
        list.bounds.size = CGSize(width: width, height: height)
        list.center = CGPoint(
            x: x + width / 2, y: isBelow ? caret.maxY + 8 + height / 2 : caret.minY - 8 - height / 2)
        view.bringSubviewToFront(list)
    }

    // MARK: What there is

    private func links(_ query: String, at range: NSRange) -> [Item] {
        let query = query.trimmingCharacters(in: .whitespaces)
        let all = notes()
        func rank(_ note: Note) -> Int? {
            if query.isEmpty { return 0 }
            let options: String.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
            let names = [note.name, Vault.stem(of: note.id)]
            if names.contains(where: { $0.range(of: query, options: options.union(.anchored)) != nil }) { return 0 }
            return names.contains { $0.range(of: query, options: options) != nil } ? 1 : nil
        }
        let ranked = all.compactMap { note in rank(note).map { (note, $0) } }
        let found = ranked.filter { $0.1 == 0 } + ranked.filter { $0.1 == 1 }
        var items = found.prefix(20).map { note, _ in
            Item(title: note.name, detail: note.folder.isEmpty ? nil : note.folder, symbol: "doc.text") { [weak self] in
                self?.insert(link: note.id, at: range)
            }
        }
        let isTaken = all.contains { Vault.stem(of: $0.id).caseInsensitiveCompare(query) == .orderedSame }
        if !isTaken, Vault.fileName(from: query) != nil {
            items.append(Item(title: "新增「\(query)」", symbol: "plus") { [weak self] in
                guard let path = self?.create(query) else { return }
                self?.insert(link: path, at: range)
            })
        }
        return items
    }

    private func insert(link path: String, at range: NSRange) {
        var range = range
        let rest = view.textStorage.mutableString.substring(from: NSMaxRange(range))
        if rest.hasPrefix("]]") { range.length += 2 }
        editor.replace(range, with: link(path))
        UISelectionFeedbackGenerator().selectionChanged()
    }

    private struct Entry {
        var title: String
        var words: String
        var symbol: String
        var run: @MainActor (NoteEditor) -> Void
    }

    private static let entries: [Entry] = {
        func format(_ title: String, _ words: String, _ symbol: String, _ command: Command) -> Entry {
            Entry(title: title, words: words, symbol: symbol) { $0.perform(command) }
        }
        func block(_ block: Insertion, _ words: String) -> Entry {
            Entry(title: block.title, words: words, symbol: block.symbol) { $0.textView.run(.insert(block)) }
        }
        return [
            format("標題 1", "h1 heading title", "H1", .heading1),
            format("標題 2", "h2 heading title", "H2", .heading2),
            format("標題 3", "h3 heading title", "H3", .heading3),
            format("待辦", "todo task checkbox", "checklist", .task),
            format("項目清單", "bullet list", "list.bullet", .bullet),
            format("編號清單", "number ordered list", "list.number", .ordered),
            Entry(title: "筆記連結", words: "page link note", symbol: "doc.text") { $0.textView.insertText("[[") },
            block(.photo, "photo image picture"),
            format("引用", "quote", "text.quote", .quote),
            block(.callout, "callout tip note"),
            block(.code, "code"),
            block(.table, "table"),
            block(.rule, "divider line rule"),
            Entry(title: "今天的日期", words: "date today", symbol: "calendar") {
                $0.textView.insertText(Day.title(of: .now))
            },
        ]
    }()

    private func commands(_ query: String, at range: NSRange) -> [Item] {
        let query = query.lowercased()
        let found = Self.entries.filter { entry in
            query.isEmpty || entry.title.replacingOccurrences(of: " ", with: "").contains(query)
                || entry.words.split(separator: " ").contains { $0.hasPrefix(query) }
        }
        return found.map { entry in
            Item(title: entry.title, symbol: entry.symbol) { [weak self] in
                guard let self else { return }
                editor.replace(range, with: "")
                UISelectionFeedbackGenerator().selectionChanged()
                entry.run(editor)
            }
        }
    }
}
