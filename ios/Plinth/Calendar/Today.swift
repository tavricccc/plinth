import SwiftUI

/// Today: its date, how the diary begins, what was jotted down last, and the tasks.
struct Today: View {
    let margin: CGFloat
    let zoom: Namespace.ID?
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme

    var body: some View {
        let path = Day.path(for: .now)
        let lines = library.notes.first { $0.id == path }?.lines.prefix(4) ?? []
        let thoughts = library.thoughts(on: .now)
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .lastTextBaseline) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(Day.name(of: .now)).font(.interface(20, bold: true, style: .title))
                        .foregroundStyle(theme.text.color)
                    (Text("今天").foregroundStyle(theme.accent.text.color).bold()
                        + Text(" · \(Day.weekday(of: .now))").foregroundStyle(theme.textMuted.color))
                        .font(.interface(15))
                }
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isHeader)
                Spacer()
            }
            .padding(.horizontal, margin)
            VStack(spacing: 10) {
                Button { library.open(day: .now, .diary) } label: {
                    card(.diary, minHeight: 116) {
                        ForEach(lines.indices, id: \.self) { PreviewLineView(line: lines[$0], unit: 2.55) }
                    }
                    .zoomSource(path, in: zoom)
                    .paperShadow(theme, radius: 18, fill: theme.editorBg.color)
                }
                .accessibilityLabel("寫今天的日記")
                if !thoughts.isEmpty {
                    Button { library.open(day: .now, .thoughts) } label: {
                        card(.thoughts, minHeight: 0) {
                            ForEach(thoughts.suffix(2).reversed()) { thought in
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(thought.plainText).lineLimit(1).font(.document(15))
                                        .foregroundStyle(theme.text.color.opacity(0.8))
                                    if let time = thought.time { TimeLabel(time: time) }
                                }
                            }
                        }
                        .paperShadow(theme, radius: 18, fill: theme.editorBg.color)
                    }
                    .accessibilityLabel("今天的隨手記")
                }
            }
            .buttonStyle(PressStyle(scale: 0.985))
            .padding(.horizontal, 14)
            DayTodos(day: .now, showsLine: false, addsMore: true).padding(.horizontal, margin)
        }
    }

    private func card(
        _ part: Day.Part, minHeight: CGFloat, @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack(spacing: 7) {
                Image(systemName: part.symbol).font(.system(size: 14, weight: .medium))
                Text(part.title).font(.interface(14, bold: true))
            }
            .foregroundStyle(theme.textMuted.color)
            content()
        }
        .multilineTextAlignment(.leading)
        .padding(16)
        .frame(maxWidth: .infinity, minHeight: minHeight, alignment: .topLeading)
        .flatPaper(theme, radius: 18, fill: theme.editorBg.color)
        .contentShape(.rect)
    }
}
