import UIKit

/// Mark and highlight of one block while blocks are being chosen.
@MainActor
final class BlockRow {
    let highlight = UIView()
    let mark = BlockMark(frame: CGRect(x: 0, y: 0, width: 26, height: 26))
    private var isChosen: Bool?
    private var theme: Theme

    init(theme: Theme) {
        self.theme = theme
        highlight.layer.cornerRadius = 9
        highlight.layer.cornerCurve = .continuous
        highlight.isUserInteractionEnabled = false
        highlight.alpha = 0
        mark.contentMode = .center
        apply(theme)
    }

    func apply(_ theme: Theme) {
        self.theme = theme
        highlight.backgroundColor = theme.accent.soft
        isChosen = nil
    }

    func setChosen(_ isOn: Bool, within isInside: Bool) {
        guard isOn != isChosen || isInside else {
            mark.alpha = 1
            return
        }
        isChosen = isOn
        mark.accessibilityTraits = isOn ? [.button, .selected] : .button
        highlight.alpha = isOn ? 1 : 0
        mark.alpha = isInside ? 0.3 : 1
        let symbol = UIImage(
            systemName: isOn ? "checkmark.circle.fill" : "circle",
            withConfiguration: UIImage.SymbolConfiguration(pointSize: 16, weight: isOn ? .semibold : .light))
        mark.tintColor = isOn ? theme.accent.fill : theme.textDim.ui
        mark.image = symbol
        guard isOn else { return }
        mark.transform = CGAffineTransform(scaleX: 0.6, y: 0.6)
        UIView.animate(springDuration: 0.3, bounce: 0.35) { self.mark.transform = .identity }
    }

    func appear() {
        mark.transform = CGAffineTransform(translationX: 14, y: 0)
        UIView.animate(springDuration: 0.3, bounce: 0.1) { self.mark.transform = .identity }
    }

    func leave() {
        UIView.animate(withDuration: 0.2) {
            self.mark.alpha = 0
            self.highlight.alpha = 0
        } completion: { _ in self.remove() }
    }

    func remove() {
        mark.removeFromSuperview()
        highlight.removeFromSuperview()
    }
}

/// Stands for its block while blocks are being chosen without looking.
final class BlockMark: UIImageView {
    var onActivate: () -> Void = {}

    override var isAccessibilityElement: Bool {
        get { true }
        set {}
    }

    override func accessibilityActivate() -> Bool {
        onActivate()
        return true
    }
}

/// Grip beside the block that is being written.
final class BlockHandle: UIView {
    init() {
        super.init(frame: CGRect(x: 0, y: 0, width: 44, height: 44))
        let grip = UIImageView(
            image: UIImage(
                systemName: "line.3.horizontal",
                withConfiguration: UIImage.SymbolConfiguration(pointSize: 15, weight: .medium)))
        grip.frame = bounds
        grip.contentMode = .center
        addSubview(grip)
        isAccessibilityElement = true
        accessibilityLabel = "區塊"
        accessibilityHint = "點一下來選取，按住來拖曳"
        accessibilityTraits = .button
    }

    required init?(coder: NSCoder) { fatalError("not used") }
}

/// A block that follows the finger until it is far enough to be chosen, or indented.
@MainActor
final class Slide {
    let block: DocumentBlock
    private(set) var isFar = false
    private(set) var distance: CGFloat = 0
    /// Goes both ways, and changes how deep an item is.
    let indents: Bool
    private let cover = UIView()
    private let text: UIImageView

    init(block: DocumentBlock, in view: MarkdownTextView, editor: NoteEditor, frame: CGRect, isChosen: Bool, indents: Bool) {
        self.block = block
        self.indents = indents
        cover.frame = frame
        cover.backgroundColor = editor.theme.editorBg.ui
        cover.clipsToBounds = true
        text = UIImageView(image: editor.picture(of: block.range, in: frame))
        text.frame = cover.bounds
        if isChosen {
            text.backgroundColor = editor.theme.accent.soft
            text.layer.cornerRadius = 9
        }
        cover.addSubview(text)
        view.addSubview(cover)
    }

    func move(by distance: CGFloat) {
        let distance = indents ? distance : max(0, distance)
        self.distance = distance
        // The further it is, the harder it pulls back.
        let pulled = 92 * (1 - 1 / (abs(distance) / 92 + 1))
        text.transform = CGAffineTransform(translationX: distance < 0 ? -pulled : pulled, y: 0)
        let isFar = abs(distance) > (indents ? 36 : 48)
        if isFar, !self.isFar { UIImpactFeedbackGenerator(style: .light).impactOccurred() }
        self.isFar = isFar
    }

    func end() {
        UIView.animate(springDuration: 0.32, bounce: 0.2) {
            self.text.transform = .identity
            if self.isFar { self.cover.backgroundColor = .clear }
        } completion: { _ in self.cover.removeFromSuperview() }
    }
}
