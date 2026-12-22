import SwiftUI

/// A message at the bottom that goes away by itself.
struct NoticeView: View {
    @Environment(Library.self) private var library
    @Environment(Capture.self) private var capture
    @Environment(Bars.self) private var bars
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// The bar that the message stands above.
    private var bar: Bar? {
        if capture.isOpen { return .capture }
        if let document = library.document {
            guard !document.isPage else { return nil }
            let state = document.editor.state
            if state.isSelecting { return state.showsFormat ? .format : .blocks }
            return state.isEditing ? .tools : .tabs
        }
        if library.isSearching { return nil }
        return library.isChoosing ? .choice : .tabs
    }

    var body: some View {
        ZStack {
            if let notice = library.notice {
                HStack(spacing: 16) {
                    Text(notice.text).lineLimit(2)
                    if let undo = notice.undo {
                        Button("復原") {
                            library.notice = nil
                            undo()
                        }
                        .fontWeight(.semibold)
                        .frame(minHeight: 44)
                    }
                }
                .interfaceFont(13, style: .footnote)
                .foregroundStyle(theme.onInk)
                .tint(theme.onInk)
                .padding(.horizontal, 20)
                .frame(minHeight: 48)
                .background(theme.ink, in: .capsule)
                .shadow(color: .black.opacity(0.2), radius: 18, y: 8)
                .padding(.horizontal, 24)
                .padding(.bottom, bar.map { bars[$0] + 4 } ?? 12)
                .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                .task(id: notice.id) {
                    AccessibilityNotification.Announcement(notice.text).post()
                    try? await Task.sleep(for: .seconds(5))
                    if !Task.isCancelled { library.notice = nil }
                }
            }
        }
        .animation(.quick, value: library.notice?.id)
        .animation(.glide, value: bar)
    }
}
