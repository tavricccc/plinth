import SwiftUI
import UIKit

/// Whole blocks under the finger: swipe right to choose one, or to indent it while writing; hold to lift it and drag it to another
/// place, and change everything that is chosen at once.
@MainActor
final class BlockController: NSObject {
    private unowned let editor: NoteEditor
    private var view: MarkdownTextView { editor.textView }

    private(set) var isSelecting = false
    /// Starts of the chosen blocks.
    private(set) var selected: Set<Int> = []

    private var cached: [DocumentBlock]?
    private var areas: [Int: CGRect] = [:]
    private var rows: [Int: BlockRow] = [:]
    private let handle = BlockHandle()

    private let press = UILongPressGestureRecognizer()
    private let pick = UITapGestureRecognizer()
    private let swipe = UIPanGestureRecognizer()
    private let handlePress = UILongPressGestureRecognizer()
    private let handleTap = UITapGestureRecognizer()

    private var drag: BlockDrag?
    /// Where the finger came down. A quick one is elsewhere by the time the press is recognized.
    private var touchDown = CGPoint.zero
    private var slide: Slide?
    /// While sweeping over the marks: whether blocks are added, and those already passed.
    private var sweep: (adds: Bool, passed: Set<Int>)?

    init(editor: NoteEditor) {
        self.editor = editor
        super.init()
    }

    func install() {
        press.minimumPressDuration = 0.28
        press.addTarget(self, action: #selector(pressed))
        pick.addTarget(self, action: #selector(picked))
        swipe.addTarget(self, action: #selector(swiped))
        swipe.maximumNumberOfTouches = 1
        for recognizer in [press, pick, swipe] as [UIGestureRecognizer] {
            recognizer.delegate = self
            view.addGestureRecognizer(recognizer)
        }
        handlePress.minimumPressDuration = 0.12
        handlePress.addTarget(self, action: #selector(pressed))
        handleTap.addTarget(self, action: #selector(handleTapped))
        handle.addGestureRecognizer(handlePress)
        handle.addGestureRecognizer(handleTap)
        handle.alpha = 0
        handle.isHidden = true
        view.addSubview(handle)
    }

    // MARK: Blocks

    /// Every block and list item in document order.
    var all: [DocumentBlock] {
        if let cached { return cached }
        let blocks = PlinthCore.blocks(editor.text)
        cached = blocks
        return blocks
    }

    private var chosen: [DocumentBlock] { all.filter { selected.contains($0.start) } }

    private func area(of block: DocumentBlock) -> CGRect {
        if let area = areas[block.start] { return area }
        let area = editor.area(of: block.range)
        areas[block.start] = area
        return area
    }

    /// The innermost block at `point`.
    private func block(at point: CGPoint) -> DocumentBlock? {
        guard let character = editor.character(at: point) else { return nil }
        return all.last { $0.start <= character && character <= $0.end }
    }

    /// What is highlighted and lifted: as wide as the page, a little taller than the text.
    private func frame(of block: DocumentBlock) -> CGRect {
        let area = area(of: block)
        let page = view.pageFrame
        let space: CGFloat = block.list ? 0 : 5
        return CGRect(
            x: page.minX + 8, y: area.minY - space, width: page.width - 16, height: area.height + 2 * space)
    }

    func textChanged() {
        cached = nil
        areas = [:]
    }

    func layoutChanged() {
        areas = [:]
        if isSelecting { view.setNeedsLayout() }
    }

    func applyTheme() {
        handle.tintColor = editor.theme.textDim.ui
        for row in rows.values { row.apply(editor.theme) }
    }

    // MARK: Choosing

    /// Starts to choose blocks, with the block at `location` or none.
    func beginSelection(at location: Int? = nil) {
        guard !isSelecting else { return }
        let first = location.flatMap { at in all.last { $0.start <= at && at <= $0.end } }
        view.resignFirstResponder()
        isSelecting = true
        selected = first.map { [$0.start] } ?? []
        withAnimation(.glide) { editor.state.isSelecting = true }
        view.contentInset.bottom = 96
        selectionChanged()
    }

    /// How far the caret was from the end of its block when formatting began.
    private var caretFromEnd: Int?

    /// Chooses the block of the caret and shows what it can be. Writing goes on when that is closed.
    func beginFormatting() {
        let caret = view.selectedRange.location
        // The marks at the start of the block change, so its end is what the caret keeps its place to.
        caretFromEnd = nil
        if let block = all.last(where: { $0.start <= caret && caret <= $0.end }) { caretFromEnd = textEnd(of: block) - caret }
        editor.state.isFormattingFromKeyboard = true
        withAnimation(.glide) { editor.state.showsFormat = true }
        beginSelection(at: caret)
        makeRoom()
    }

    func toggleFormat() {
        withAnimation(.glide) { editor.state.showsFormat.toggle() }
        makeRoom()
    }

    /// Goes back to writing, at the end of what was changed, or to the chosen blocks.
    func endFormatting() {
        guard editor.state.isFormattingFromKeyboard else { return toggleFormat() }
        let block = chosen.first
        endSelection()
        if let block {
            let end = textEnd(of: block)
            view.selectedRange = NSRange(location: max(block.start, end - max(0, caretFromEnd ?? 0)), length: 0)
        }
        view.becomeFirstResponder()
    }

    /// Where the text of `block` ends, without the lines after it.
    private func textEnd(of block: DocumentBlock) -> Int {
        let text = view.textStorage.mutableString
        var end = min(block.end, text.length)
        while end > block.start, text.character(at: end - 1) == 10 { end -= 1 }
        return end
    }

    /// Room for what floats at the bottom, and the chosen block above it.
    private func makeRoom() {
        view.contentInset.bottom = editor.state.showsFormat ? 260 : 96
        guard let block = chosen.first else { return }
        // After the keyboard has gone.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [self] in
            guard isSelecting else { return }
            view.layoutIfNeeded()
            let area = frame(of: block)
            guard !area.isNull, area.maxY.isFinite else { return }
            let bottom = view.contentOffset.y + view.bounds.height - view.adjustedContentInset.bottom - 24
            guard area.maxY > bottom else { return }
            let top = max(area.minY - 80, 0) - view.adjustedContentInset.top
            let y = min(view.contentOffset.y + area.maxY - bottom, max(top, -view.adjustedContentInset.top))
            view.setContentOffset(CGPoint(x: 0, y: y), animated: !UIAccessibility.isReduceMotionEnabled)
        }
    }

    func endSelection() {
        guard isSelecting else { return }
        isSelecting = false
        selected = []
        withAnimation(.glide) {
            editor.state.isSelecting = false
            editor.state.showsFormat = false
            editor.state.isFormattingFromKeyboard = false
            editor.state.selectedCount = 0
        }
        UIView.animate(withDuration: 0.25) { self.view.contentInset.bottom = 0 }
        for row in rows.values { row.leave() }
        rows = [:]
    }

    func toggleAll() {
        let top = all.filter { $0.depth == 0 }.map(\.start)
        selected = selected.isSuperset(of: top) ? [] : Set(top)
        selectionChanged()
    }

    /// A list item includes the items nested in it, so only one of both is chosen.
    private func set(_ block: DocumentBlock, chosen isOn: Bool) {
        guard isOn else {
            selected.remove(block.start)
            return
        }
        for other in chosen where other.contains(block) || block.contains(other) {
            selected.remove(other.start)
        }
        selected.insert(block.start)
    }

    private func toggle(_ block: DocumentBlock) {
        // An item inside of a chosen one is highlighted with it, and goes with it.
        if let outer = chosen.first(where: { $0.contains(block) }) {
            set(outer, chosen: false)
        } else {
            set(block, chosen: !selected.contains(block.start))
        }
        UISelectionFeedbackGenerator().selectionChanged()
        selectionChanged()
    }

    private func selectionChanged() {
        withAnimation(.quick) { editor.state.selectedCount = selected.count }
        guard !selected.isEmpty || !editor.state.isFormattingFromKeyboard else {
            editor.showFormattingAtCaret()
            return view.setNeedsLayout()
        }
        let ranges = chosen.map(\.range)
        let perBlock = ranges.map { range in
            editor.spans.filter { NSIntersectionRange($0.range, range).length > 0 }
        }
        // Shown as active is what all of them have.
        var common = Set((perBlock.first ?? []).map(\.kind))
        for spans in perBlock { common.formIntersection(spans.map(\.kind)) }
        let levels = Set(perBlock.map { $0.first { $0.kind == .heading }?.a })
        editor.showFormatting(
            (perBlock.first ?? []).filter {
                common.contains($0.kind) && ($0.kind != .heading || levels.count == 1)
            })
        view.setNeedsLayout()
        UIView.animate(withDuration: 0.2) { self.view.layoutIfNeeded() }
    }

    /// The first line there is to see, which in a callout is the one below its tag.
    private func firstLine(of block: DocumentBlock) -> CGRect {
        let line = editor.area(of: NSRange(location: block.start, length: 1))
        guard (view.textStorage.attribute(.line, at: block.start, effectiveRange: nil) as? LineStyle)?.isAlertTag == true
        else { return line }
        let paragraph = view.textStorage.mutableString.paragraphRange(for: NSRange(location: block.start, length: 0))
        let next = NSMaxRange(paragraph)
        return line.height < 4 && next < block.end ? editor.area(of: NSRange(location: next, length: 1)) : line
    }

    /// Puts marks and highlights where the blocks on screen are; called whenever the text scrolls.
    func layout() {
        view.bringSubviewToFront(handle)
        guard isSelecting else { return }
        let visible = editor.visibleCharacters
        let chosen = chosen
        var old = rows
        rows = [:]
        for block in all where NSIntersectionRange(block.range, visible).length > 0 {
            let isNew = old[block.start] == nil
            let row = old.removeValue(forKey: block.start) ?? BlockRow(theme: editor.theme)
            if isNew {
                let text = (editor.text as NSString).substring(with: block.range)
                row.mark.accessibilityLabel = PlinthCore.parse(text).blocks.first?.plainText
                row.mark.onActivate = { [weak self] in self?.toggle(block) }
            }
            rows[block.start] = row
            let place = {
                row.highlight.frame = self.frame(of: block)
                let line = self.firstLine(of: block)
                row.mark.center = CGPoint(x: self.view.pageFrame.maxX - PageMetrics.marks, y: line.midY)
            }
            if isNew {
                UIView.performWithoutAnimation(place)
                view.insertSubview(row.highlight, aboveSubview: view.page)
                view.addSubview(row.mark)
                row.appear()
            } else {
                place()
            }
            row.setChosen(
                selected.contains(block.start), within: chosen.contains { $0.contains(block) })
        }
        for row in old.values { row.remove() }
    }

    // MARK: Handle

    /// Keeps the handle beside the block that is being written.
    func caretMoved() {
        let shows = editor.state.isEditing && !isSelecting && drag == nil && view.selectedRange.length == 0
            && view.textStorage.length > 0
        if shows {
            let caret = min(view.selectedRange.location, view.textStorage.length - 1)
            let text = view.textStorage.mutableString
            let paragraph = text.paragraphRange(for: NSRange(location: caret, length: 0))
            let isBlank = text.substring(with: paragraph).allSatisfy(\.isWhitespace)
            let line = editor.area(of: NSRange(location: paragraph.location, length: 1))
            if !isBlank, !line.isNull {
                let center = CGPoint(x: view.pageFrame.maxX - PageMetrics.marks, y: line.midY)
                if handle.isHidden {
                    handle.center = center
                    handle.isHidden = false
                }
                UIView.animate(springDuration: 0.25, bounce: 0.1) {
                    self.handle.center = center
                    self.handle.alpha = 1
                }
                return
            }
        }
        guard !handle.isHidden else { return }
        handle.isHidden = true
        handle.alpha = 0
    }

    @objc private func handleTapped() {
        UISelectionFeedbackGenerator().selectionChanged()
        beginSelection(at: view.selectedRange.location)
    }

    // MARK: Gestures

    @objc private func picked() {
        if let block = block(at: pick.location(in: view)) { toggle(block) }
    }

    @objc private func pressed(_ recognizer: UILongPressGestureRecognizer) {
        let point = recognizer.location(in: view)
        switch recognizer.state {
        case .began:
            let target = recognizer === handlePress
                ? all.last { $0.start <= view.selectedRange.location && view.selectedRange.location <= $0.end }
                : block(at: touchDown)
            guard let target else { return }
            let outer = chosen.first { $0.contains(target) } ?? target
            let blocks = selected.contains(outer.start) ? chosen : [target]
            lift(blocks, at: recognizer === handlePress ? point : touchDown)
            drag?.move(to: point)
        case .changed:
            drag?.move(to: point)
        case .ended:
            // A quick finger is further than where it was last heard of.
            drag?.move(to: point)
            finishDrag()
        default:
            drag?.cancel()
            drag = nil
            caretMoved()
        }
    }

    private func lift(_ blocks: [DocumentBlock], at point: CGPoint) {
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        let visible = view.bounds.insetBy(dx: 0, dy: -20)
        let cards = blocks.compactMap { block -> (DocumentBlock, BlockCard)? in
            let frame = frame(of: block)
            guard frame.intersects(visible) else { return nil }
            return (block, BlockCard(picture: editor.picture(of: block.range, in: frame), frame: frame, theme: editor.theme))
        }
        drag = BlockDrag(view: view, theme: editor.theme, blocks: blocks, cards: cards, point: point)
        drag?.findTarget = { [unowned self] in target(for: blocks, at: $0) }
        drag?.onMove = { [unowned self] in
            handle.isHidden = true
            endSelection()
        }
    }

    /// The place nearest to `point` where `moved` can go, and the line to show there.
    private func target(for moved: [DocumentBlock], at point: CGPoint) -> BlockDrag.Target? {
        let visible = editor.visibleCharacters
        let areItems = moved.allSatisfy(\.list)
        let page = view.pageFrame
        var best: (distance: CGFloat, target: BlockDrag.Target)?
        for block in all where NSIntersectionRange(block.range, visible).length > 0 {
            guard areItems || block.depth == 0, !moved.contains(where: { $0.start == block.start || $0.contains(block) })
            else { continue }
            let area = area(of: block)
            let x = page.minX + 22 + CGFloat(block.depth) * 18
            for (after, y) in [(false, area.minY), (true, area.maxY)] {
                let distance = abs(y - point.y)
                if let best, best.distance <= distance { continue }
                let space: CGFloat = block.list ? 0 : 7
                let line = CGRect(x: x, y: y + (after ? space : -space) - 1.25, width: page.maxX - 22 - x, height: 2.5)
                best = (distance, .init(start: block.start, after: after, line: line))
            }
        }
        return best?.target
    }

    private func finishDrag() {
        guard let drag else { return }
        self.drag = nil
        defer { caretMoved() }
        guard drag.isMoving else {
            drag.cancel()
            // Holding without moving chooses the block.
            guard let first = drag.blocks.first, !view.isFirstResponder else { return }
            if !isSelecting {
                beginSelection(at: first.start)
            } else if !selected.contains(first.start) {
                toggle(first)
            }
            return
        }
        guard let target = drag.target,
            let edit = PlinthCore.move(
                editor.text, from: drag.blocks.map(\.start), to: target.start, after: target.after)
        else { return drag.cancel() }
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        let moved = NSRange(location: edit.selectStart, length: edit.selectEnd - edit.selectStart)
        change(edit, stage: drag)
        let places = units(in: moved)
        drag.land(on: places.count == drag.blocks.count ? places.map(frame) : [])
    }

    @objc private func swiped() {
        let point = swipe.location(in: view)
        switch swipe.state {
        case .began:
            let start = CGPoint(x: point.x - swipe.translation(in: view).x, y: point.y - swipe.translation(in: view).y)
            guard let block = block(at: start) else { return }
            if isSelecting, start.x > view.pageFrame.maxX - 60 {
                sweep = (!selected.contains(block.start), [])
                sweepOver(block)
            } else {
                slide = Slide(
                    block: block, in: view, editor: editor, frame: frame(of: block),
                    isChosen: selected.contains(block.start), indents: view.isFirstResponder)
            }
        case .changed:
            if sweep != nil, let block = block(at: point) { sweepOver(block) }
            slide?.move(by: swipe.translation(in: view).x)
        case .ended:
            if let slide {
                if slide.isFar, slide.indents {
                    let line = NSRange(location: slide.block.start, length: 0)
                    editor.perform(slide.distance > 0 ? .indent : .outdent, at: line)
                } else if slide.isFar {
                    if isSelecting { toggle(slide.block) } else { beginSelection(at: slide.block.start) }
                }
                slide.end()
            }
            (slide, sweep) = (nil, nil)
        default:
            slide?.end()
            (slide, sweep) = (nil, nil)
        }
    }

    private func sweepOver(_ block: DocumentBlock) {
        guard let adds = sweep?.adds, sweep?.passed.insert(block.start).inserted == true else { return }
        guard selected.contains(block.start) != adds else { return }
        set(block, chosen: adds)
        UISelectionFeedbackGenerator().selectionChanged()
        selectionChanged()
    }

    // MARK: Changing

    /// Outermost blocks that lie in `range`.
    private func units(in range: NSRange) -> [DocumentBlock] {
        let inside = all.filter { $0.start >= range.location && $0.end <= NSMaxRange(range) }
        return inside.filter { block in !inside.contains { $0.contains(block) } }
    }

    /// Applies `edit` without moving the view; what was there before fades away.
    private func change(_ edit: TextEdit, stage: BlockDrag? = nil) {
        let offset = view.contentOffset
        let before = view.snapshotView(afterScreenUpdates: false)
        stage?.clear()
        editor.apply(edit)
        if !view.isFirstResponder { view.selectedRange.length = 0 }
        view.layoutIfNeeded()
        let end = max(-view.adjustedContentInset.top, view.contentSize.height + view.adjustedContentInset.bottom - view.bounds.height)
        view.setContentOffset(CGPoint(x: 0, y: min(offset.y, end)), animated: false)
        guard let before, let parent = view.superview else { return }
        before.frame = view.frame
        before.isUserInteractionEnabled = false
        parent.insertSubview(before, aboveSubview: view)
        UIView.animate(withDuration: 0.22) { before.alpha = 0 } completion: { _ in before.removeFromSuperview() }
    }

    func copySelection() {
        guard let text = PlinthCore.blocks(editor.text, at: selected.sorted()) else { return }
        UIPasteboard.general.string = text
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        endSelection()
    }

    func cutSelection() {
        UIPasteboard.general.string = PlinthCore.blocks(editor.text, at: selected.sorted())
        remove("已剪下")
    }

    func deleteSelection() { remove("已刪除") }

    private func remove(_ verb: String) { take(notice: "\(verb) \(selected.count) 個區塊") }

    /// Markdown of what is chosen.
    var selectedText: String? { PlinthCore.blocks(editor.text, at: selected.sorted())?.dedented }

    /// Takes the chosen blocks out of the note, and puts `link` in their place if there is one.
    /// `undo` is run when that is taken back.
    func take(leaving link: String? = nil, notice: String, undo: @escaping @MainActor () -> Void = {}) {
        let starts = selected.sorted()
        let edit = link.map { PlinthCore.replaceBlocks(editor.text, at: starts, with: $0) }
            ?? PlinthCore.deleteBlocks(editor.text, at: starts)
        guard let edit else { return }
        endSelection()
        change(edit)
        let after = editor.text
        editor.onNotice(notice) { [weak editor] in
            // Something else may have been written in the meantime.
            guard let editor, editor.text == after else { return }
            editor.textView.undoManager?.undo()
            undo()
        }
    }

    func duplicateSelection() {
        guard let edit = PlinthCore.duplicateBlocks(editor.text, at: selected.sorted()) else { return }
        change(edit)
        selected = Set(units(in: NSRange(location: edit.selectStart, length: edit.selectEnd - edit.selectStart)).map(\.start))
        selectionChanged()
    }

    /// Runs a formatting command on everything that is chosen. Neighbors are changed together, so
    /// that they become one list or one quote.
    func format(_ command: Command) {
        if selected.isEmpty {
            // An empty line is no block yet.
            guard editor.state.isFormattingFromKeyboard else { return }
            editor.perform(command)
            let caret = view.selectedRange.location
            selected = all.last { $0.start <= caret && caret <= $0.end }.map { [$0.start] } ?? []
            return selectionChanged()
        }
        let blocks = all
        var runs: [NSRange] = []
        var last: DocumentBlock?
        for block in blocks {
            if let last, last.contains(block) { continue }
            if selected.contains(block.start) {
                if let run = runs.last, last.map({ selected.contains($0.start) }) == true {
                    runs[runs.count - 1] = NSUnionRange(run, block.range)
                } else {
                    runs.append(block.range)
                }
            }
            last = block
        }
        var results: [NSRange] = []
        // From the end, so that the earlier ranges stay where they are.
        for run in runs.reversed() {
            guard let edit = PlinthCore.edit(editor.text, selection: run, command: command) else {
                results.append(run)
                continue
            }
            change(edit)
            let growth = edit.text.utf16.count - (edit.end - edit.start)
            results = results.map { NSRange(location: $0.location + growth, length: $0.length) }
            results.append(NSRange(location: edit.selectStart, length: edit.selectEnd - edit.selectStart))
        }
        selected = Set(results.flatMap(units).map(\.start))
        UISelectionFeedbackGenerator().selectionChanged()
        selectionChanged()
    }
}

extension BlockController: UIGestureRecognizerDelegate {
    func gestureRecognizer(_ recognizer: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        if touch.view?.isDescendant(of: handle) == true || editor.suggestions.contains(touch.view) { return false }
        switch recognizer {
        case pick: return isSelecting
        case press:
            touchDown = touch.location(in: view)
            return isSelecting || !view.isFirstResponder
        default: return isSelecting || view.selectedRange.length == 0
        }
    }

    func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
        guard drag == nil, view.markedTextRange == nil else { return false }
        let point = recognizer.location(in: view)
        if view.header?.frame.contains(point) == true { return false }
        guard recognizer === swipe else { return recognizer === pick || block(at: touchDown) != nil }
        let way = swipe.translation(in: view)
        let start = CGPoint(x: point.x - way.x, y: point.y - way.y)
        if isSelecting, start.x > view.pageFrame.maxX - 60 { return block(at: start) != nil }
        // The edge of the screen belongs to going back.
        guard start.x > 24, abs(way.x) > abs(way.y) * 1.6, let block = block(at: start) else { return false }
        return view.isFirstResponder ? block.list : way.x > 0
    }

    /// The gestures of the text view, and going back, wait until these are out of the question.
    func gestureRecognizer(
        _ recognizer: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer
    ) -> Bool {
        let own: [UIGestureRecognizer] = [press, pick, swipe]
        if own.contains(other) || other is UIScreenEdgePanGestureRecognizer { return false }
        return recognizer === swipe || other !== view.panGestureRecognizer
    }
}

// MARK: - Views

/// Mark and highlight of one block while blocks are being chosen.
@MainActor
private final class BlockRow {
    let highlight = UIView()
    let mark = BlockMark(frame: CGRect(x: 0, y: 0, width: 26, height: 26))
    private var isChosen: Bool?
    private var theme: Theme

    init(theme: Theme) {
        self.theme = theme
        highlight.layer.cornerRadius = 9
        highlight.layer.cornerCurve = .continuous
        highlight.isUserInteractionEnabled = false
        highlight.alpha = 0
        mark.contentMode = .center
        apply(theme)
    }

    func apply(_ theme: Theme) {
        self.theme = theme
        highlight.backgroundColor = theme.accent.soft
        isChosen = nil
    }

    func setChosen(_ isOn: Bool, within isInside: Bool) {
        guard isOn != isChosen || isInside else {
            mark.alpha = 1
            return
        }
        isChosen = isOn
        mark.accessibilityTraits = isOn ? [.button, .selected] : .button
        highlight.alpha = isOn ? 1 : 0
        mark.alpha = isInside ? 0.3 : 1
        let symbol = UIImage(
            systemName: isOn ? "checkmark.circle.fill" : "circle",
            withConfiguration: UIImage.SymbolConfiguration(pointSize: 20, weight: isOn ? .semibold : .light))
        mark.tintColor = isOn ? theme.accent.fill : theme.textDim.ui
        mark.image = symbol
        guard isOn else { return }
        mark.transform = CGAffineTransform(scaleX: 0.6, y: 0.6)
        UIView.animate(springDuration: 0.3, bounce: 0.35) { self.mark.transform = .identity }
    }

    func appear() {
        mark.transform = CGAffineTransform(translationX: 14, y: 0)
        UIView.animate(springDuration: 0.3, bounce: 0.1) { self.mark.transform = .identity }
    }

    func leave() {
        UIView.animate(withDuration: 0.2) {
            self.mark.alpha = 0
            self.highlight.alpha = 0
        } completion: { _ in self.remove() }
    }

    func remove() {
        mark.removeFromSuperview()
        highlight.removeFromSuperview()
    }
}

/// Stands for its block while blocks are being chosen without looking.
private final class BlockMark: UIImageView {
    var onActivate: () -> Void = {}

    override var isAccessibilityElement: Bool {
        get { true }
        set {}
    }

    override func accessibilityActivate() -> Bool {
        onActivate()
        return true
    }
}

/// Grip beside the block that is being written.
private final class BlockHandle: UIView {
    init() {
        super.init(frame: CGRect(x: 0, y: 0, width: 44, height: 44))
        let grip = UIImageView(
            image: UIImage(
                systemName: "line.3.horizontal",
                withConfiguration: UIImage.SymbolConfiguration(pointSize: 15, weight: .medium)))
        grip.frame = bounds
        grip.contentMode = .center
        addSubview(grip)
        isAccessibilityElement = true
        accessibilityLabel = "區塊"
        accessibilityHint = "點一下來選取，按住來拖曳"
        accessibilityTraits = .button
    }

    required init?(coder: NSCoder) { fatalError("not used") }
}

/// A block that follows the finger until it is far enough to be chosen, or indented.
@MainActor
private final class Slide {
    let block: DocumentBlock
    private(set) var isFar = false
    private(set) var distance: CGFloat = 0
    /// Goes both ways, and changes how deep an item is.
    let indents: Bool
    private let cover = UIView()
    private let text: UIImageView

    init(block: DocumentBlock, in view: MarkdownTextView, editor: NoteEditor, frame: CGRect, isChosen: Bool, indents: Bool) {
        self.block = block
        self.indents = indents
        cover.frame = frame
        cover.backgroundColor = editor.theme.editorBg.ui
        cover.clipsToBounds = true
        text = UIImageView(image: editor.picture(of: block.range, in: frame))
        text.frame = cover.bounds
        if isChosen {
            text.backgroundColor = editor.theme.accent.soft
            text.layer.cornerRadius = 9
        }
        cover.addSubview(text)
        view.addSubview(cover)
    }

    func move(by distance: CGFloat) {
        let distance = indents ? distance : max(0, distance)
        self.distance = distance
        // The further it is, the harder it pulls back.
        let pulled = 92 * (1 - 1 / (abs(distance) / 92 + 1))
        text.transform = CGAffineTransform(translationX: distance < 0 ? -pulled : pulled, y: 0)
        let isFar = abs(distance) > (indents ? 36 : 48)
        if isFar, !self.isFar { UIImpactFeedbackGenerator(style: .light).impactOccurred() }
        self.isFar = isFar
    }

    func end() {
        UIView.animate(springDuration: 0.32, bounce: 0.2) {
            self.text.transform = .identity
            if self.isFar { self.cover.backgroundColor = .clear }
        } completion: { _ in self.cover.removeFromSuperview() }
    }
}
