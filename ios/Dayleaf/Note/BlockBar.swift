import SwiftUI

/// What can be done with the chosen blocks, at the bottom of a note.
struct BlockBar: View {
    let editor: NoteEditor
    /// Links and pictures need a place in the library.
    let linksNotes: Bool
    /// Makes a note of the blocks.
    let extract: () -> Void
    /// Asks for the note that they go to.
    let send: () -> Void

    @Environment(Bars.self) private var bars
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var transition: AnyTransition {
        reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity)
    }

    var body: some View {
        let state = editor.state
        if state.isSelecting {
            ZStack(alignment: .bottom) {
                if state.showsFormat {
                    FormatPanel(state: state) { editor.blocks.format($0) } close: { editor.blocks.endFormatting() }
                        .padding(.bottom, 4).measured(as: .format, in: bars)
                        .transition(transition)
                } else {
                    actions.padding(.bottom, 4).measured(as: .blocks, in: bars).transition(transition)
                }
            }
            .padding(.horizontal, 10)
            .frame(maxWidth: 520)
            .transition(transition)
        }
    }

    private var actions: some View {
        HStack(spacing: 7) {
            Button { editor.blocks.toggleFormat() } label: { ActionLabel(title: "格式") { LetterSymbol() } }
                .buttonStyle(PressStyle(scale: 0.94))
            if linksNotes {
                ActionTile(title: "變成筆記", symbol: "doc.badge.plus", action: extract)
                ActionTile(title: "移到筆記", symbol: "arrow.turn.up.right", action: send)
            }
            Menu {
                Button("拷貝", systemImage: "doc.on.doc") { editor.blocks.copySelection() }
                Button("剪下", systemImage: "scissors") { editor.blocks.cutSelection() }
                Button("製作副本", systemImage: "plus.square.on.square") { editor.blocks.duplicateSelection() }
            } label: {
                ActionLabel(title: "更多", symbol: "ellipsis")
            }
            ActionTile(title: "刪除", symbol: "trash", isDestructive: true) { editor.blocks.deleteSelection() }
        }
        .disabled(editor.state.selectedCount == 0)
        .padding(9)
        .floating(theme, radius: 24)
    }
}
