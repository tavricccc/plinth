import SwiftUI

/// A compact outline keeps distant drop targets within reach on a phone.
struct BlockOrganizer: View {
    let document: NoteDocument
    @Environment(\.dismiss) private var dismiss
    @Environment(\.theme) private var theme
    @State private var source = ""
    @State private var blocks: [DocumentBlock] = []
    @State private var invalidDrop = false

    var body: some View {
        NavigationStack {
            List {
                ForEach(blocks, id: \.start) { block in
                    let range = NSRange(location: block.start, length: block.end - block.start)
                    let text = (source as NSString).substring(with: range)
                    let first = String(text.prefix(while: { !$0.isNewline })).trimmingCharacters(in: .whitespaces)
                    HStack {
                        Image(systemName: first.hasPrefix("![") ? "photo" : block.list ? "list.bullet" : "paragraph")
                            .foregroundStyle(theme.textMuted.color)
                        Text(first).font(.custom("SweiInter-Regular", size: 16)).lineLimit(2)
                    }
                    .padding(.leading, CGFloat(block.depth) * 14)
                    .listRowBackground(theme.editorBg.color)
                }
                .onMove(perform: move)
            }
            .environment(\.editMode, .constant(.active))
            .scrollContentBackground(.hidden)
            .background(theme.frameBg.color)
            .navigationTitle("排列區塊")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("完成") { dismiss() } }
            }
            .alert("無法移到這個位置", isPresented: $invalidDrop) { Button("好") {} }
        }
        .onAppear { reload() }
        .onChange(of: document.revision) { reload() }
    }

    private func reload() {
        source = document.editor.text
        blocks = PlinthCore.blocks(source)
    }

    private func move(_ offsets: IndexSet, to destination: Int) {
        guard let index = offsets.first, offsets.count == 1, destination != index, destination != index + 1
        else { return }
        let after = destination > index
        let target = after ? destination - 1 : destination
        guard source == document.editor.text, blocks.indices.contains(index), blocks.indices.contains(target),
            let edit = PlinthCore.move(source, from: blocks[index].start, to: blocks[target].start, after: after)
        else {
            invalidDrop = true
            reload()
            return
        }
        document.editor.apply(edit)
        reload()
    }
}
