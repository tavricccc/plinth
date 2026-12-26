import SwiftUI

/// Lets the keys with ⌥ go before typing in a wide window, also from inside a note or a field for text,
/// where they would type a character like "∂". The menu has them too, but gets only what no text takes.
/// A narrow window types as ever.
struct JumpKeys: UIViewRepresentable {
    let isOn: Bool

    func makeUIView(context: Context) -> Anchor {
        let view = Anchor()
        view.isUserInteractionEnabled = false
        return view
    }

    func updateUIView(_ view: Anchor, context: Context) { view.isOn = isOn }

    /// Finds the controller around everything, which all that has the keyboard passes keys on to.
    final class Anchor: UIView {
        var isOn = false { didSet { if isOn != oldValue { apply() } } }

        private let commands = KeyCommands.jumpKeys.map { key in
            let command = UIKeyCommand(
                input: String(key), modifierFlags: .alternate, action: #selector(UIApplication.jump(_:)))
            command.wantsPriorityOverSystemBehavior = true
            return command
        }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            apply()
        }

        private func apply() {
            guard let root = window?.rootViewController else { return }
            for command in commands {
                root.removeKeyCommand(command)
                if isOn { root.addKeyCommand(command) }
            }
        }
    }
}

extension UIApplication {
    @objc fileprivate func jump(_ sender: UIKeyCommand) {
        if let key = sender.input?.first { Entry.commands?.jump(key) }
    }
}
