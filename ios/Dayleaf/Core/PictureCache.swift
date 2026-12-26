import UIKit

/// Pictures decoded at the size they are shown in.
final class PictureCache {
    /// Called on the main thread when a picture is ready to be drawn.
    var onLoad: () -> Void = {}
    private let cache = NSCache<NSString, UIImage>()
    /// The size each picture was last decoded for, which stands in while another one is on its way.
    private var latest: [String: String] = [:]
    private var loading: Set<String> = []

    func image(_ picture: LineStyle.Picture) -> UIImage? {
        let key = "\(picture.url.path)@\(Int(picture.size.width))"
        if let image = cache.object(forKey: key as NSString) { return image }
        let standIn = latest[picture.url.path].flatMap { cache.object(forKey: $0 as NSString) }
        guard loading.insert(key).inserted else { return standIn }
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let image = Self.thumbnail(of: picture.url, side: max(picture.size.width, picture.size.height) * 3)
            DispatchQueue.main.async {
                guard let self else { return }
                // A key that failed stays in `loading` and is not tried again and again.
                guard let image else { return }
                self.loading.remove(key)
                self.cache.setObject(image, forKey: key as NSString)
                self.latest[picture.url.path] = key
                self.onLoad()
            }
        }
        return standIn
    }

    /// The picture at `url`, at most `side` pixels on its longer side.
    static func thumbnail(of url: URL, side: CGFloat) -> UIImage? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
            .map { UIImage(cgImage: $0) }
    }

    /// Size in points of the picture at `url`, fitted into `width` and 420 points of height.
    static func size(of url: URL, fitting width: CGFloat) -> CGSize? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
            let info = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
            var w = (info[kCGImagePropertyPixelWidth] as? NSNumber).map({ CGFloat($0.doubleValue) }),
            var h = (info[kCGImagePropertyPixelHeight] as? NSNumber).map({ CGFloat($0.doubleValue) }),
            w > 0, h > 0
        else { return nil }
        if let turn = (info[kCGImagePropertyOrientation] as? NSNumber)?.intValue, turn >= 5 {
            swap(&w, &h)
        }
        let scale = min(width / w, 420 / h, 1)
        return CGSize(width: (w * scale).rounded(), height: (h * scale).rounded())
    }
}
