import SwiftUI

/// The card of `![[note]]`.
struct EmbedCard: View {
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
struct PageLink: View {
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
                Image(systemName: "doc.text").font(.system(size: 18, weight: .medium)).frame(width: 18)
                    .foregroundStyle(isMissing ? theme.textDim.color : theme.text.color)
                VStack(alignment: .leading, spacing: 2) {
                    BoldText(title, size: size).lineLimit(1)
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
            .frame(minHeight: (size * Rhythm.card).rounded())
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
struct WebCard: View {
    let title: String
    let link: WebLink
    let size: CGFloat
    @State private var icon: UIImage?
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL

    var body: some View {
        Button { openURL(link.url) } label: {
            HStack(spacing: 13) {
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
                    BoldText(title, size: size * 0.94)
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
            .frame(minHeight: (size * Rhythm.card).rounded())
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

/// Bold text in the font of notes, also in one without a bold face.
struct BoldText: View {
    private let text: String
    private let size: CGFloat

    init(_ text: String, size: CGFloat) { (self.text, self.size) = (text, size) }

    var body: some View {
        let text = Text(text).font(.document(size, bold: true))
        text.overlay(alignment: .topLeading) {
            if Typeface.current.lacksBold {
                text.thickened(size)
            }
        }
    }
}

extension View {
    /// Lies over the same text and makes it heavier on every side, as the outline in the editor does.
    func thickened(_ size: CGFloat) -> some View {
        let step = size * Typeface.heavier
        return ZStack {
            offset(x: step)
            offset(x: step / 2, y: -step / 2)
            offset(x: step / 2, y: step / 2)
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
