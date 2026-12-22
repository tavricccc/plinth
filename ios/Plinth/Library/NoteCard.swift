import SwiftUI

/// A note as a small page that shows how it begins, with its name below.
struct NoteCard: View {
    let note: Note
    var isPinned = false
    var zoom: Namespace.ID?
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            page.zoomSource(note.id, in: zoom).paperShadow(theme)
            if let day = Day.date(of: note.id) {
                // The day of the week is in the name already.
                CardLabel(name: Day.name(of: day), detail: Day.relativeLabel(of: day))
            } else {
                CardLabel(name: note.name, detail: note.modified.listLabel)
            }
        }
        .contentShape(.rect)
    }

    private var page: some View {
        Color.clear
            .aspectRatio(CardMetrics.aspect, contentMode: .fit)
            .overlay { Miniature(lines: note.lines) }
            .flatPaper(theme)
            .overlay(alignment: .topTrailing) {
                if isPinned {
                    Image(systemName: "pin.fill")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(theme.textMuted.color)
                        .frame(width: 24, height: 24)
                        .background(theme.cardBg.color, in: .circle)
                        .padding(7)
                        .transition(.scale.combined(with: .opacity))
                }
            }
    }
}

/// The diary of today, also before anything is written in it.
struct TodayCard: View {
    let note: Note?
    var zoom: Namespace.ID?
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            Color.clear
                .aspectRatio(CardMetrics.aspect, contentMode: .fit)
                .overlay {
                    if let note {
                        Miniature(lines: note.lines)
                    } else {
                        Image(systemName: "square.and.pencil")
                            .font(.system(size: 24, weight: .regular))
                            .foregroundStyle(theme.textDim.color)
                    }
                }
                .flatPaper(theme)
                .zoomSource(Day.path(for: .now), in: zoom)
                .paperShadow(theme)
            CardLabel(name: Day.name(of: .now), detail: "今天")
        }
        .contentShape(.rect)
    }
}

/// The first lines of a note at the scale of the card they are on.
struct Miniature: View {
    /// Only where it does not stand next to the page.
    var name: String?
    let lines: [PreviewLine]
    @Environment(\.theme) private var theme

    var body: some View {
        GeometryReader { geometry in
            let unit = geometry.size.width / 100
            VStack(alignment: .leading, spacing: 2.6 * unit) {
                if let name {
                    Text(name)
                        .font(.document(8 * unit, bold: true))
                        .lineSpacing(unit)
                        .lineLimit(2)
                        .padding(.trailing, 6 * unit)
                        .padding(.bottom, 1.4 * unit)
                }
                ForEach(lines.indices, id: \.self) { PreviewLineView(line: lines[$0], unit: unit) }
            }
            .multilineTextAlignment(.leading)
            .foregroundStyle(theme.text.color)
            .padding(8.5 * unit)
            .frame(width: geometry.size.width, alignment: .topLeading)
            .frame(height: geometry.size.height, alignment: .topLeading)
            .clipped()
            .mask {
                LinearGradient(
                    stops: [.init(color: .black, location: 0.66), .init(color: .clear, location: 0.97)],
                    startPoint: .top, endPoint: .bottom)
            }
        }
        .accessibilityHidden(true)
    }
}

/// One of the first lines of a note. Text is 5.9 times as tall as `unit`.
struct PreviewLineView: View {
    let line: PreviewLine
    let unit: CGFloat
    @Environment(\.theme) private var theme

    var body: some View {
        let size = 5.9 * unit
        let text = Text(line.text).font(.document(size)).lineSpacing(1.3 * unit)
        Group {
            switch line.kind {
            case .heading(let level):
                Text(line.text).font(.document(size * (level == 1 ? 1.3 : 1.12), bold: true)).lineLimit(2)
            case .text:
                text.lineLimit(5).foregroundStyle(theme.text.color.opacity(0.72))
            case .bullet, .number:
                HStack(alignment: .firstTextBaseline, spacing: 2 * unit) {
                    if case .number(let mark) = line.kind {
                        Text(mark).font(.document(size)).foregroundStyle(theme.textMuted.color)
                    } else {
                        Circle().fill(theme.textMuted.color)
                            .frame(width: 1.7 * unit, height: 1.7 * unit)
                            .alignmentGuide(.firstTextBaseline) { $0[.bottom] + 1.4 * unit }
                    }
                    text.lineLimit(2).foregroundStyle(theme.text.color.opacity(0.72))
                }
            case .task(let isDone):
                HStack(alignment: .firstTextBaseline, spacing: 2.2 * unit) {
                    Image(systemName: isDone ? "checkmark.square.fill" : "square")
                        .font(.system(size: size))
                        .foregroundStyle(isDone ? theme.accent.fill.color : theme.textMuted.color)
                    text.lineLimit(1).strikethrough(isDone)
                        .foregroundStyle(theme.text.color.opacity(isDone ? 0.4 : 0.72))
                }
            case .quote:
                text.lineLimit(4).foregroundStyle(theme.text.color.opacity(0.72))
                    .padding(.leading, 4 * unit)
                    .overlay(alignment: .leading) {
                        Capsule().fill(theme.quoteBar.color).frame(width: 1.2 * unit)
                    }
            case .code:
                Text(line.text).font(.system(size: size * 0.86, design: .monospaced)).lineLimit(1)
                    .padding(.horizontal, 2.5 * unit)
                    .padding(.vertical, unit)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(theme.codeBlock.color, in: .rect(cornerRadius: 1.5 * unit))
            case .rule:
                Capsule().fill(theme.rule.color).frame(height: 1).padding(.vertical, 2 * unit)
            case .picture(let path):
                Thumbnail(path: path)
                    .frame(maxWidth: .infinity)
                    .frame(height: 42 * unit)
                    .clipShape(.rect(cornerRadius: 2.5 * unit))
            }
        }
        .padding(.leading, CGFloat(line.depth) * 5 * unit)
    }
}

/// A picture of the vault, decoded small.
private struct Thumbnail: View {
    let path: String
    @State private var image: UIImage?
    @Environment(\.theme) private var theme

    private static let cache = NSCache<NSString, UIImage>()

    var body: some View {
        theme.cardBg.color
            .overlay {
                if let image = image ?? Self.cache.object(forKey: path as NSString) {
                    Image(uiImage: image).resizable().scaledToFill()
                }
            }
            .task(id: path) {
                guard Self.cache.object(forKey: path as NSString) == nil else { return }
                let url = Vault.url(path)
                let loaded = await Task.detached(priority: .utility) {
                    PictureCache.thumbnail(of: url, side: 500)
                }.value
                guard let loaded else { return }
                Self.cache.setObject(loaded, forKey: path as NSString)
                image = loaded
            }
    }
}
