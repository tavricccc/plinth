import SwiftUI

/// Links to other notes, carried through `URL`, which does not accept every file name.
enum NoteLink {
    static let scheme = "plinth-note"

    static func url(for link: String) -> URL? {
        if let url = URL(string: link), url.scheme != nil { return url }
        return url("note", link)
    }

    /// Address of the note in `![[target]]`.
    static func url(forEmbed target: String) -> URL? { url("embed", target) }

    private static func url(_ kind: String, _ target: String) -> URL? {
        var parts = URLComponents()
        parts.scheme = scheme
        parts.host = "open"
        parts.queryItems = [URLQueryItem(name: kind, value: target)]
        return parts.url
    }

    /// Target of `![[target]]`; `nil` for other links.
    static func embed(of link: String) -> String? {
        guard link.hasPrefix(scheme + ":") else { return nil }
        return URLComponents(string: link)?.queryItems?.first { $0.name == "embed" }?.value
    }

    static func target(of link: String) -> String {
        guard link.hasPrefix(scheme + ":") else { return link }
        return URLComponents(string: link)?.queryItems?.first?.value ?? link
    }
}

/// A finished note with real tables and pictures.
struct ReadingView: View {
    let note: ParsedNote
    let folder: URL
    /// Heading to scroll to.
    @Binding var target: Int?
    /// Stands above the text.
    var header: AnyView?
    let toggle: (Int) -> Void

    var body: some View {
        ScrollViewReader { scroll in
            PageScroll {
                header
                BlockList(blocks: note.blocks, anchors: note.headings.map(\.utf16Start))
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.trailing, PageMetrics.trailing - PageMetrics.padding)
            }
            .onChange(of: target) {
                guard let target else { return }
                withAnimation(.glide) { scroll.scrollTo(target, anchor: .top) }
                self.target = nil
            }
        }
        .environment(\.noteFolder, folder)
        .environment(\.toggleTask, toggle)
        .accessibilityIdentifier("reading")
    }
}

/// A sheet of paper that scrolls. It goes on below whatever is on it.
struct PageScroll<Content: View>: View {
    @ViewBuilder let content: Content
    @State private var viewport: CGFloat = 0
    @Environment(\.theme) private var theme

    var body: some View {
        ScrollView {
            VStack(spacing: 0) { content }
                .padding([.top, .horizontal], PageMetrics.padding)
                .padding(.bottom, 96)
                .frame(maxWidth: .infinity, minHeight: max(0, viewport - 4), alignment: .top)
                .background {
                    // The sheet has no end.
                    Color.clear.paper(theme, radius: PageMetrics.radius, fill: theme.editorBg.color)
                        .padding(.bottom, -PageMetrics.overhang)
                }
                .frame(maxWidth: 740)
                .padding(.horizontal, PageMetrics.margin)
                .padding(.top, 4)
                .frame(maxWidth: .infinity)
        }
        .softTopEdge()
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { viewport = $0 }
    }
}

private struct SelectsTextKey: EnvironmentKey { static let defaultValue = true }
private struct ShowsLinkCardsKey: EnvironmentKey { static let defaultValue = true }
private struct NoteFolderKey: EnvironmentKey { static let defaultValue = Vault.root }
private struct ToggleTaskKey: EnvironmentKey { static let defaultValue: (Int) -> Void = { _ in } }

private struct OpenPictureKey: EnvironmentKey { static let defaultValue: (URL) -> Void = { _ in } }
private struct KeepPictureKey: EnvironmentKey { static let defaultValue: ((Span) -> Void)? = nil }
private struct RemovePictureKey: EnvironmentKey { static let defaultValue: (Span) -> Void = { _ in } }

extension EnvironmentValues {
    var openPicture: (URL) -> Void {
        get { self[OpenPictureKey.self] }
        set { self[OpenPictureKey.self] = newValue }
    }
    var removePicture: (Span) -> Void {
        get { self[RemovePictureKey.self] }
        set { self[RemovePictureKey.self] = newValue }
    }
    /// Saves a picture on the web in the vault; `nil` where that is not possible.
    var keepPicture: ((Span) -> Void)? {
        get { self[KeepPictureKey.self] }
        set { self[KeepPictureKey.self] = newValue }
    }
}

extension EnvironmentValues {
    /// Holding text selects it, which does not go together with a menu.
    var selectsText: Bool {
        get { self[SelectsTextKey.self] }
        set { self[SelectsTextKey.self] = newValue }
    }
    /// Links on a line of their own stand as cards, which ask the site for its icon.
    var showsLinkCards: Bool {
        get { self[ShowsLinkCardsKey.self] }
        set { self[ShowsLinkCardsKey.self] = newValue }
    }
    var noteFolder: URL {
        get { self[NoteFolderKey.self] }
        set { self[NoteFolderKey.self] = newValue }
    }
    fileprivate var toggleTask: (Int) -> Void {
        get { self[ToggleTaskKey.self] }
        set { self[ToggleTaskKey.self] = newValue }
    }
}

struct BlockList: View {
    let blocks: [Block]
    /// Positions of the headings among `blocks`, as identifiers to scroll to.
    var anchors: [Int] = []
    var depth = 0
    @Environment(Appearance.self) private var appearance

    var body: some View {
        let ids = identifiers
        VStack(alignment: .leading, spacing: 0) {
            ForEach(blocks.indices, id: \.self) { i in
                BlockView(block: blocks[i], depth: depth).padding(.top, gap(above: i)).id(ids[i])
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func gap(above index: Int) -> CGFloat {
        guard index > 0 else { return 0 }
        let size = UIFontMetrics(forTextStyle: .body).scaledValue(for: appearance.textSize)
        // The items of a list inside of another one go on line by line.
        if depth > 0, case .list = blocks[index] { return 0 }
        let below = if case .heading = blocks[index - 1] { Rhythm.belowHeading } else { Rhythm.gap }
        let above = if case .heading = blocks[index] { Rhythm.aboveHeading } else { CGFloat(0) }
        return (size * (below + above)).rounded()
    }

    private var identifiers: [Int] {
        var headings = anchors.makeIterator()
        return blocks.indices.map { i in
            if case .heading = blocks[i], let anchor = headings.next() { return anchor }
            return -1 - i
        }
    }
}

private struct BlockView: View {
    let block: Block
    let depth: Int
    @Environment(\.theme) private var theme
    @Environment(\.toggleTask) private var toggleTask
    @Environment(\.showsLinkCards) private var showsLinkCards
    @Environment(\.selectsText) private var selectsText
    @Environment(Appearance.self) private var appearance

    private var size: CGFloat {
        UIFontMetrics(forTextStyle: .body).scaledValue(for: appearance.textSize)
    }

    var body: some View {
        switch block {
        case .heading(let level, let runs):
            RunsView(runs: runs, size: size * TextScale.heading(level), weight: .bold, line: Rhythm.headingLine)
                .accessibilityAddTraits(.isHeader)
        case .paragraph(let runs):
            if showsLinkCards, depth == 0, runs.count == 1, let link = runs[0].link,
                let web = WebLink(runs[0].text == link ? link : WebLink.markdown(runs[0].text, link))
            {
                WebCard(title: web.isTitled ? runs[0].text : web.host, link: web, size: size)
            } else if showsLinkCards, depth == 0, runs.count == 1, let link = runs[0].link, let url = NoteLink.url(for: link),
                url.scheme == NoteLink.scheme, !link.hasPrefix("#")
            {
                PageLink(title: runs[0].text, url: url, size: size)
            } else {
                RunsView(runs: runs, size: size)
            }
        case .code(_, let text):
            ScrollView(.horizontal, showsIndicators: false) {
                Text(text.trimmingCharacters(in: .newlines))
                    .font(.system(size: size * 0.86, design: .monospaced))
                    .lineSpacing(size * 0.3)
                    .padding(14)
            }
            .background(theme.codeBlock.color, in: .rect(cornerRadius: 12))
            .foregroundStyle(theme.text.color)
            .selectable(selectsText)
        case .quote(let tag, let blocks):
            HStack(alignment: .firstTextBaseline, spacing: 0) {
                if let kind = tag.flatMap({ Theme.tags.firstIndex(of: $0) }) {
                    Image(systemName: Theme.alertSymbols[kind])
                        .font(.system(size: size, weight: .medium))
                        .foregroundStyle(theme.text.color)
                        .frame(width: ListMetrics.alertIcon - 7)
                        .padding(.trailing, 7)
                        .accessibilityLabel(Theme.titles[kind])
                }
                BlockList(blocks: blocks)
            }
            .padding(.leading, ListMetrics.quoteWidth)
            .overlay(alignment: .leading) { Capsule().fill(theme.quoteBar.color).frame(width: ListMetrics.quoteBar) }
        case .list(let start, let items):
            VStack(alignment: .leading, spacing: 0) {
                ForEach(items.indices, id: \.self) { i in
                    HStack(alignment: .firstTextBaseline, spacing: 0) {
                        marker(of: items[i], number: start.map { $0 + i })
                        BlockList(blocks: items[i].blocks, depth: depth + 1)
                            .strikethrough(items[i].checked == true)
                            .opacity(items[i].checked == true ? 0.58 : 1)
                    }
                }
            }
            // A list inside of another one is two columns further in.
            .padding(.leading, depth == 0 ? 0 : 2 * ListMetrics.column - ListMetrics.markerWidth)
        case .table(let table):
            TableView(table: table, size: size)
        case .math(let source):
            ScrollView(.horizontal, showsIndicators: false) {
                Text(source).font(.system(size: size * 0.9, design: .monospaced))
                    .foregroundStyle(theme.text.color)
            }
        case .rule:
            Capsule().fill(theme.rule.color).frame(height: 2).padding(.vertical, size * 0.7)
        }
    }

    @ViewBuilder
    private func marker(of item: Block.ListItem, number: Int?) -> some View {
        if let checked = item.checked {
            Button {
                if let at = item.taskUtf16 { toggleTask(at) }
            } label: {
                TodoBox(isDone: checked, side: 18)
                    .alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + size * 0.36 }
                    .contentShape(.rect.inset(by: -12))
            }
            .buttonStyle(.plain)
            .frame(width: ListMetrics.markerWidth, alignment: .leading)
            .accessibilityLabel(checked ? "已完成" : "未完成")
        } else if let number {
            Text("\(number).")
                .font(.document(size))
                .foregroundStyle(theme.textMuted.color)
                .fixedSize()
                .frame(width: ListMetrics.markerWidth - 7, alignment: .trailing)
                .padding(.trailing, 7)
        } else {
            Circle()
                .strokeBorder(theme.textMuted.color, lineWidth: depth.isMultiple(of: 2) ? 3 : 1)
                .frame(width: 5.5, height: 5.5)
                .alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + size * 0.36 }
                .frame(width: 23)
                .frame(width: ListMetrics.markerWidth, alignment: .leading)
                .accessibilityHidden(true)
        }
    }
}

/// The card of `![[note]]`.
private struct EmbedCard: View {
    let title: String
    let target: String
    let size: CGFloat
    @Environment(Library.self) private var library: Library?
    @Environment(\.noteFolder) private var folder

    var body: some View {
        if let url = NoteLink.url(forEmbed: target) {
            let embed = Links.embed(target, in: Vault.path(of: folder), of: library?.notes.map(\.id) ?? [])
            PageLink(title: title, url: url, size: size, detail: embed.detail, isMissing: embed == .missing)
        }
    }
}

/// The card of another note.
private struct PageLink: View {
    let title: String
    let url: URL
    let size: CGFloat
    var detail: String?
    var isMissing = false
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL

    var body: some View {
        Button { openURL(url) } label: {
            HStack(spacing: 13) {
                Image(systemName: "doc.text").font(.system(size: 18, weight: .medium))
                    .foregroundStyle(isMissing ? theme.textDim.color : theme.text.color)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(Font(UIFont.document(size, bold: true))).multilineTextAlignment(.leading)
                    if let detail {
                        Text(detail).font(Font(UIFont.document(size * 0.78)))
                            .foregroundStyle(theme.textMuted.color).lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
                if !isMissing {
                    Image(systemName: "chevron.right").font(.system(size: 12, weight: .medium))
                        .foregroundStyle(theme.textDim.color)
                }
            }
            .foregroundStyle(isMissing ? theme.textMuted.color : theme.text.color)
            .padding(.horizontal, 15)
            .frame(minHeight: size * 3.1)
            .background(theme.codeBlock.color, in: .rect(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.border.color) }
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle())
        .accessibilityLabel(title)
        .accessibilityValue(detail ?? "")
    }
}

/// The card of a page on the web.
private struct WebCard: View {
    let title: String
    let link: WebLink
    let size: CGFloat
    @State private var icon: UIImage?
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL

    var body: some View {
        Button { openURL(link.url) } label: {
            HStack(spacing: 12) {
                Group {
                    if let icon {
                        Image(uiImage: icon).resizable().scaledToFill().background(.white)
                    } else {
                        Image(systemName: "globe").font(.system(size: 16, weight: .medium))
                            .foregroundStyle(theme.textMuted.color)
                            .frame(maxWidth: .infinity, maxHeight: .infinity).background(theme.codeInline.color)
                    }
                }
                .frame(width: 34, height: 34)
                .clipShape(.rect(cornerRadius: 9))
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(Font(UIFont.document(size * 0.94, bold: true)))
                        .foregroundStyle(theme.text.color)
                    if link.isTitled {
                        Text(link.host).font(Font(UIFont.document(size * 0.78)))
                            .foregroundStyle(theme.textMuted.color)
                    }
                }
                .lineLimit(1)
                Spacer(minLength: 0)
                Image(systemName: "arrow.up.right").font(.system(size: 12, weight: .medium))
                    .foregroundStyle(theme.textDim.color)
            }
            .padding(.leading, 11)
            .padding(.trailing, 15)
            .frame(minHeight: size * 3.1)
            .background(theme.codeBlock.color, in: .rect(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.border.color) }
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle())
        .onAppear { icon = LinkPreviews.shared.icon(for: link) }
        .onReceive(NotificationCenter.default.publisher(for: LinkPreviews.changed)) { _ in
            icon = LinkPreviews.shared.icon(for: link)
        }
    }
}

private struct TableView: View {
    let table: Block.Table
    let size: CGFloat
    @Environment(\.theme) private var theme

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
                ForEach(table.rows.indices, id: \.self) { row in
                    GridRow {
                        ForEach(table.rows[row].indices, id: \.self) { column in
                            RunsView(
                                runs: table.rows[row][column], size: size * 0.92,
                                weight: row == 0 && table.hasHeader ? .semibold : .regular
                            )
                            .frame(maxWidth: 260, alignment: alignment(of: column))
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.vertical, 8)
                            .padding(.horizontal, 14)
                            .gridColumnAlignment(alignment(of: column).horizontal)
                        }
                    }
                    .background(row == 0 && table.hasHeader ? theme.tableHead.color : .clear)
                    if row < table.rows.count - 1 {
                        Rectangle().fill(theme.border.color).frame(height: 1)
                            .gridCellUnsizedAxes(.horizontal)
                    }
                }
            }
            .clipShape(.rect(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.border.color) }
        }
    }

    private func alignment(of column: Int) -> Alignment {
        guard table.alignments.indices.contains(column) else { return .leading }
        return switch table.alignments[column] {
        case "center": .center
        case "right": .trailing
        default: .leading
        }
    }
}

/// Text with its formatting; pictures and embedded notes stand on lines of their own.
private struct RunsView: View {
    let runs: [Run]
    let size: CGFloat
    var weight: Font.Weight = .regular
    /// Height of a line, next to the size of its text.
    var line = Rhythm.line
    @Environment(\.theme) private var theme
    @Environment(\.noteFolder) private var folder
    @Environment(\.selectsText) private var selectsText

    private enum Piece {
        case text(AttributedString)
        case picture(url: ImageReference, label: String)
        case note(target: String, label: String)
    }

    var body: some View {
        let pieces = pieces
        let gap = max(0, size * line - UIFont.document(size).lineHeight)
        VStack(alignment: .leading, spacing: 12) {
            ForEach(pieces.indices, id: \.self) { i in
                switch pieces[i] {
                case .text(let text):
                    Text(isMarked(text) ? withoutMarks(text) : text)
                        .lineSpacing(gap)
                        .selectable(selectsText)
                        .background(alignment: .topLeading) { marks(of: text, spacing: gap) }
                        .overlay(alignment: .topLeading) {
                            if let bold = bold(of: text) {
                                Text(bold).lineSpacing(gap).offset(x: size * 0.035)
                                    .allowsHitTesting(false).accessibilityHidden(true)
                            }
                        }
                        .tint(theme.ink)
                        .padding(.vertical, gap / 2)
                case .picture(let url, let label):
                    PictureView(reference: url, folder: folder, label: label)
                case .note(let target, let label):
                    EmbedCard(title: label, target: target, size: size)
                }
            }
        }
    }

    /// Whether colors behind words are drawn with round corners, which older systems cannot do.
    private func isMarked(_ text: AttributedString) -> Bool {
        if #available(iOS 18, *) { text.runs.contains { $0.backgroundColor != nil } } else { false }
    }

    private func withoutMarks(_ text: AttributedString) -> AttributedString {
        var text = text
        text.backgroundColor = nil
        return text
    }

    /// Only the colors behind the words. They are a view of their own because text that can be
    /// selected ignores its renderer.
    @ViewBuilder
    private func marks(of text: AttributedString, spacing: CGFloat) -> some View {
        if #available(iOS 18, *), isMarked(text) {
            text.runs.reduce(Text("")) { all, run in
                let piece = Text(withoutMarks(AttributedString(text[run.range])))
                guard let color = run.backgroundColor else { return all + piece }
                return all + piece.customAttribute(WordColor(color: color))
            }
            .lineSpacing(spacing)
            .textRenderer(WordColorRenderer(size: size))
            .accessibilityHidden(true)
        }
    }

    /// The same text with nothing but its bold parts to be seen. A font without a bold face gets heavier
    /// by drawing them once more, right beside themselves.
    private func bold(of text: AttributedString) -> AttributedString? {
        guard Typeface.current.lacksBold, text.runs.contains(where: { $0[BoldKey.self] == true }) else { return nil }
        var bold = text
        for run in text.runs {
            bold[run.range].backgroundColor = nil
            bold[run.range].underlineStyle = nil
            bold[run.range].strikethroughStyle = nil
            bold[run.range].link = nil
            if run[BoldKey.self] != true { bold[run.range].foregroundColor = .clear }
        }
        return bold
    }

    private enum BoldKey: AttributedStringKey {
        typealias Value = Bool
        static let name = "plinth.bold"
    }

    private var pieces: [Piece] {
        var pieces: [Piece] = []
        var text = AttributedString()
        func finish() {
            if !text.characters.allSatisfy(\.isWhitespace) { pieces.append(.text(text)) }
            text = AttributedString()
        }
        for run in runs {
            if let image = run.image {
                finish()
                pieces.append(.picture(url: image, label: run.text))
            } else if let target = run.embed {
                finish()
                pieces.append(.note(target: target, label: run.text))
            } else {
                var run = run
                // The space beside a picture or card is no indent.
                if text.characters.isEmpty, !pieces.isEmpty { run.text = String(run.text.trimmingPrefix(while: \.isWhitespace)) }
                text += styled(run)
            }
        }
        finish()
        return pieces
    }

    private func styled(_ run: Run) -> AttributedString {
        var text = AttributedString(run.text)
        let isSmall = run.sup || run.sub
        let isMono = run.code || run.math
        var font = Font.system(
            size: size * (isSmall ? 0.75 : isMono ? 0.9 : 1), weight: run.strong ? .semibold : weight,
            design: isMono ? .monospaced : .default)
        if !isMono {
            let isBold = run.strong || weight != .regular
            font = Font(UIFont.document(size * (isSmall ? 0.75 : 1), bold: isBold))
            if run.emphasis { font = Font(Typeface.current.font(size * (isSmall ? 0.75 : 1), bold: isBold, slanted: true)) }
            if isBold { text[BoldKey.self] = true }
        } else if run.emphasis {
            font = font.italic()
        }
        text.font = font
        text.foregroundColor = theme.text.color
        if run.strike { text.strikethroughStyle = .single }
        if run.code { text.backgroundColor = theme.codeInline.color }
        if run.mark { text.backgroundColor = theme.highlight.color }
        if isSmall { text.baselineOffset = run.sup ? size * 0.35 : -size * 0.15 }
        if let link = run.link {
            text.link = NoteLink.url(for: link)
            text.underlineStyle = .init(pattern: .solid, color: theme.textDim.color)
        }
        return text
    }
}

/// Color behind some words.
@available(iOS 18, *)
private struct WordColor: TextAttribute {
    let color: Color
}

/// Draws the colors behind words with round corners, as tall as the text instead of the line.
@available(iOS 18, *)
private struct WordColorRenderer: TextRenderer {
    let size: CGFloat

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        for line in layout {
            var chips: [(rect: CGRect, color: Color)] = []
            var isOpen = false
            for run in line {
                guard let chip = run[WordColor.self] else {
                    isOpen = false
                    continue
                }
                let bounds = run.typographicBounds
                let middle = bounds.origin.y - size * 0.36
                let rect = CGRect(
                    x: bounds.rect.minX - 2, y: middle - size * 0.65, width: bounds.width + 4, height: size * 1.3)
                if isOpen, let last = chips.last, last.color == chip.color {
                    chips[chips.count - 1].rect = last.rect.union(rect)
                } else {
                    chips.append((rect, chip.color))
                }
                isOpen = true
            }
            for chip in chips { context.fill(Path(roundedRect: chip.rect, cornerRadius: 4), with: .color(chip.color)) }
        }
    }
}

private extension View {
    @ViewBuilder
    func selectable(_ isOn: Bool) -> some View {
        if isOn { textSelection(.enabled) } else { self }
    }
}

private struct PictureView: View {
    let reference: ImageReference
    private var link: String { reference.url }
    @Environment(\.openPicture) private var openPicture
    @Environment(\.removePicture) private var removePicture
    @Environment(\.keepPicture) private var keepPicture
    let folder: URL
    let label: String
    @State private var image: UIImage?
    @State private var isMissing = false
    @Environment(\.theme) private var theme

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image).resizable().scaledToFit()
                    .frame(maxWidth: image.size.width, maxHeight: 560, alignment: .leading)
                    .clipShape(.rect(cornerRadius: 12))
                    .onTapGesture { if let file { openPicture(file) } }
            } else if isMissing {
                Text("\(isRemote ? "無法載入" : "找不到")圖片「\(link.removingPercentEncoding ?? link)」")
                    .font(.interface(15, style: .subheadline))
                    .foregroundStyle(theme.textMuted.color)
            } else {
                RoundedRectangle(cornerRadius: 12).fill(theme.cardBg.color).frame(height: 160)
            }
        }
        .accessibilityLabel(label.isEmpty ? "圖片" : label)
        .contextMenu {
            if let image {
                Button("拷貝圖片", systemImage: "doc.on.doc") { UIPasteboard.general.image = image }
            }
            if let span = reference.span, let keepPicture, isRemote, image != nil {
                Button("存入筆記庫", systemImage: "square.and.arrow.down") { keepPicture(span) }
            }
            if let span = reference.span {
                Button("刪除圖片", systemImage: "trash", role: .destructive) { removePicture(span) }
            }
        }
        .task(id: link) {
            image = nil
            isMissing = false
            await load()
        }
    }

    private var isRemote: Bool { RemotePicture.address(link) != nil }
    private var file: URL? { NoteEditor.localImage(link, in: folder) ?? RemotePicture.file(link) }

    private func load() async {
        if isRemote { _ = await RemotePicture.load(link) }
        guard let url = file, let (data, _) = try? await URLSession.shared.data(from: url),
            let picture = UIImage(data: data)
        else {
            isMissing = true
            return
        }
        image = await picture.byPreparingThumbnail(
            ofSize: CGSize(
                width: min(picture.size.width, 1400),
                height: min(picture.size.width, 1400) / picture.size.width * picture.size.height))
            ?? picture
    }
}
