import SwiftUI

/// The shape of everything with a corner: large at the top left and the bottom right, small at the
/// other two. The sizes are those of `docs/design/README.md`; there are no others.
struct Leaf: InsettableShape {
    nonisolated let large: CGFloat
    nonisolated let small: CGFloat
    private nonisolated let margin: CGFloat

    private nonisolated init(_ large: CGFloat, _ small: CGFloat, margin: CGFloat = 0) {
        (self.large, self.small, self.margin) = (large, small, margin)
    }

    /// The sheet of paper of a wide window, and dialogs.
    nonisolated static let sheet = Leaf(26, 10)
    nonisolated static let card = Leaf(24, 8)
    /// Tasks and thoughts beside or below the diary, and other groups of rows.
    nonisolated static let panel = Leaf(20, 8)
    /// Days, the entry line and the chosen tab.
    nonisolated static let day = Leaf(18, 6)
    /// Rows, buttons and fields.
    nonisolated static let row = Leaf(14, 5)
    nonisolated static let chip = Leaf(13, 4)
    /// Checkboxes and small controls.
    nonisolated static let small = Leaf(9, 3)
    /// Behind a few letters in a text.
    nonisolated static let mark = small.scaled(12, of: 22)

    /// The same shape for something `side` tall, where this one belongs to something as tall as `full`.
    nonisolated func scaled(_ side: CGFloat, of full: CGFloat) -> Leaf {
        Leaf(large * side / full, small * side / full)
    }

    /// The box of a task, of any size.
    nonisolated static func box(_ side: CGFloat) -> Leaf { small.scaled(side, of: 22) }
    /// A dot that stands for something.
    nonisolated static func dot(_ side: CGFloat) -> Leaf { small.scaled(side, of: 14) }

    nonisolated func path(in rect: CGRect) -> Path {
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: large, bottomLeadingRadius: small, bottomTrailingRadius: large, topTrailingRadius: small,
            style: .continuous)
        return margin == 0 ? shape.path(in: rect) : shape.inset(by: margin).path(in: rect)
    }

    nonisolated func inset(by amount: CGFloat) -> Leaf { Leaf(large, small, margin: margin + amount) }

    /// For what is drawn by hand. What is drawn in parts from top to bottom is only round at its ends.
    nonisolated func bezier(in rect: CGRect, top: Bool = true, bottom: Bool = true) -> UIBezierPath {
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: top ? large : 0, bottomLeadingRadius: bottom ? small : 0,
            bottomTrailingRadius: bottom ? large : 0, topTrailingRadius: top ? small : 0, style: .continuous)
        return UIBezierPath(cgPath: shape.path(in: rect).cgPath)
    }
}

/// A leaf of one color, for the views of the editor. A layer has the same radius at every corner.
final class LeafView: UIView {
    private let leaf: Leaf

    override class var layerClass: AnyClass { CAShapeLayer.self }
    private var shape: CAShapeLayer { layer as! CAShapeLayer }

    var fill: UIColor = .clear {
        didSet { shape.fillColor = fill.cgColor }
    }

    init(_ leaf: Leaf, fill: UIColor = .clear) {
        self.leaf = leaf
        self.fill = fill
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        shape.fillColor = fill.cgColor
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        shape.path = leaf.path(in: bounds).cgPath
        if layer.shadowOpacity > 0 { layer.shadowPath = shape.path }
    }
}

extension UIView {
    /// Cuts this view to `leaf`. Its size has to be known, and stay.
    func clip(to leaf: Leaf) {
        let mask = CAShapeLayer()
        mask.path = leaf.path(in: bounds).cgPath
        layer.mask = mask
    }
}

/// The box of a task where it is drawn by hand.
enum TaskBox {
    static func draw(in rect: CGRect, isDone: Bool, theme: Theme) {
        let side = rect.width
        guard isDone else {
            theme.textDim.ui.setStroke()
            let box = Leaf.box(side).bezier(in: rect.insetBy(dx: 0.8, dy: 0.8))
            box.lineWidth = 1.6
            box.stroke()
            return
        }
        theme.accent.fill.setFill()
        Leaf.box(side).bezier(in: rect).fill()
        let check = UIBezierPath()
        check.move(to: CGPoint(x: rect.minX + side * 0.25, y: rect.midY + side * 0.03))
        check.addLine(to: CGPoint(x: rect.minX + side * 0.43, y: rect.midY + side * 0.21))
        check.addLine(to: CGPoint(x: rect.maxX - side * 0.25, y: rect.midY - side * 0.21))
        check.lineWidth = side / 9
        check.lineCapStyle = .round
        check.lineJoinStyle = .round
        theme.accent.onFill.setStroke()
        check.stroke()
    }
}
