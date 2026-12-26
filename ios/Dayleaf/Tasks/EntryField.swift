import SwiftUI

/// The field of the entry line. The one of SwiftUI lets go of the keyboard on Return, and what is typed
/// until it has it again gets lost.
struct EntryField: UIViewRepresentable {
    @Binding var text: String
    @Binding var isWriting: Bool
    let hint: String
    /// Return; the keyboard stays unless `isWriting` is changed.
    let send: () -> Void
    /// The tab key, and whether it meant something here.
    let tab: () -> Bool
    @Environment(\.theme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize

    final class Field: UITextField {
        var tab: () -> Bool = { false }

        override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
            let isTab = presses.contains { $0.key?.keyCode == .keyboardTab && $0.key?.modifierFlags.isEmpty == true }
            if isTab, tab() { return }
            super.pressesBegan(presses, with: event)
        }
    }

    final class Coordinator: NSObject, UITextFieldDelegate {
        var parent: EntryField

        init(_ parent: EntryField) { self.parent = parent }

        @objc func changed(_ field: UITextField) { parent.text = field.text ?? "" }

        func textFieldDidBeginEditing(_ field: UITextField) {
            if !parent.isWriting { parent.isWriting = true }
        }

        func textFieldDidEndEditing(_ field: UITextField) {
            if parent.isWriting { parent.isWriting = false }
        }

        func textFieldShouldReturn(_ field: UITextField) -> Bool {
            parent.send()
            // The next letter may come before the view is updated.
            field.text = parent.text
            return false
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> Field {
        let field = Field()
        field.returnKeyType = .send
        field.accessibilityIdentifier = "entry"
        field.delegate = context.coordinator
        field.addTarget(context.coordinator, action: #selector(Coordinator.changed), for: .editingChanged)
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        field.setContentHuggingPriority(.required, for: .vertical)
        return field
    }

    func updateUIView(_ field: Field, context: Context) {
        context.coordinator.parent = self
        field.tab = tab
        let traits = UITraitCollection(preferredContentSizeCategory: UIContentSizeCategory(typeSize))
        let font = UIFont.document(UIFontMetrics(forTextStyle: .body).scaledValue(for: 16, compatibleWith: traits))
        if field.font != font { field.font = font }
        field.textColor = theme.text.ui
        field.tintColor = theme.accent.fill
        field.attributedPlaceholder = NSAttributedString(
            string: hint, attributes: [.foregroundColor: theme.textDim.ui, .font: font])
        field.accessibilityLabel = hint
        if field.text != text, field.markedTextRange == nil { field.text = text }
        guard field.window != nil, field.isFirstResponder != isWriting else { return }
        // Not while the view is being updated, which this changes again.
        DispatchQueue.main.async { [coordinator = context.coordinator] in
            guard field.isFirstResponder != coordinator.parent.isWriting else { return }
            if coordinator.parent.isWriting { field.becomeFirstResponder() } else { field.resignFirstResponder() }
        }
    }
}
