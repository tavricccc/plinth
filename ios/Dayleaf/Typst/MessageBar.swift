import SwiftUI

/// What Typst says about a text in one line. A tap shows all of it, and from there one gets to the place.
struct MessageBar: View {
    let messages: [TypstMessage]
    /// The one that matters now.
    let first: Int
    /// The line in the text that a message is about, counted from 1.
    let line: (Int) -> Int?
    let open: (Int) -> Void

    @State private var isOpen = false
    /// Of all messages below each other.
    @State private var height: CGFloat = 80
    @Environment(\.theme) private var theme

    var body: some View {
        Group {
            if isOpen { list } else { closed }
        }
        .frame(maxWidth: 480)
        .floating(theme, radius: 22)
        .padding(.horizontal, 12)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("messages")
        .animation(.quick, value: isOpen)
    }

    private var closed: some View {
        Button { isOpen = true } label: {
            HStack(spacing: 10) {
                symbol(messages[first])
                Text(messages[first].words).lineLimit(1).foregroundStyle(theme.text.color)
                Spacer(minLength: 0)
                if messages.count > 1 {
                    Text(messages.count.formatted()).foregroundStyle(theme.textMuted.color)
                        .accessibilityLabel("共 \(messages.count) 則")
                }
            }
            .interfaceFont(14, style: .subheadline)
            .padding(.horizontal, 16)
            .frame(maxWidth: .infinity, minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.98))
    }

    private var list: some View {
        VStack(spacing: 0) {
            ScrollView { rows.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 } }
                .scrollBounceBehavior(.basedOnSize)
                .frame(height: min(height, 300))
            Button { isOpen = false } label: {
                Image(systemName: "chevron.compact.down")
                    .font(.system(size: 20, weight: .medium))
                    .foregroundStyle(theme.textMuted.color)
                    .frame(maxWidth: .infinity, minHeight: 36)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("收起")
        }
    }

    private var rows: some View {
        VStack(alignment: .leading, spacing: 0) {
            // That of the bar comes first, so that it stays under the finger.
            ForEach([first] + messages.indices.filter { $0 != first }, id: \.self) { index in
                if index != first { Divider().overlay(theme.border.color).padding(.leading, 42) }
                row(index)
            }
        }
    }

    private func row(_ index: Int) -> some View {
        let message = messages[index]
        let line = line(index)
        return Button {
            isOpen = false
            open(index)
        } label: {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                symbol(message)
                VStack(alignment: .leading, spacing: 4) {
                    Text(message.words).foregroundStyle(theme.text.color)
                    ForEach(message.advice, id: \.self) { Text($0).foregroundStyle(theme.text.color.opacity(0.8)) }
                    if let place = message.file ?? line.map({ "第 \($0) 行" }) {
                        Text(place).foregroundStyle(line == nil ? theme.textMuted.color : theme.accent.text.color)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .interfaceFont(14, style: .subheadline)
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle(scale: 0.99))
        .disabled(line == nil)
    }

    private func symbol(_ message: TypstMessage) -> some View {
        Image(systemName: message.error ? "exclamationmark.circle.fill" : "exclamationmark.triangle.fill")
            .font(.system(size: 15, weight: .semibold))
            .foregroundStyle((message.error ? theme.error : theme.late).color)
            .accessibilityLabel(message.error ? "錯誤" : "警告")
    }
}
