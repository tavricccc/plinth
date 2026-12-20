import UIKit

/// Blocks in the air. They lift off as cards, gather into a loose stack that trails behind the
/// finger, and spread out again where they are dropped.
@MainActor
final class BlockDrag {
    struct Target: Equatable {
        var start: Int
        var after: Bool
        /// Line that shows the place, in the text view.
        var line: CGRect
    }

    let blocks: [DocumentBlock]
    private(set) var isMoving = false
    private(set) var target: Target?
    var findTarget: (CGPoint) -> Target? = { _ in nil }
    /// The finger moved far enough to mean it.
    var onMove: () -> Void = {}

    private let view: MarkdownTextView
    private let theme: Theme
    /// Above the text view, so that the cards do not scroll with it.
    private let stage = UIView()
    private let cards: [(block: DocumentBlock, card: BlockCard)]
    private var veils: [UIView] = []
    private let line = UIView()
    private let badge = UILabel()
    private let start: CGPoint
    /// Finger in the stage.
    private var finger: CGPoint
    private var link: CADisplayLink?
    private var isCalm: Bool { UIAccessibility.isReduceMotionEnabled }

    init(
        view: MarkdownTextView, theme: Theme, blocks: [DocumentBlock],
        cards: [(DocumentBlock, BlockCard)], point: CGPoint
    ) {
        self.view = view
        self.theme = theme
        self.blocks = blocks
        self.cards = cards.map { ($0.0, $0.1) }
        let parent = view.superview ?? view
        stage.frame = parent.bounds
        stage.isUserInteractionEnabled = false
        parent.addSubview(stage)
        start = stage.convert(point, from: view)
        finger = start
        // The first block lies on top.
        for (_, card) in self.cards.reversed() {
            card.frame = stage.convert(card.origin, from: view)
            stage.addSubview(card)
        }
        UIView.animate(springDuration: 0.3, bounce: 0.25) {
            for (_, card) in self.cards {
                card.alpha = 1
                card.transform = CGAffineTransform(scaleX: 1.02, y: 1.02)
            }
        }
    }

    func move(to point: CGPoint) {
        finger = stage.convert(point, from: view)
        if !isMoving, hypot(finger.x - start.x, finger.y - start.y) > 8 { begin() }
        if isMoving { updateTarget() }
    }

    private func begin() {
        isMoving = true
        onMove()
        for (_, card) in cards {
            let veil = UIView(frame: card.origin)
            veil.backgroundColor = theme.editorBg.ui
            veil.alpha = 0
            veil.isUserInteractionEnabled = false
            view.addSubview(veil)
            veils.append(veil)
        }
        line.backgroundColor = theme.accent.fill
        line.layer.cornerRadius = 1.25
        line.alpha = 0
        line.isUserInteractionEnabled = false
        view.addSubview(line)
        if blocks.count > 1 {
            badge.text = blocks.count.formatted()
            badge.font = .systemFont(ofSize: 13, weight: .bold)
            badge.textColor = theme.accent.onFill
            badge.textAlignment = .center
            badge.backgroundColor = theme.accent.fill
            let width = max(24, badge.intrinsicContentSize.width + 14)
            badge.bounds = CGRect(x: 0, y: 0, width: width, height: 24)
            badge.layer.cornerRadius = 12
            badge.clipsToBounds = true
            badge.alpha = 0
            stage.addSubview(badge)
        }
        UIView.animate(withDuration: 0.2) {
            for veil in self.veils { veil.alpha = 0.68 }
            self.badge.alpha = 1
        }
        for (index, pair) in cards.enumerated() { pair.card.beginFloating(at: index) }
        let link = CADisplayLink(target: Ticker { [weak self] in self?.tick($0) }, selector: #selector(Ticker.tick))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    private func tick(_ link: CADisplayLink) {
        let time = min(link.targetTimestamp - link.timestamp, 1 / 30)
        for (index, pair) in cards.enumerated() {
            // Above the finger, which would hide it otherwise.
            let place = CGPoint(x: finger.x, y: finger.y - 34 + CGFloat(min(index, 4)) * 9)
            pair.card.float(to: place, time: time, isCalm: isCalm)
        }
        if let front = cards.first?.card {
            badge.center = front.convert(CGPoint(x: front.bounds.maxX - 8, y: 4), to: stage)
        }
        scroll(time)
    }

    /// Scrolls while the finger is near the top or the bottom.
    private func scroll(_ time: CFTimeInterval) {
        let area = stage.convert(view.bounds.inset(by: view.adjustedContentInset), from: view)
        let reach: CGFloat = 90
        let pull = min(1, max(0, area.minY + reach - finger.y) / reach)
        let push = min(1, max(0, finger.y - area.maxY + reach) / reach)
        guard pull + push > 0 else { return }
        let top = -view.adjustedContentInset.top
        let bottom = max(top, view.contentSize.height + view.adjustedContentInset.bottom - view.bounds.height)
        let y = min(max(view.contentOffset.y + (push * push - pull * pull) * 900 * time, top), bottom)
        guard y != view.contentOffset.y else { return }
        view.contentOffset.y = y
        updateTarget()
    }

    private func updateTarget() {
        // The stack hangs above the finger, and so does the place it goes to.
        let point = view.convert(CGPoint(x: finger.x, y: finger.y - 16), from: stage)
        let new = findTarget(point)
        guard new != target else { return }
        let isFirst = target == nil
        target = new
        guard let new else {
            UIView.animate(withDuration: 0.15) { self.line.alpha = 0 }
            return
        }
        UISelectionFeedbackGenerator().selectionChanged()
        if isFirst { line.frame = new.line }
        UIView.animate(springDuration: 0.2, bounce: 0.1) {
            self.line.frame = new.line
            self.line.alpha = 1
        }
    }

    /// Takes away everything but the cards.
    func clear() {
        link?.invalidate()
        link = nil
        for veil in veils { veil.removeFromSuperview() }
        line.removeFromSuperview()
        UIView.animate(withDuration: 0.12) { self.badge.alpha = 0 }
    }

    func cancel() {
        link?.invalidate()
        link = nil
        UIView.animate(withDuration: 0.25) {
            for veil in self.veils { veil.alpha = 0 }
            self.line.alpha = 0
            self.badge.alpha = 0
        } completion: { _ in
            for veil in self.veils { veil.removeFromSuperview() }
            self.line.removeFromSuperview()
        }
        settle(cards.map(\.card.origin))
    }

    /// Spreads the cards over the new places of the blocks, given in the text view.
    func land(on places: [CGRect]) {
        clear()
        settle(cards.map { pair in
            guard let index = blocks.firstIndex(of: pair.block), places.indices.contains(index) else { return nil }
            return places[index]
        })
    }

    private func settle(_ places: [CGRect?]) {
        for (index, pair) in cards.enumerated() {
            let card = pair.card
            let delay = isMoving ? Double(min(index, 5)) * 0.025 : 0
            UIView.animate(springDuration: 0.42, bounce: 0.16, delay: delay) {
                card.transform = .identity
                if let place = places[index] { card.land(at: self.stage.convert(place, from: self.view)) }
            }
            UIView.animate(withDuration: 0.22, delay: delay + (isMoving ? 0.26 : 0.08)) { card.alpha = 0 }
        }
        let stage = stage
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.9) { stage.removeFromSuperview() }
    }
}

/// A display link keeps its target alive; this stands between it and the drag.
private final class Ticker: NSObject {
    private let body: (CADisplayLink) -> Void
    init(_ body: @escaping (CADisplayLink) -> Void) { self.body = body }
    @objc func tick(_ link: CADisplayLink) { body(link) }
}

/// One lifted block: white paper with a shadow. Follows its place like on a spring.
@MainActor
final class BlockCard: UIView {
    /// Where it was lifted, in the text view.
    let origin: CGRect
    private static let tallest: CGFloat = 170

    private var velocity = CGPoint.zero
    private var scale: CGFloat = 1.02
    private var angle: CGFloat = 0
    private var restScale: CGFloat = 0.8
    private var restAngle: CGFloat = 0
    private var stiffness: CGFloat = 420
    private let paper = UIView()

    init(picture: UIImage, frame: CGRect, theme: Theme) {
        origin = frame
        super.init(frame: frame)
        for view in [self, paper] {
            view.backgroundColor = theme.popupBg.ui
            view.layer.cornerRadius = 10
            view.layer.cornerCurve = .continuous
        }
        layer.shadowColor = UIColor.black.cgColor
        layer.shadowOpacity = theme.dark ? 0.6 : 0.2
        layer.shadowRadius = 12
        layer.shadowOffset = CGSize(width: 0, height: 5)
        paper.frame = bounds
        paper.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        paper.clipsToBounds = true
        paper.layer.borderWidth = 0.5
        paper.layer.borderColor = theme.border.ui.cgColor
        let image = UIImageView(image: picture)
        image.frame = bounds
        paper.addSubview(image)
        addSubview(paper)
        alpha = 0
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func land(at frame: CGRect) {
        bounds.size = frame.size
        center = CGPoint(x: frame.midX, y: frame.midY)
    }

    func beginFloating(at index: Int) {
        layer.removeAllAnimations()
        alpha = index < 5 ? 1 : 0
        restAngle = [-1.8, 1.3, -0.9, 2.2, -2.6][index % 5] * .pi / 180
        stiffness = [430, 300, 220, 170, 140][min(index, 4)]
        // A long block is cut: the beginning tells which one it is.
        if bounds.height > Self.tallest {
            UIView.animate(springDuration: 0.3) { self.bounds.size.height = Self.tallest }
        }
        restScale = 0.78
    }

    func float(to place: CGPoint, time: CGFloat, isCalm: Bool) {
        let damping = 2 * stiffness.squareRoot() * 0.82
        velocity.x += (stiffness * (place.x - center.x) - damping * velocity.x) * time
        velocity.y += (stiffness * (place.y - center.y) - damping * velocity.y) * time
        center.x += velocity.x * time
        center.y += velocity.y * time
        let ease = min(1, time * 14)
        // Swings a little with the speed.
        let swing = isCalm ? 0 : restAngle + max(-0.07, min(0.07, velocity.x * 0.00008))
        angle += (swing - angle) * ease
        scale += (restScale - scale) * ease
        transform = CGAffineTransform(rotationAngle: angle).scaledBy(x: scale, y: scale)
    }
}
