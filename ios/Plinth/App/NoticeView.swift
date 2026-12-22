import SwiftUI

/// A message at the bottom that goes away by itself.
struct NoticeView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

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
                .font(.interface(13, style: .footnote))
                .foregroundStyle(theme.onInk)
                .tint(theme.onInk)
                .padding(.horizontal, 20)
                .frame(minHeight: 48)
                .background(theme.ink, in: .capsule)
                .shadow(color: .black.opacity(0.2), radius: 18, y: 8)
                .padding(.horizontal, 24)
                .padding(.bottom, TabBar.height + 4)
                .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                .task(id: notice.id) {
                    AccessibilityNotification.Announcement(notice.text).post()
                    try? await Task.sleep(for: .seconds(5))
                    if !Task.isCancelled { library.notice = nil }
                }
            }
        }
        .animation(.snappy(duration: 0.22), value: library.notice?.id)
    }
}
