import SwiftUI

/// Makes files of a note and passes them to the share sheet.
struct ShareMenu: View {
    let path: String
    /// The text as it is now, or `nil` when it cannot be read.
    let text: () -> String?
    @Environment(Library.self) private var library

    var body: some View {
        Menu("分享", systemImage: "square.and.arrow.up") {
            ForEach(ExportFormat.all(for: path), id: \.self) { format in
                Button(format.title, systemImage: format.symbol) { share(as: format) }
            }
        }
    }

    private func share(as format: ExportFormat) {
        guard let text = text() else { return library.notice = .init(text: "無法讀取這則筆記") }
        Task {
            do {
                present(try await NoteExport.files(of: text, path: path, as: format))
            } catch NoteExport.Failure.notTypeset(let message) {
                library.notice = .init(text: message.map { "無法輸出：\($0.words)" } ?? "無法輸出這則筆記")
            } catch NoteExport.Failure.tooLong {
                library.notice = .init(text: "這則筆記太長，放不進一張圖片")
            } catch {
                library.notice = .init(text: "無法輸出這則筆記")
            }
        }
    }

    private func present(_ files: [URL]) {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        guard var top = scenes.compactMap(\.keyWindow).first?.rootViewController else { return }
        while let next = top.presentedViewController, !next.isBeingDismissed { top = next }
        let sheet = UIActivityViewController(activityItems: files, applicationActivities: nil)
        // On an iPad it is a popover, which needs a place; the menu it came from is gone.
        sheet.popoverPresentationController?.sourceView = top.view
        sheet.popoverPresentationController?.sourceRect = CGRect(
            x: top.view.bounds.midX, y: top.view.bounds.midY, width: 0, height: 0)
        sheet.popoverPresentationController?.permittedArrowDirections = []
        top.present(sheet, animated: true)
    }
}
