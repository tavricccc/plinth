import UIKit

/// The sheet of paper behind the text of a text view. It goes on below the text, so that its end is
/// never seen.
final class Sheet: UIView {
    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        layer.cornerRadius = PageMetrics.radius
        layer.cornerCurve = .continuous
        layer.borderWidth = 0.75
        layer.shadowColor = UIColor.black.cgColor
        layer.shadowRadius = 20
        layer.shadowOffset = CGSize(width: 0, height: 8)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func apply(_ theme: Theme) {
        backgroundColor = theme.editorBg.ui
        layer.borderColor = theme.border.ui.cgColor
        layer.shadowOpacity = theme.dark ? 0.5 : 0.09
    }

    static func frame(in view: UIScrollView, _ column: ClosedRange<CGFloat>) -> CGRect {
        CGRect(
            x: column.lowerBound, y: 4, width: column.upperBound - column.lowerBound,
            height: max(view.contentSize.height, view.bounds.height) + PageMetrics.overhang)
    }

    func place(in view: UIScrollView, _ column: ClosedRange<CGFloat>) {
        let place = Self.frame(in: view, column)
        guard frame != place else { return }
        frame = place
        layer.shadowPath = UIBezierPath(roundedRect: bounds, cornerRadius: PageMetrics.radius).cgPath
    }
}
