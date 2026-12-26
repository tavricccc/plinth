import Accelerate
import ImageIO
import UIKit
import UniformTypeIdentifiers

/// Pictures of the notes, all in one folder that the desktop app uses as well.
enum Photo {
    static let folder = "assets"
    /// Small enough to sync without a storage bucket.
    private static let limit = 1_300_000
    /// Formats that all apps show.
    private static let common: [UTType] = [.png, .jpeg, .gif, .webP]

    /// The settings, with their names in the user defaults.
    static let compressesKey = "compressesPictures"
    static let qualityKey = "pictureQuality"
    static let defaultQuality = 84.0
    static let qualities = 30.0...100.0

    private struct File {
        var data: Data
        var ext: String
    }

    /// Saves the picture `data` as the settings say, and returns the link to it in the note.
    @MainActor
    static func store(_ data: Data, named name: String? = nil, for note: String) async throws -> String {
        Links.picture(try await save(data, named: name), from: Vault.folder(of: note))
    }

    /// Saves the picture `data` as the settings say, and returns its path.
    @MainActor
    static func save(_ data: Data, named name: String? = nil) async throws -> String {
        let defaults = UserDefaults.standard
        let compresses = defaults.object(forKey: compressesKey) as? Bool ?? true
        let quality = defaults.object(forKey: qualityKey) as? Double ?? defaultQuality
        // A large photo takes about a second.
        let file = try await Task.detached(priority: .userInitiated) {
            try prepared(data, quality: compresses ? UInt8(quality) : nil)
        }.value
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyyMMdd-HHmmss"
        return try Vault.locked {
            let path = Vault.freePath(name ?? formatter.string(from: .now), extension: file.ext, in: folder)
            try Vault.write(file.data, to: path)
            return path
        }
    }

    private static func prepared(_ data: Data, quality: UInt8?) throws -> File {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
            let type = CGImageSourceGetType(source).flatMap({ UTType($0 as String) })
        else { throw CocoaError(.fileReadCorruptFile) }

        let original: File? = data.count <= limit && common.contains(type)
            ? File(data: data, ext: type == .jpeg ? "jpg" : type.preferredFilenameExtension ?? "png") : nil
        // Without a quality everything stays as it is that can, and animations always do.
        let isAnimation = common.contains(type) && CGImageSourceGetCount(source) > 1
        if let original, quality == nil || isAnimation || type == .webP { return original }
        if let quality, let webP = webP(source, quality: quality) {
            if let original, original.data.count <= webP.count { return original }
            return File(data: webP, ext: "webp")
        }
        guard let image = UIImage(data: data) else { throw CocoaError(.fileReadCorruptFile) }
        return File(data: try jpeg(image), ext: "jpg")
    }

    private static func webP(_ source: CGImageSource, quality: UInt8) -> Data? {
        guard let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
            var width = properties[kCGImagePropertyPixelWidth] as? Int,
            var height = properties[kCGImagePropertyPixelHeight] as? Int
        else { return nil }
        // Photos lie on their side from 5 on.
        if properties[kCGImagePropertyOrientation] as? Int ?? 1 > 4 { swap(&width, &height) }
        return DayleafCore.webP(width: width, height: height, quality: quality) { width, height, pixels in
            draw(source, width: width, height: height, into: pixels)
        }
    }

    /// Draws the picture the right way up in sRGB, four bytes for each pixel with the alpha apart.
    private static func draw(
        _ source: CGImageSource, width: Int, height: Int, into pixels: UnsafeMutableRawPointer
    ) -> Bool {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: max(width, height),
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary),
            let context = CGContext(
                data: pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return false }
        context.interpolationQuality = .high
        // Nothing shines through at the edges when the sides are rounded.
        context.setBlendMode(.copy)
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        if ![.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo) {
            var buffer = vImage_Buffer(
                data: pixels, height: vImagePixelCount(height), width: vImagePixelCount(width),
                rowBytes: width * 4)
            vImageUnpremultiplyData_RGBA8888(&buffer, &buffer, vImage_Flags(kvImageNoFlags))
        }
        return true
    }

    /// For what has to become smaller or is of a format that Windows may not show.
    private static func jpeg(_ image: UIImage) throws -> Data {
        let scale = min(1, 2000 / max(image.size.width, image.size.height) / image.scale) * image.scale
        let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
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
        return data
    }
}
