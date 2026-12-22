import SwiftUI

/// Undo and redo at the bottom of a note, while nothing is being written.
struct UndoButtons: View {
    let editor: NoteEditor
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 0) {
            button("復原", "arrow.uturn.backward", isOn: editor.state.canUndo) { editor.textView.undoManager?.undo() }
            button("重做", "arrow.uturn.forward", isOn: editor.state.canRedo) { editor.textView.undoManager?.redo() }
        }
        .padding(4)
        .floating(theme, radius: InsertLabel.side / 2)
    }

    private func button(
        _ title: String, _ symbol: String, isOn: Bool, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 17, weight: .medium))
                .foregroundStyle(isOn ? theme.ink : theme.textDim.color)
                .frame(width: 48, height: InsertLabel.side - 8)
                .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.92))
        .disabled(!isOn)
        .accessibilityLabel(title)
    }
}
