import SwiftUI

/// Puts the text view of a note on screen, always ending at the top of the keyboard.
struct EditorView: UIViewRepresentable {
    let editor: NoteEditor
    let theme: Theme
    let textSize: Double
    /// Height of what stands above the text and stays there.
    var topInset: CGFloat = 0
    /// Height of what floats below the text, while nothing is being written.
    var bottomInset = PageMetrics.bottom
    /// Stands in the place of a text that is not there yet.
    var hint: String?
    /// Stands below the text and scrolls with it.
    var footer: AnyView?
    /// The keyboard belongs to a field that floats over the text, which has to stay above both.
    var sharesKeyboard = false

    func makeUIView(context: Context) -> EditorContainer {
        let view = EditorContainer(editor: editor)
        updateUIView(view, context: context)
        return view
    }

    func updateUIView(_ view: EditorContainer, context: Context) {
        let scaled = UIFontMetrics(forTextStyle: .body).scaledValue(for: textSize)
        editor.setAppearance(theme: theme, size: scaled)
        view.setHint(hint, theme: theme, size: scaled)
        view.setFooter(footer)
        view.bottomInset = bottomInset
        view.sharesKeyboard = sharesKeyboard
        view.setTopInset(topInset, animated: !context.environment.accessibilityReduceMotion)
    }
}
