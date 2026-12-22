import SwiftUI

struct PictureView: View {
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
