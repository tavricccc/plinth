import UIKit

/// Pictures of the notes, all in one folder that the desktop app uses as well.
enum Photo {
    static let folder = "assets"
    /// Small enough to sync without a storage bucket.
    private static let longestSide: CGFloat = 2000
    private static let limit = 1_300_000

    /// Saves `image` and returns the link to it in the note.
    @MainActor
    static func store(_ image: UIImage, for note: String) throws -> String {
        Links.picture(try save(image), from: Vault.folder(of: note))
    }

    /// Saves `image` and returns its path.
    @MainActor
    static func save(_ image: UIImage) throws -> String {
        let scale = min(1, longestSide / max(image.size.width, image.size.height) / image.scale)
        let size = CGSize(
            width: image.size.width * image.scale * scale, height: image.size.height * image.scale * scale)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        let smaller = UIGraphicsImageRenderer(size: size, format: format).image { context in
            UIColor.white.setFill()
            context.fill(CGRect(origin: .zero, size: size))
            image.draw(in: CGRect(origin: .zero, size: size))
        }
        let data = [0.85, 0.7, 0.5, 0.3].lazy
            .compactMap { smaller.jpegData(compressionQuality: $0) }
            .first { $0.count <= limit }
        guard let data else { throw CocoaError(.fileWriteUnknown) }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyyMMdd-HHmmss"
        return try Vault.locked {
            let path = Vault.freePath(formatter.string(from: .now), extension: "jpg", in: folder)
            try Vault.write(data, to: path)
            return path
        }
    }

    /// Copies the picture at `file`, which is not in the vault, and returns the link to it in the note.
    @MainActor
    static func keep(_ file: URL, for note: String) throws -> String {
        let data = try Data(contentsOf: file)
        guard data.count <= limit else {
            guard let image = UIImage(data: data) else { throw CocoaError(.fileReadCorruptFile) }
            return try store(image, for: note)
        }
        return try Vault.locked {
            let name = file.deletingPathExtension().lastPathComponent
            let path = Vault.freePath(name, extension: file.pathExtension, in: folder)
            try Vault.write(data, to: path)
            return Links.picture(path, from: Vault.folder(of: note))
        }
    }
}
