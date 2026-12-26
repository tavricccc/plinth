import SwiftUI

/// Where tasks and thoughts are written, at the bottom of 今天 and 待辦. It reads the day and the tags
/// out of what is typed, and says which day it understood.
struct EntryLine: View {
    /// The day on screen, or `nil` where there are only tasks.
    var day: Date?
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme
    @FocusState private var isWriting: Bool
    /// Counts what was sent, for the feedback.
    @State private var sent = 0

    private var takesThoughts: Bool { day != nil && capture.linesAreThoughts }
    private var hint: String { takesThoughts ? "想到什麼就寫下來" : "要做什麼？可以寫「明天」或 #標籤" }

    var body: some View {
        @Bindable var capture = capture
        let isEmpty = capture.line.allSatisfy(\.isWhitespace)
        HStack(spacing: 10) {
            kind
            TextField("", text: $capture.line, prompt: Text(hint).foregroundStyle(theme.textDim.color))
                .interfaceFont(16)
                .foregroundStyle(theme.text.color)
                .tint(theme.accent.fill.color)
                .focused($isWriting)
                .submitLabel(.send)
                .onSubmit(send)
                .onKeyPress(.tab) { switchKind() ? .handled : .ignored }
                .frame(minHeight: 34)
                .accessibilityLabel(hint)
                .accessibilityIdentifier("entry")
            if !takesThoughts, let day = Words(capture.line).day {
                Text(Day.label(of: day)).interfaceFont(13, style: .footnote).foregroundStyle(theme.accent.text.color)
                    .lineLimit(1).fixedSize()
                    .transition(.opacity)
                    .accessibilityIdentifier("entryDay")
            }
            if !isEmpty {
                Button(action: send) {
                    Image(systemName: "arrow.up").font(.system(size: 15, weight: .bold))
                        .foregroundStyle(theme.accent.onFill.color)
                        .frame(width: 34, height: 34)
                        .background(theme.accent.fill.color, in: Leaf.chip)
                        .contentShape(.rect.inset(by: -6))
                }
                .buttonStyle(PressStyle(scale: 0.9))
                .accessibilityLabel("加入")
                .transition(.scale(scale: 0.8).combined(with: .opacity))
            }
        }
        .padding(6)
        .floating(theme, .day)
        .contentShape(.rect)
        .onTapGesture { isWriting = true }
        .animation(.quick, value: isEmpty)
        .animation(.quick, value: capture.linesAreThoughts)
        .sensoryFeedback(.selection, trigger: capture.linesAreThoughts)
        .sensoryFeedback(.success, trigger: sent)
        .onChange(of: isWriting) { capture.isTyping = $1 }
        .onDisappear { capture.isTyping = false }
    }

    @ViewBuilder private var kind: some View {
        let label = Text(takesThoughts ? "隨手記" : "待辦").interfaceFont(13, style: .footnote)
            .foregroundStyle(theme.accent.text.color)
            .lineLimit(1).fixedSize()
            .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
            .padding(.horizontal, 11)
            .frame(minHeight: 34)
            .background(theme.accent.soft.color, in: Leaf.chip)
        if day == nil {
            label.accessibilityHidden(true)
        } else {
            Button { _ = switchKind() } label: { label.contentShape(.rect.inset(by: -6)) }
                .buttonStyle(PressStyle(scale: 0.94))
                .accessibilityHint(takesThoughts ? "切換成待辦" : "切換成隨手記")
                .accessibilityIdentifier("entryKind")
        }
    }

    private func switchKind() -> Bool {
        guard day != nil else { return false }
        capture.linesAreThoughts.toggle()
        return true
    }

    /// One goes on writing after it.
    private func send() {
        // Return in an empty line puts the keyboard away.
        guard !capture.line.allSatisfy(\.isWhitespace) else { return isWriting = false }
        if capture.sendLine(on: day) { sent += 1 }
        isWriting = true
    }
}

/// The entry line over the end of a screen, above the tabs or the keyboard.
struct EntryDock: View {
    var day: Date?
    @Environment(Capture.self) private var capture
    @Environment(Bars.self) private var bars
    @Environment(Desk.self) private var desk
    @Environment(\.theme) private var theme

    var body: some View {
        EntryLine(day: day)
            .frame(maxWidth: PageMetrics.widest - 24)
            .padding(.horizontal, 12)
            .padding(.top, 14)
            .padding(.bottom, desk.isWide || capture.isTyping ? 10 : TabBar.height + 8)
            // In line with the diary, or with the head of the tasks.
            .frame(maxWidth: .infinity, alignment: day == nil ? .leading : .center)
            .fadesOutBelow(theme)
            .measured(as: .entry, in: bars)
    }
}
