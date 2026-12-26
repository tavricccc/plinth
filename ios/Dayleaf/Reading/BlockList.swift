import SwiftUI

struct BlockList: View {
    let blocks: [Block]
    /// Positions of the headings among `blocks`, as identifiers to scroll to.
    var anchors: [Int] = []
    var depth = 0
    /// The first block is what a task says that is done.
    var isTicked = false
    @Environment(Appearance.self) private var appearance

    var body: some View {
        let ids = identifiers
        VStack(alignment: .leading, spacing: 0) {
            ForEach(blocks.indices, id: \.self) { i in
                BlockView(block: blocks[i], depth: depth).environment(\.isTicked, isTicked && i == 0)
                    .padding(.top, gap(above: i)).id(ids[i])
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
    @Environment(\.standsAlone) private var standsAlone
    @Environment(\.selectsText) private var selectsText
    @Environment(Appearance.self) private var appearance

    private var size: CGFloat {
        UIFontMetrics(forTextStyle: .body).scaledValue(for: appearance.textSize)
    }

    var body: some View {
        switch block {
        case .heading(let level, let runs):
            RunsView(runs: runs, size: (size * TextScale.heading(level)).rounded(), weight: .bold, line: Rhythm.headingLine)
                .accessibilityAddTraits(.isHeader)
        case .paragraph(let runs):
            if showsLinkCards, standsAlone, runs.count == 1, let link = runs[0].link,
                let web = WebLink(runs[0].text == link ? link : WebLink.markdown(runs[0].text, link))
            {
                WebCard(title: web.isTitled ? runs[0].text : web.host, link: web, size: size)
            } else if showsLinkCards, standsAlone, runs.count == 1, let link = runs[0].link, let url = NoteLink.url(for: link),
                url.scheme == NoteLink.scheme, !link.hasPrefix("#")
            {
                PageLink(title: runs[0].text, url: url, size: size)
            } else {
                RunsView(runs: runs, size: size)
            }
        case .code(_, let text):
            let textSize = (size * Rhythm.codeSize).rounded()
            let gap = (textSize * Rhythm.codeLine).rounded() - UIFont.monospacedSystemFont(ofSize: textSize, weight: .regular).lineHeight
            ScrollView(.horizontal, showsIndicators: false) {
                Text(text.trimmingCharacters(in: .newlines))
                    .font(.system(size: textSize, design: .monospaced))
                    .lineSpacing(gap)
                    .padding(.vertical, gap / 2 + (size * Rhythm.codeEdge).rounded())
                    .padding(.horizontal, 14)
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
                BlockList(blocks: blocks).environment(\.standsAlone, false)
            }
            .padding(.top, tag == nil ? 0 : 1)
            .padding(.leading, ListMetrics.quoteWidth)
            .overlay(alignment: .leading) { Capsule().fill(theme.quoteBar.color).frame(width: ListMetrics.quoteBar) }
        case .list(let start, let items):
            VStack(alignment: .leading, spacing: 0) {
                ForEach(items.indices, id: \.self) { i in
                    HStack(alignment: .firstTextBaseline, spacing: 0) {
                        marker(of: items[i], number: start.map { $0 + i })
                        BlockList(blocks: items[i].blocks, depth: depth + 1, isTicked: items[i].checked == true)
                    }
                }
            }
            .environment(\.standsAlone, false)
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
            Capsule().fill(theme.rule.color).frame(height: 2).frame(height: (size * Rhythm.line).rounded())
        }
    }

    @ViewBuilder
    private func marker(of item: Block.ListItem, number: Int?) -> some View {
        if let checked = item.checked {
            Button {
                if let at = item.taskUtf16 { toggleTask(at) }
            } label: {
                TodoBox(isDone: checked, side: 18)
                    .besideFirstLine(of: size)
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
                .frame(width: 5, height: 5)
                .besideFirstLine(of: size)
                .frame(width: 24)
                .frame(width: ListMetrics.markerWidth, alignment: .leading)
                .accessibilityHidden(true)
        }
    }
}
