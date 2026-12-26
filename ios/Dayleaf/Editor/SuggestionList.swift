import UIKit

/// Rows in a floating card; the chosen one is what Return picks.
final class SuggestionList: UIView {
    static let row: CGFloat = 44
    private static let padding: CGFloat = 6

    private let theme: Theme
    private let scroll = UIScrollView()
    private let stack = UIStackView()
    private var items: [Suggestions.Item] = []
    private var index = 0

    var chosen: Suggestions.Item? { items.indices.contains(index) ? items[index] : nil }
    var fittingHeight: CGFloat { min(CGFloat(items.count), 5.5) * Self.row + 2 * Self.padding }

    init(theme: Theme) {
        self.theme = theme
        super.init(frame: .zero)
        backgroundColor = theme.popupBg.ui
        layer.cornerRadius = 18
        layer.cornerCurve = .continuous
        layer.borderWidth = 0.75
        layer.borderColor = theme.border.ui.cgColor
        layer.shadowColor = UIColor.black.cgColor
        layer.shadowOpacity = theme.dark ? 0.6 : 0.16
        layer.shadowRadius = 22
        layer.shadowOffset = CGSize(width: 0, height: 10)
        scroll.layer.cornerRadius = 18
        scroll.clipsToBounds = true
        if #available(iOS 26.0, *) { scroll.topEdgeEffect.style = .soft }
        stack.axis = .vertical
        addSubview(scroll)
        scroll.addSubview(stack)
        accessibilityIdentifier = "suggestions"
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func show(_ items: [Suggestions.Item]) {
        self.items = items
        index = 0
        for view in stack.arrangedSubviews { view.removeFromSuperview() }
        for item in items { stack.addArrangedSubview(button(for: item)) }
        scroll.contentOffset = .zero
        mark()
        setNeedsLayout()
    }

    private func button(for item: Suggestions.Item) -> UIButton {
        var look = UIButton.Configuration.plain()
        look.image = Self.icon(item.symbol)
        look.imagePadding = 12
        look.baseForegroundColor = theme.text.ui
        var title = AttributedString(item.title)
        title.font = .document(16)
        if let detail = item.detail {
            var more = AttributedString("  " + detail)
            more.font = .document(13)
            more.foregroundColor = theme.textMuted.ui
            title += more
        }
        look.attributedTitle = title
        look.titleLineBreakMode = .byTruncatingTail
        look.contentInsets = NSDirectionalEdgeInsets(top: 0, leading: 12, bottom: 0, trailing: 12)
        look.background.cornerRadius = 12
        let button = UIButton(configuration: look, primaryAction: UIAction { _ in item.pick() })
        button.contentHorizontalAlignment = .leading
        button.accessibilityLabel = item.title
        button.heightAnchor.constraint(equalToConstant: Self.row).isActive = true
        return button
    }

    /// All icons are equally wide, so that the titles are in line.
    private static func icon(_ symbol: String) -> UIImage {
        let size = CGSize(width: 26, height: 24)
        let image = UIImage(
            systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 16, weight: .medium))
        let letters = NSAttributedString(
            string: symbol, attributes: [.font: UIFont.document(15, bold: true)])
        let drawn = image?.size ?? letters.size()
        let place = CGPoint(x: (size.width - drawn.width) / 2, y: (size.height - drawn.height) / 2)
        return UIGraphicsImageRenderer(size: size).image { _ in
            if let image { image.draw(at: place) } else { letters.draw(at: place) }
        }.withRenderingMode(.alwaysTemplate)
    }

    func move(by step: Int) {
        guard !items.isEmpty else { return }
        index = (index + step + items.count) % items.count
        mark()
        scroll.scrollRectToVisible(stack.arrangedSubviews[index].frame.insetBy(dx: 0, dy: -Self.padding), animated: false)
    }

    private func mark() {
        for (i, view) in stack.arrangedSubviews.enumerated() {
            (view as? UIButton)?.configuration?.background.backgroundColor =
                i == index ? theme.text.ui.withAlphaComponent(theme.dark ? 0.12 : 0.06) : .clear
        }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        scroll.frame = bounds
        let height = CGFloat(items.count) * Self.row
        stack.frame = CGRect(
            x: Self.padding, y: Self.padding, width: bounds.width - 2 * Self.padding, height: height)
        scroll.contentSize = CGSize(width: bounds.width, height: height + 2 * Self.padding)
        layer.shadowPath = UIBezierPath(roundedRect: bounds, cornerRadius: 18).cgPath
    }

    func appear() {
        alpha = 0
        transform = UIAccessibility.isReduceMotionEnabled ? .identity : CGAffineTransform(scaleX: 0.94, y: 0.94)
        UIView.animate(springDuration: 0.22, bounce: 0.15) {
            self.alpha = 1
            self.transform = .identity
        }
    }

    func disappear() {
        isUserInteractionEnabled = false
        UIView.animate(withDuration: 0.12) { self.alpha = 0 } completion: { _ in self.removeFromSuperview() }
    }
}
