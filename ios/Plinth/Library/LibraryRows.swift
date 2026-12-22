import SwiftUI

struct NoteRow: View {
    let note: Note
    let showsFolder: Bool
    @Environment(\.theme) private var theme
    @Environment(Library.self) private var library

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(note.name)
                .font(.interface(15, bold: true))
                .foregroundStyle(theme.text.color)
                .lineLimit(1)
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(note.modified.listLabel).layoutPriority(1)
                Text(note.excerpt.replacingOccurrences(of: "\n", with: " ")).lineLimit(1)
            }
            .font(.interface(13, style: .footnote))
            .foregroundStyle(theme.textMuted.color)
            if showsFolder, !note.folder.isEmpty {
                HStack(spacing: 5) {
                    Image(systemName: library.icon(of: note.folder).symbol).imageScale(.small)
                        .foregroundStyle(Hue.gray.symbol)
                    Text(note.folder).lineLimit(1)
                }
                .font(.interface(12, style: .caption))
                .foregroundStyle(theme.textMuted.color)
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }
}

/// A folder in the list.
struct FolderLabel: View {
    let name: String
    let symbol: String
    let color: Color
    let count: Int
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 14) {
            Image(systemName: symbol).font(.system(size: 17, weight: .medium)).foregroundStyle(color).frame(width: 24)
            Text(name).font(.interface(15, bold: true)).foregroundStyle(theme.text.color).lineLimit(1)
            Spacer()
            Text(count.formatted()).font(.interface(13, style: .footnote)).foregroundStyle(theme.textMuted.color)
            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(theme.textDim.color)
        }
        .frame(minHeight: 34)
    }
}

struct LocalFileRow: View {
    let file: LocalFile
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(file.name).font(.interface(15, bold: true)).foregroundStyle(theme.text.color)
            Text(file.place).font(.interface(13, style: .footnote)).foregroundStyle(theme.textMuted.color)
        }
        .lineLimit(1)
        .padding(.vertical, 8)
        .accessibilityElement(children: .combine)
    }
}
