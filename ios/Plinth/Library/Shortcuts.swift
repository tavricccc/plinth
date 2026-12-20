import SwiftUI

/// The note of today and the tasks, at the top of the home screen.
struct Shortcuts: View {
    var zoom: Namespace.ID?
    /// Rows of a list cut off what is around them.
    var hasShadow = true
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 14) {
            Button { library.open(day: .now) } label: {
                tile(Day.path(for: .now), "今天", Day.weekday(of: .now)) { DayIcon() }
            }
            Button { library.showsTasks = true } label: {
                tile(TasksView.zoomID, "待辦", library.tasks.isEmpty ? "都完成了" : "\(library.tasks.count) 項") {
                    TasksIcon()
                }
            }
        }
        .buttonStyle(PressStyle())
    }

    @ViewBuilder private func tile(
        _ id: String, _ title: String, _ detail: String, @ViewBuilder _ icon: () -> some View
    ) -> some View {
        let tile = HStack(spacing: 12) {
            icon()
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.interface(16, bold: true)).foregroundStyle(theme.text.color)
                Text(detail).font(.footnote).foregroundStyle(theme.textMuted.color)
                    .contentTransition(.numericText())
            }
            .lineLimit(1)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 13)
        .frame(minHeight: 64)
        .flatPaper(theme)
        .zoomSource(id, in: zoom)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(title)
        .accessibilityValue(detail)
        if hasShadow { tile.paperShadow(theme) } else { tile }
    }
}

/// A leaf of a calendar with the day of today.
struct DayIcon: View {
    @Environment(\.theme) private var theme

    var body: some View {
        Text(Day.number(of: .now).formatted())
            .font(.system(size: 16, weight: .bold).monospacedDigit())
            .foregroundStyle(theme.onInk)
            .padding(.top, 5)
            .frame(width: 36, height: 36)
            .background(theme.ink, in: .rect(cornerRadius: 10))
            .overlay(alignment: .top) {
                Capsule().fill(theme.onInk.opacity(0.5)).frame(width: 14, height: 2).padding(.top, 5)
            }
            .accessibilityHidden(true)
    }
}

struct TasksIcon: View {
    @Environment(\.theme) private var theme

    var body: some View {
        Image(systemName: "checkmark")
            .font(.system(size: 15, weight: .bold))
            .foregroundStyle(theme.onInk)
            .frame(width: 36, height: 36)
            .background(theme.ink, in: .rect(cornerRadius: 10))
            .accessibilityHidden(true)
    }
}
