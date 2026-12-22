import SwiftUI

/// Text with its formatting; pictures stand on lines of their own, and so does an embedded note that is
/// all there is.
struct RunsView: View {
    let runs: [Run]
    let size: CGFloat
    var weight: Font.Weight = .regular
    /// Height of a line, next to the size of its text.
    var line = Rhythm.line
    @Environment(\.theme) private var theme
    @Environment(\.noteFolder) private var folder
    @Environment(\.selectsText) private var selectsText
    @Environment(\.isTicked) private var isTicked
    @Environment(\.displayScale) private var scale
    @Environment(\.standsAlone) private var standsAlone

    private enum Piece {
        case text(AttributedString)
        case picture(url: ImageReference, label: String)
        case note(target: String, label: String)
    }

    var body: some View {
        let pieces = pieces
        // The baseline is where the editor has it, whatever font there is.
        let font = UIFont.document(size, bold: weight != .regular)
        let height = (size * line).rounded()
        // Text is as tall as whole pixels are; the rest would add up from line to line.
        let drawn = (font.lineHeight * scale).rounded(.up) / scale
        let gap = max(0, height - font.lineHeight)
        let top = height / 2 + size * Rhythm.middle - font.ascender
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
                                Text(bold).lineSpacing(gap).offset(x: size * Typeface.heavier)
                                    .allowsHitTesting(false).accessibilityHidden(true)
                            }
                        }
                        .tint(theme.ink)
                        .padding(.top, top)
                        .padding(.bottom, height - drawn - top)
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
            } else if let target = run.embed, runs.count == 1, standsAlone {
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
        text.foregroundColor = isTicked ? theme.textDim.color : theme.text.color
        if run.strike || isTicked { text.strikethroughStyle = .single }
        if run.code { text.backgroundColor = theme.codeInline.color }
        if run.mark { text.backgroundColor = theme.highlight.color }
        if isSmall { text.baselineOffset = run.sup ? size * 0.35 : -size * 0.15 }
        if let url = run.link.flatMap(NoteLink.url(for:)) ?? run.embed.flatMap(NoteLink.url(forEmbed:)) {
            text.link = url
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
                let middle = bounds.origin.y - size * Rhythm.middle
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

private struct TickedKey: EnvironmentKey { static let defaultValue = false }
private struct StandsAloneKey: EnvironmentKey { static let defaultValue = true }

extension EnvironmentValues {
    /// The text is that of a task that is done.
    var isTicked: Bool {
        get { self[TickedKey.self] }
        set { self[TickedKey.self] = newValue }
    }
    /// The text is in no list and no quote, where links do not become cards.
    var standsAlone: Bool {
        get { self[StandsAloneKey.self] }
        set { self[StandsAloneKey.self] = newValue }
    }
}

extension View {
    @ViewBuilder
    func selectable(_ isOn: Bool) -> some View {
        if isOn { textSelection(.enabled) } else { self }
    }
}
