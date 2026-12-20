import SwiftUI

/// What was jotted down on a day, the latest on top. It is sorted out from here.
struct ThoughtsView: View {
    let day: Date
    let header: AnyView?
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        let thoughts = library.thoughts(on: day)
        PageScroll {
            header
            LazyVStack(alignment: .leading, spacing: 22) {
                ForEach(thoughts.reversed()) { ThoughtRow(thought: $0, day: day).transition(.opacity) }
            }
            .animation(.glide, value: thoughts.map(\.id))
            if thoughts.isEmpty, library.isLoaded {
                Text("還沒有隨手記").font(.interface(17)).foregroundStyle(theme.textMuted.color)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .environment(\.noteFolder, Vault.url(Day.Part.thoughts.folder))
        .accessibilityIdentifier("thoughts")
    }
}

private struct ThoughtRow: View {
    let thought: Thought
    let day: Date
    @Environment(Library.self) private var library
    @Environment(Capture.self) private var capture

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            BlockList(blocks: PlinthCore.parse(thought.text).blocks).environment(\.selectsText, false)
            if let time = thought.time { TimeLabel(time: time) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.rect.inset(by: -11))
        .onTapGesture { capture.open(thought) }
        .contentShape(.contextMenuPreview, .rect(cornerRadius: 12).inset(by: -8))
        .contextMenu {
            Button("放進日記", systemImage: "book") { library.moveToDiary(thought, of: day) }
            Button("變成待辦", systemImage: "checkmark.square") { library.makeTask(of: thought) }
            Button("拷貝", systemImage: "doc.on.doc") { UIPasteboard.general.string = thought.text }
            Section {
                Button("刪除", systemImage: "trash", role: .destructive) { library.delete(thought) }
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }
}

/// When something was jotted down.
struct TimeLabel: View {
    let time: String
    @Environment(\.theme) private var theme

    var body: some View {
        Text(time).font(.interface(13, style: .footnote).monospacedDigit()).foregroundStyle(theme.textMuted.color)
    }
}
