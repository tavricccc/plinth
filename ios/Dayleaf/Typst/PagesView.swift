import UIKit

/// A part of a page to be drawn.
struct PagePart: Sendable {
    var page: Int
    /// In points of the page.
    var rect: CGRect
    /// Pixels for each point.
    var scale: Double
    /// How the page looked when this was asked for.
    var print: String
    var isWhole: Bool

    var width: Int { max(1, Int((rect.width * scale).rounded())) }
    var height: Int { max(1, Int((rect.height * scale).rounded())) }
}

/// The pages of a document below each other. Each has a picture of all of it, and a sharp one of the part
/// on screen when it is magnified. A picture stays until there is a new one.
final class PagesView: UIScrollView, UIScrollViewDelegate {
    private static let gap: CGFloat = 12
    /// Beside the widest page.
    private static let side: CGFloat = 12
    /// Space around a place that is brought on screen.
    private static let margin: CGFloat = 24
    /// Pixels of a picture of a whole page, which takes four bytes for each.
    private static let mostPixels = 12_000_000.0

    var onTap: (TypstSpot) -> Void = { _ in }
    /// Something is on screen that has to be drawn.
    var onNeed: () -> Void = {}
    /// The user moved the pages since a place on them was last shown.
    private(set) var wasMoved = false

    var isShown = true {
        didSet {
            guard isShown != oldValue else { return }
            isUserInteractionEnabled = isShown
            if isShown { onNeed() }
        }
    }

    private let content = UIView()
    private var pages: [TypstPage] = []
    private var sheets: [PageSheet] = []
    /// Points on screen for each point of a page, before it is magnified.
    private var fit: CGFloat = 0
    private var laidOut = CGSize.zero
    /// Shown as soon as there is room.
    private var awaited: TypstSpot?
    private var keyboard = CGRect.null

    init() {
        super.init(frame: .zero)
        delegate = self
        maximumZoomScale = 6
        alwaysBounceVertical = true
        contentInsetAdjustmentBehavior = .always
        if #available(iOS 26.0, *) { topEdgeEffect.style = .soft }
        accessibilityIdentifier = "pages"
        addSubview(content)
        let once = UITapGestureRecognizer(target: self, action: #selector(tapped))
        let twice = UITapGestureRecognizer(target: self, action: #selector(tappedTwice))
        twice.numberOfTapsRequired = 2
        once.require(toFail: twice)
        addGestureRecognizer(once)
        addGestureRecognizer(twice)
        NotificationCenter.default.addObserver(
            self, selector: #selector(keyboardMoved), name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func apply(_ theme: Theme) {
        backgroundColor = .clear
        indicatorStyle = theme.dark ? .white : .default
        for sheet in sheets { sheet.apply(theme) }
        self.theme = theme
    }

    private var theme = Theme.all[0]

    // MARK: Pages

    func show(_ new: [TypstPage]) {
        let isSame = new.count == pages.count && zip(new, pages).allSatisfy { $0.width == $1.width && $0.height == $1.height }
        pages = new
        while sheets.count > new.count { sheets.removeLast().removeFromSuperview() }
        while sheets.count < new.count {
            let sheet = PageSheet()
            sheet.apply(theme)
            content.addSubview(sheet)
            sheets.append(sheet)
        }
        for (index, sheet) in sheets.enumerated() {
            sheet.accessibilityIdentifier = "page-\(index + 1)"
            sheet.accessibilityLabel = "第 \(index + 1) 頁，共 \(new.count) 頁"
        }
        if !isSame { arrange() }
        onNeed()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let width = bounds.width
        guard width > 0, bounds.height > 0 else { return }
        if laidOut.width != width {
            let place = laidOut.width > 0 ? center(at: 0.35) : nil
            laidOut = bounds.size
            zoomScale = 1
            arrange()
            if let place, awaited == nil { scroll(to: place) }
            onNeed()
        } else if laidOut.height != bounds.height {
            laidOut = bounds.size
            onNeed()
        }
        if let awaited, !sheets.isEmpty {
            self.awaited = nil
            scroll(to: awaited)
        }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        // A document that others are on top of needs none.
        if window == nil { for sheet in sheets { sheet.clear() } } else { onNeed() }
    }

    override func adjustedContentInsetDidChange() {
        super.adjustedContentInsetDidChange()
        // The bars are known only after the first layout.
        if !wasMoved, contentOffset.y <= 0, zoomScale == 1 { contentOffset.y = -adjustedContentInset.top }
    }

    /// Puts every page in its place.
    private func arrange() {
        guard bounds.width > 0 else { return }
        let sides = safeAreaInsets.left + safeAreaInsets.right
        let column = min(bounds.width - sides - 2 * Self.side, PageMetrics.widest)
        let widest = pages.map(\.width).max() ?? 0
        guard column > 0, widest > 0 else { return }
        fit = column / widest
        var top: CGFloat = 4
        for (page, sheet) in zip(pages, sheets) {
            let size = CGSize(width: page.width * fit, height: page.height * fit)
            let start = CGPoint(x: onPixel((bounds.width - sides - size.width) / 2), y: onPixel(top))
            sheet.place(CGRect(origin: start, size: size), fit: fit)
            top += size.height + Self.gap
        }
        let zoom = zoomScale
        let size = CGSize(width: bounds.width - sides, height: top)
        content.bounds = CGRect(origin: .zero, size: size)
        content.center = CGPoint(x: size.width * zoom / 2, y: size.height * zoom / 2)
        contentSize = CGSize(width: size.width * zoom, height: size.height * zoom)
        contentOffset = inside(contentOffset)
    }

    private func onPixel(_ value: CGFloat) -> CGFloat {
        let scale = max(traitCollection.displayScale, 1)
        return (value * scale).rounded() / scale
    }

    private func inside(_ offset: CGPoint) -> CGPoint {
        let insets = adjustedContentInset
        func clamp(_ value: CGFloat, _ low: CGFloat, _ high: CGFloat) -> CGFloat { min(max(value, low), max(low, high)) }
        return CGPoint(
            x: clamp(offset.x, -insets.left, contentSize.width + insets.right - bounds.width),
            y: clamp(offset.y, -insets.top, contentSize.height + insets.bottom - bounds.height))
    }

    /// What is on screen, in the coordinates of the pages before they are magnified.
    private var visible: CGRect { content.convert(bounds, from: self) }

    // MARK: Places

    /// Brings `spot` on screen, a third down from the top, unless it is there already.
    func show(_ spot: TypstSpot, always: Bool) {
        guard laidOut.width > 0, sheets.indices.contains(spot.page) else { return awaited = spot }
        wasMoved = false
        if !always {
            let y = point(of: spot).y
            let top = contentOffset.y + adjustedContentInset.top + Self.margin
            let bottom = contentOffset.y + bounds.height - adjustedContentInset.bottom - Self.margin
            if top <= y, y <= bottom { return }
        }
        scroll(to: spot, animated: !always && isShown && !UIAccessibility.isReduceMotionEnabled)
    }

    private func scroll(to spot: TypstSpot, animated: Bool = false) {
        guard sheets.indices.contains(spot.page) else { return }
        let (point, insets) = (point(of: spot), adjustedContentInset)
        let room = bounds.height - insets.top - insets.bottom
        let x = zoomScale > 1 ? point.x - bounds.width / 2 : contentOffset.x
        setContentOffset(inside(CGPoint(x: x, y: point.y - insets.top - 0.35 * room)), animated: animated)
        onNeed()
    }

    private func point(of spot: TypstSpot) -> CGPoint {
        let origin = sheets[spot.page].frame.origin
        return CGPoint(x: (origin.x + spot.x * fit) * zoomScale, y: (origin.y + spot.y * fit) * zoomScale)
    }

    /// The place on a page at `point` in the coordinates of the pages.
    private func spot(at point: CGPoint) -> TypstSpot? {
        guard fit > 0, let page = sheets.firstIndex(where: { $0.frame.contains(point) }) else { return nil }
        let origin = sheets[page].frame.origin
        return TypstSpot(page: page, x: (point.x - origin.x) / fit, y: (point.y - origin.y) / fit)
    }

    private func center(at height: CGFloat) -> TypstSpot? {
        let area = visible
        return spot(at: CGPoint(x: area.midX, y: area.minY + height * area.height))
    }

    /// Places on screen where there may be text, the best first.
    var places: [TypstSpot] {
        let insets = adjustedContentInset
        let area = content.convert(bounds.inset(by: insets), from: self)
        let heights = [0.35, 0.3, 0.4, 0.25, 0.45, 0.2, 0.5, 0.12, 0.6, 0.7, 0.8]
        return heights.flatMap { y in
            [0.2, 0.35, 0.5].compactMap { x in
                spot(at: CGPoint(x: area.minX + x * area.width, y: area.minY + y * area.height))
            }
        }
    }

    // MARK: Pictures

    /// What has to be drawn next: what is on screen, then what is close to it.
    func nextPart() -> PagePart? {
        guard isShown, window != nil, fit > 0 else { return nil }
        let area = visible
        let near = area.insetBy(dx: 0, dy: -area.height)
        let needed = fit * zoomScale * max(traitCollection.displayScale, 1)
        var later: PagePart?
        for (index, sheet) in sheets.enumerated() {
            guard sheet.frame.intersects(near) else {
                if !sheet.frame.intersects(near.insetBy(dx: 0, dy: -2 * area.height)) { sheet.clear() }
                continue
            }
            let page = pages[index]
            let whole = CGRect(x: 0, y: 0, width: page.width, height: page.height)
            let scale = min(
                fit * max(traitCollection.displayScale, 1), (Self.mostPixels / (page.width * page.height)).squareRoot())
            let base = PagePart(page: index, rect: whole, scale: scale, print: page.print, isWhole: true)
            guard sheet.frame.intersects(area) else {
                if later == nil, !sheet.has(base) { later = base }
                continue
            }
            if !sheet.hasPicture { return base }
            if needed > scale * 1.05, !isZooming, !isZoomBouncing {
                let shown = sheet.frame.intersection(area).offsetBy(dx: -sheet.frame.minX, dy: -sheet.frame.minY)
                let rect = CGRect(
                    x: shown.minX / fit, y: shown.minY / fit, width: shown.width / fit, height: shown.height / fit)
                if !sheet.covers(rect, scale: needed, print: page.print) {
                    // Some more around it, so that not every movement needs another one.
                    var more = rect.insetBy(dx: -0.2 * rect.width, dy: -0.2 * rect.height).intersection(whole)
                    let start = CGPoint(x: (more.minX * needed).rounded() / needed, y: (more.minY * needed).rounded() / needed)
                    more = CGRect(x: start.x, y: start.y, width: more.maxX - start.x, height: more.maxY - start.y)
                    return PagePart(page: index, rect: more, scale: needed, print: page.print, isWhole: false)
                }
            }
            if !sheet.has(base) { return base }
        }
        return later
    }

    func take(_ image: CGImage?, for part: PagePart) {
        guard sheets.indices.contains(part.page) else { return }
        sheets[part.page].take(image, for: part)
    }

    // MARK: Touches

    func viewForZooming(in scrollView: UIScrollView) -> UIView? { content }
    func scrollViewDidScroll(_ scrollView: UIScrollView) { onNeed() }
    func scrollViewWillBeginDragging(_ scrollView: UIScrollView) { wasMoved = true }
    func scrollViewWillBeginZooming(_ scrollView: UIScrollView, with view: UIView?) { wasMoved = true }

    func scrollViewDidEndZooming(_ scrollView: UIScrollView, with view: UIView?, atScale scale: CGFloat) {
        if scale <= 1 { for sheet in sheets { sheet.clearDetail() } }
        onNeed()
    }

    @objc private func tapped(_ recognizer: UITapGestureRecognizer) {
        if let spot = spot(at: recognizer.location(in: content)) { onTap(spot) }
    }

    @objc private func tappedTwice(_ recognizer: UITapGestureRecognizer) {
        let isAnimated = !UIAccessibility.isReduceMotionEnabled
        guard zoomScale <= 1 else { return setZoomScale(1, animated: isAnimated) }
        let point = recognizer.location(in: content)
        let size = CGSize(width: bounds.width / 2.5, height: bounds.height / 2.5)
        zoom(
            to: CGRect(x: point.x - size.width / 2, y: point.y - size.height / 2, width: size.width, height: size.height),
            animated: isAnimated)
    }

    /// The last lines stay clear of the keyboard, which may belong to the text beside the pages.
    @objc private func keyboardMoved(_ notification: Notification) {
        guard let window, let frame = notification.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect else { return }
        let place = convert(window.convert(frame, from: window.screen.coordinateSpace), from: window)
        keyboard = place.offsetBy(dx: 0, dy: -bounds.minY)
        insetBottom()
    }

    override func safeAreaInsetsDidChange() {
        super.safeAreaInsetsDidChange()
        insetBottom()
    }

    private func insetBottom() {
        let covered = keyboard.isNull ? 0 : max(0, bounds.height - keyboard.minY - safeAreaInsets.bottom)
        let inset = covered + 72
        if contentInset.bottom != inset { contentInset.bottom = inset }
    }
}

/// White paper, also in the dark, with the pictures of one page.
private final class PageSheet: UIView {
    private let whole = CALayer()
    private let detail = CALayer()
    /// What these show.
    private var wholePart: PagePart?
    private var detailPart: PagePart?
    private var fit: CGFloat = 1

    init() {
        super.init(frame: .zero)
        backgroundColor = .white
        layer.shadowColor = UIColor.black.cgColor
        layer.shadowRadius = 12
        layer.shadowOffset = CGSize(width: 0, height: 4)
        for layer in [whole, detail] {
            // Nothing fades when it is replaced.
            layer.actions = ["contents": NSNull(), "bounds": NSNull(), "position": NSNull(), "hidden": NSNull()]
            self.layer.addSublayer(layer)
        }
        isAccessibilityElement = true
        accessibilityTraits = .image
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func apply(_ theme: Theme) { layer.shadowOpacity = theme.dark ? 0.5 : 0.12 }

    func place(_ frame: CGRect, fit: CGFloat) {
        self.frame = frame
        self.fit = fit
        layer.shadowPath = UIBezierPath(rect: bounds).cgPath
        whole.frame = wholePart.map(place) ?? bounds
        if let detailPart { detail.frame = place(of: detailPart) }
    }

    /// As large as its pixels, so that they fall on those of the screen.
    private func place(of part: PagePart) -> CGRect {
        let point = fit / part.scale
        return CGRect(
            x: part.rect.minX * fit, y: part.rect.minY * fit, width: CGFloat(part.width) * point,
            height: CGFloat(part.height) * point)
    }

    var hasPicture: Bool { wholePart != nil }

    func has(_ part: PagePart) -> Bool { wholePart?.print == part.print && (wholePart?.scale ?? 0) >= part.scale * 0.95 }

    func covers(_ rect: CGRect, scale: Double, print: String) -> Bool {
        guard let detailPart else { return false }
        return detailPart.print == print && detailPart.scale >= scale * 0.95
            && detailPart.rect.insetBy(dx: -0.5, dy: -0.5).contains(rect)
    }

    /// A picture that could not be drawn counts as shown, or it would be asked for again and again.
    func take(_ image: CGImage?, for part: PagePart) {
        if part.isWhole {
            wholePart = part
            if let image { whole.contents = image }
            whole.frame = place(of: part)
            if detailPart?.print != part.print { clearDetail() }
        } else {
            detailPart = part
            detail.contents = image
            detail.frame = place(of: part)
        }
    }

    func clear() {
        clearDetail()
        guard wholePart != nil else { return }
        wholePart = nil
        whole.contents = nil
    }

    func clearDetail() {
        guard detailPart != nil else { return }
        detailPart = nil
        detail.contents = nil
    }
}
