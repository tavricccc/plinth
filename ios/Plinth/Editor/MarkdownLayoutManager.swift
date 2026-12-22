import UIKit

/// Draws everything that is not text: list markers, quote bars, code backgrounds, rules, pictures.
final class MarkdownLayoutManager: NSLayoutManager {
    var theme = Theme.all[0]
    /// Style of the empty line after a final line break, which belongs to no paragraph yet.
    var lastLine = LineStyle(textSize: 17, height: 29)
    var pictures = PictureCache()

    override func drawBackground(forGlyphRange glyphs: NSRange, at origin: CGPoint) {
        if let storage = textStorage, storage.length > 0 {
            let characters = characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)
            let text = storage.mutableString
            var location = characters.location
            while location < min(NSMaxRange(characters), text.length) {
                let paragraph = text.paragraphRange(for: NSRange(location: location, length: 0))
                if let style = storage.attribute(.line, at: paragraph.location, effectiveRange: nil)
                    as? LineStyle
                {
                    draw(style, of: paragraph, at: origin)
                }
                location = NSMaxRange(paragraph)
            }
        }
        super.drawBackground(forGlyphRange: glyphs, at: origin)
    }

    private func draw(_ style: LineStyle, of paragraph: NSRange, at origin: CGPoint) {
        var first: CGRect?
        var area = CGRect.null
        let glyphs = glyphRange(forCharacterRange: paragraph, actualCharacterRange: nil)
        enumerateLineFragments(forGlyphRange: glyphs) { rect, _, _, _, _ in
            let rect = rect.offsetBy(dx: origin.x, dy: origin.y)
            if first == nil { first = rect }
            area = area.union(rect)
        }
        guard let first else { return }
        let line = CGRect(
            x: first.minX, y: first.minY + style.before, width: first.width, height: style.height)

        if let edge = style.code {
            var corners: UIRectCorner = []
            if edge.contains(.top) { corners.formUnion([.topLeft, .topRight]) }
            if edge.contains(.bottom) { corners.formUnion([.bottomLeft, .bottomRight]) }
            theme.codeBlock.ui.setFill()
            UIBezierPath(
                roundedRect: area, byRoundingCorners: corners, cornerRadii: CGSize(width: 12, height: 12)
            ).fill()
        }
        if let card = style.card {
            let area = area.inset(by: UIEdgeInsets(top: style.before, left: 0, bottom: style.after, right: 0))
            draw(card, in: area, style: style)
        }
        if let kind = style.alert, style.isAlertEmpty || lineStyle(at: paragraph.location - 1)?.isAlertTag == true {
            let symbol = UIImage(
                systemName: Theme.alertSymbols[kind],
                withConfiguration: UIImage.SymbolConfiguration(pointSize: style.textSize, weight: .medium))
            if let icon = symbol?.withTintColor(theme.text.ui, renderingMode: .alwaysOriginal) {
                let column = area.minX + CGFloat(style.quoteDepth) * ListMetrics.quoteWidth
                icon.draw(at: CGPoint(
                    x: column + (ListMetrics.alertIcon - 7 - icon.size.width) / 2,
                    y: line.midY - icon.size.height / 2))
            }
        }
        for depth in 0..<style.quoteDepth {
            theme.quoteBar.ui.setFill()
            let x = area.minX + CGFloat(depth) * ListMetrics.quoteWidth
            // One bar over all paragraphs of the quote, round at its two ends.
            var corners: UIRectCorner = []
            if quoteDepth(at: paragraph.location - 1) <= depth { corners.formUnion([.topLeft, .topRight]) }
            if quoteDepth(at: NSMaxRange(paragraph)) <= depth { corners.formUnion([.bottomLeft, .bottomRight]) }
            let width = ListMetrics.quoteBar
            UIBezierPath(
                roundedRect: CGRect(x: x, y: area.minY, width: width, height: area.height),
                byRoundingCorners: corners, cornerRadii: CGSize(width: width / 2, height: width / 2)
            ).fill()
        }
        if style.isRule {
            theme.rule.ui.setFill()
            UIBezierPath(
                roundedRect: CGRect(x: line.minX, y: line.midY - 1, width: line.width, height: 2), cornerRadius: 1
            ).fill()
        }
        if let marker = style.marker {
            draw(marker, in: line, textStart: line.minX + style.indent, style: style)
        }
        if let table = style.table {
            table.draw(at: CGPoint(x: area.minX, y: area.maxY - style.after + 6))
        }
        if let picture = style.picture {
            let frame = CGRect(
                origin: CGPoint(x: area.minX + style.indent, y: area.maxY - style.after + 6),
                size: picture.size
            )
            UIBezierPath(roundedRect: frame, cornerRadius: 12).addClipAndDraw {
                if let image = pictures.image(picture) {
                    image.draw(in: frame)
                } else {
                    theme.cardBg.ui.setFill()
                    UIRectFill(frame)
                }
            }
        }
    }

    /// How many quotes the paragraph at `location` is in.
    private func quoteDepth(at location: Int) -> Int { lineStyle(at: location)?.quoteDepth ?? 0 }

    private func lineStyle(at location: Int) -> LineStyle? {
        guard let textStorage, textStorage.length > location, location >= 0 else { return nil }
        return textStorage.attribute(.line, at: location, effectiveRange: nil) as? LineStyle
    }

    private func draw(_ kind: LineStyle.Card, in area: CGRect, style: LineStyle) {
        let card = UIBezierPath(roundedRect: area.insetBy(dx: 0.5, dy: 0.5), cornerRadius: 12)
        theme.codeBlock.ui.setFill()
        card.fill()
        theme.border.ui.setStroke()
        card.stroke()
        func icon(_ name: String, _ size: CGFloat, _ color: UIColor, centerX: CGFloat) {
            let symbol = UIImage(
                systemName: name, withConfiguration: UIImage.SymbolConfiguration(pointSize: size, weight: .medium))
            guard let image = symbol?.withTintColor(color, renderingMode: .alwaysOriginal) else { return }
            image.draw(at: CGPoint(x: centerX - image.size.width / 2, y: area.midY - image.size.height / 2))
        }
        /// A second line below the text.
        func detail(_ text: String) {
            let size = style.textSize * 0.78
            let truncating = NSMutableParagraphStyle()
            truncating.lineBreakMode = .byTruncatingTail
            (text as NSString).draw(
                in: CGRect(
                    x: area.minX + style.indent, y: area.midY + style.textSize * 0.14,
                    width: area.width - style.indent - 36, height: size * 1.5),
                withAttributes: [
                    .font: UIFont.document(size), .foregroundColor: theme.textMuted.ui, .paragraphStyle: truncating,
                ])
        }
        let link: WebLink
        switch kind {
        case .page, .note:
            var note: NoteEmbed?
            if case .note(let embed) = kind { note = embed }
            let isMissing = note == .missing
            icon("doc.text", 18, isMissing ? theme.textDim.ui : theme.text.ui, centerX: area.minX + 24)
            if !isMissing { icon("chevron.right", 12, theme.textDim.ui, centerX: area.maxX - 20) }
            // While its marks are visible there is no room for more.
            if style.lift > 0, let text = note?.detail { detail(text) }
            return
        case .web(let page):
            link = page
        }
        icon("arrow.up.right", 12, theme.textDim.ui, centerX: area.maxX - 20)
        let frame = CGRect(x: area.minX + 11, y: area.midY - 17, width: 34, height: 34)
        let tile = UIBezierPath(roundedRect: frame, cornerRadius: 9)
        if let image = MainActor.assumeIsolated({ LinkPreviews.shared.icon(for: link) }) {
            // Many icons are meant for a white ground.
            UIColor.white.setFill()
            tile.fill()
            tile.addClipAndDraw { image.draw(in: frame) }
        } else {
            theme.codeInline.ui.setFill()
            tile.fill()
            icon("globe", 16, theme.textMuted.ui, centerX: frame.midX)
        }
        if link.isTitled { detail(link.host) }
    }

    private func draw(
        _ marker: LineStyle.Marker, in line: CGRect, textStart: CGFloat, style: LineStyle
    ) {
        let center = CGPoint(x: textStart - ListMetrics.markerWidth / 2 - 1, y: line.midY)
        switch marker {
        case .bullet(let level):
            let dot = UIBezierPath(
                ovalIn: CGRect(x: center.x - 2.5, y: center.y - 2.5, width: 5, height: 5))
            if level.isMultiple(of: 2) {
                theme.textMuted.ui.setFill()
                dot.fill()
            } else {
                theme.textMuted.ui.setStroke()
                dot.stroke()
            }
        case .number(let text):
            let label = NSAttributedString(
                string: text,
                attributes: [
                    .font: UIFont.document(style.textSize),
                    .foregroundColor: theme.textMuted.ui,
                ]
            )
            let size = label.size()
            let font = UIFont.document(style.textSize)
            label.draw(
                at: CGPoint(
                    x: textStart - 7 - size.width, y: line.minY + style.baseline - font.ascender))
        case .task(let done):
            let side: CGFloat = 18
            let box = UIBezierPath(
                roundedRect: CGRect(
                    x: center.x - side / 2 - 1, y: center.y - side / 2, width: side, height: side),
                cornerRadius: 5
            )
            guard done else {
                theme.textDim.ui.setStroke()
                box.lineWidth = 1.5
                box.stroke()
                return
            }
            theme.accent.fill.setFill()
            box.fill()
            let check = UIBezierPath()
            check.move(to: CGPoint(x: box.bounds.minX + 4.5, y: center.y + 0.5))
            check.addLine(to: CGPoint(x: box.bounds.minX + 7.8, y: center.y + 3.8))
            check.addLine(to: CGPoint(x: box.bounds.maxX - 4.5, y: center.y - 3.8))
            check.lineWidth = 2
            check.lineCapStyle = .round
            check.lineJoinStyle = .round
            theme.accent.onFill.setStroke()
            check.stroke()
        }
    }

    /// Backgrounds of inline code and highlights: as tall as the text, not as the line.
    override func fillBackgroundRectArray(
        _ rects: UnsafePointer<CGRect>, count: Int, forCharacterRange range: NSRange, color: UIColor
    ) {
        color.setFill()
        let style = textStorage?.attribute(.line, at: range.location, effectiveRange: nil) as? LineStyle
        for rect in UnsafeBufferPointer(start: rects, count: count) {
            let height = (style?.textSize ?? 17) * 1.3
            // A heading has space above its first line, a picture below its last.
            let top = rect.height > (style?.height ?? 0) + 1 ? style?.before ?? 0 : 0
            let middle = rect.minY + top + (style?.height ?? rect.height) / 2
            let pill = CGRect(
                x: rect.minX - 2, y: middle - height / 2, width: rect.width + 4, height: height)
            UIBezierPath(roundedRect: pill, cornerRadius: 4).fill()
        }
    }

    override func setExtraLineFragmentRect(
        _ rect: CGRect, usedRect: CGRect, textContainer: NSTextContainer
    ) {
        var rect = rect
        var used = usedRect
        rect.size.height = lastLine.height
        used.size.height = lastLine.height
        super.setExtraLineFragmentRect(rect, usedRect: used, textContainer: textContainer)
    }
}

private extension UIBezierPath {
    func addClipAndDraw(_ body: () -> Void) {
        guard let context = UIGraphicsGetCurrentContext() else { return }
        context.saveGState()
        addClip()
        body()
        context.restoreGState()
    }
}

/// Pictures decoded at the size they are shown in.
final class PictureCache {
    /// Called on the main thread when a picture is ready to be drawn.
    var onLoad: () -> Void = {}
    private let cache = NSCache<NSString, UIImage>()
    private var loading: Set<String> = []

    func image(_ picture: LineStyle.Picture) -> UIImage? {
        let key = "\(picture.url.path)@\(Int(picture.size.width))"
        if let image = cache.object(forKey: key as NSString) { return image }
        guard loading.insert(key).inserted else { return nil }
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let image = Self.thumbnail(of: picture.url, side: max(picture.size.width, picture.size.height) * 3)
            DispatchQueue.main.async {
                guard let self else { return }
                // A key that failed stays in `loading` and is not tried again and again.
                guard let image else { return }
                self.loading.remove(key)
                self.cache.setObject(image, forKey: key as NSString)
                self.onLoad()
            }
        }
        return nil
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
