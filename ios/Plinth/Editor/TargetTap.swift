import UIKit

/// Taps on checkboxes and links. Everywhere else, the text view's own gestures are left alone.
@MainActor
final class TargetTap: NSObject, UIGestureRecognizerDelegate {
    var find: (CGPoint) -> NoteEditor.Target? = { _ in nil }
    var activate: (NoteEditor.Target) -> Void = { _ in }
    var isBlocked: (UIView?) -> Bool = { _ in false }
    private(set) lazy var recognizer: UITapGestureRecognizer = {
        let tap = UITapGestureRecognizer(target: self, action: #selector(recognized))
        tap.delegate = self
        return tap
    }()
    private var target: NoteEditor.Target?

    @objc private func recognized() {
        if let target { activate(target) }
    }

    func gestureRecognizer(_: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        target = isBlocked(touch.view) ? nil : find(touch.location(in: recognizer.view))
        return target != nil
    }

    func gestureRecognizer(
        _: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer
    ) -> Bool { !(other.delegate is BlockController) }
}
