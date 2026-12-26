import SwiftUI

/// Puts the text view of a note on screen, always ending at the top of the keyboard.
struct EditorView: UIViewRepresentable {
    let editor: NoteEditor
    let theme: Theme
    let textSize: Double
    /// Height of what floats above the sheet.
    var topInset: CGFloat = 0
    /// Stands on the sheet above the text and scrolls with it.
    var header: AnyView?

    func makeUIView(context: Context) -> EditorContainer {
        let view = EditorContainer(editor: editor)
        updateUIView(view, context: context)
        return view
    }

    func updateUIView(_ view: EditorContainer, context: Context) {
        let scaled = UIFontMetrics(forTextStyle: .body).scaledValue(for: textSize)
        editor.setAppearance(theme: theme, size: scaled)
        view.setHeader(header)
        view.setTopInset(topInset, animated: !context.environment.accessibilityReduceMotion)
    }
}
