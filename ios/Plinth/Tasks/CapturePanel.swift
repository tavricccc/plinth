import SwiftUI

/// The panel above the keyboard that the "+" button opens, in front of any screen.
struct CapturePanel: View {
    @Environment(Capture.self) private var capture
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack(alignment: .bottom) {
            if capture.isOpen {
                Button { capture.close() } label: {
                    Color.black.opacity(theme.dark ? 0.55 : 0.26).contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("關閉")
                .ignoresSafeArea()
                .transition(.opacity)
                Panel()
                    .transition(
                        reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.glide, value: capture.isOpen)
    }
}

private struct Panel: View {
    @Environment(Capture.self) private var capture
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @FocusState private var isWriting: Bool
    /// What there is to choose from right now.
    @State private var choosing: Choice?
    @State private var isPickingDay = false
    @State private var isNamingTag = false
    @State private var newTag = ""
    /// Counts what was sent without closing the panel.
    @State private var sent = 0

    private enum Choice { case day, tags }

    var body: some View {
        @Bindable var capture = capture
        VStack(alignment: .leading, spacing: 12) {
            TextField("", text: $capture.text, axis: .vertical)
                .font(.interface(18))
                .lineSpacing(3)
                .lineLimit(capture.mode == .task ? 1...6 : 3...9)
                .foregroundStyle(theme.text.color)
                .tint(theme.accent.fill.color)
                .focused($isWriting)
                .padding(.horizontal, 10)
                .accessibilityLabel(capture.mode.title)
                .onChange(of: capture.text) { finishLine(from: $0, to: $1) }
            if capture.mode == .task { options }
            HStack(spacing: 8) {
                if let todo = capture.todo {
                    round("刪除", "trash") {
                        capture.close()
                        library.delete(todo)
                    }
                } else {
                    modes
                }
                Spacer(minLength: 0)
                if capture.mode == .note { round("展開", "arrow.up.left.and.arrow.down.right") { capture.expand() } }
                Button { capture.send() } label: {
                    Image(systemName: capture.todo == nil ? "arrow.up" : "checkmark")
                        .font(.system(size: 18, weight: .bold))
                        .foregroundStyle(theme.onInk)
                        .frame(width: 44, height: 44)
                        .background(theme.ink, in: .circle)
                }
                .buttonStyle(PressStyle(scale: 0.9))
                .disabled(capture.isEmpty)
                .opacity(capture.isEmpty ? 0.3 : 1)
                .accessibilityLabel(capture.todo == nil ? "加入" : "完成")
            }
        }
        .padding(12)
        .padding(.top, 6)
        .background {
            RoundedRectangle(cornerRadius: 26, style: .continuous).fill(theme.popupBg.color)
                .shadow(color: .black.opacity(theme.dark ? 0.5 : 0.2), radius: 24, y: 10)
        }
        .frame(maxWidth: 560)
        .padding(.horizontal, 10)
        .padding(.bottom, 10)
        .animation(.quick, value: capture.mode)
        .animation(.quick, value: capture.isEmpty)
        .sensoryFeedback(.selection, trigger: capture.mode)
        .sensoryFeedback(.success, trigger: sent)
        .accessibilityAddTraits(.isModal)
        .onAppear { isWriting = true }
        .alert("新增標籤", isPresented: $isNamingTag) {
            TextField("名稱", text: $newTag)
            Button("新增") {
                if let tag = Todo.tag(from: newTag), !capture.tags.contains(tag) { capture.tags.append(tag) }
                (newTag, isWriting) = ("", true)
            }
            Button("取消", role: .cancel) { (newTag, isWriting) = ("", true) }
        }
    }

    /// In a list of tasks, Return is the end of one and the start of the next.
    private func finishLine(from old: String, to new: String) {
        func lines(_ text: String) -> Int { text.reduce(0) { $1.isNewline ? $0 + 1 : $0 } }
        guard capture.mode == .task, lines(new) > lines(old), let end = new.lastIndex(where: \.isNewline)
        else { return }
        if capture.todo != nil {
            capture.text = new.replacing("\n", with: " ")
            return capture.send()
        }
        // Fast typing arrives together with the Return before it.
        capture.text = String(new[..<end])
        if !capture.isEmpty {
            capture.send(goesOn: true)
            sent += 1
        }
        capture.text += new[new.index(after: end)...]
    }

    private var modes: some View {
        HStack(spacing: 0) {
            ForEach(Capture.Mode.allCases, id: \.self) { mode in
                let isOn = capture.mode == mode
                Button { capture.mode = mode } label: {
                    Text(mode.title)
                        .font(.interface(15, bold: isOn, style: .subheadline))
                        .foregroundStyle(isOn ? theme.accent.text.color : theme.textMuted.color)
                        .padding(.horizontal, 14)
                        .frame(minHeight: 38)
                        .background(isOn ? theme.accent.soft.color : .clear, in: .rect(cornerRadius: 12))
                        .contentShape(.rect.inset(by: -3))
                }
                .buttonStyle(PressStyle(scale: 0.95))
                .accessibilityAddTraits(isOn ? .isSelected : [])
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }

    /// The date and the tags. A menu would put the keyboard away, so the choices open up in here.
    private var options: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let choosing {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        switch choosing {
                        case .day: days
                        case .tags: tags
                        }
                    }
                    .padding(.horizontal, 2)
                }
                .scrollClipDisabled()
                .transition(.opacity)
                .id(choosing)
            }
            HStack(spacing: 8) {
                chip(
                    capture.day.map { Day.label(of: $0) } ?? "日期", "calendar",
                    isOn: capture.day != nil || choosing == .day
                ) { choosing = choosing == .day ? nil : .day }
                chip(
                    capture.tags.isEmpty ? "標籤" : capture.tags.joined(separator: "、"), "number",
                    isOn: !capture.tags.isEmpty || choosing == .tags
                ) {
                    if library.tags.isEmpty, capture.tags.isEmpty {
                        isNamingTag = true
                    } else {
                        choosing = choosing == .tags ? nil : .tags
                    }
                }
            }
            .padding(.horizontal, 2)
        }
        .animation(.quick, value: choosing)
        .animation(.quick, value: capture.day)
        .animation(.quick, value: capture.tags)
    }

    @ViewBuilder private var days: some View {
        ForEach(DayChoices.all, id: \.title) { title, _, date in
            let isOn = capture.day.map { Day.isSame($0, date) } == true
            chip(title, isOn: isOn) {
                capture.day = isOn ? nil : date
                choosing = nil
            }
        }
        chip("選日期", isOn: false) { isPickingDay = true }
            .popover(isPresented: $isPickingDay) {
                DayPicker(day: capture.day ?? .now) { day in
                    capture.day = day
                    (isPickingDay, choosing) = (false, nil)
                }
                .presentationCompactAdaptation(.popover)
                .onDisappear { isWriting = true }
            }
        if capture.day != nil {
            chip("不設日期", isOn: false) { (capture.day, choosing) = (nil, nil) }
        }
    }

    @ViewBuilder private var tags: some View {
        // Also those that were just made up.
        ForEach(library.tags + capture.tags.filter { !library.tags.contains($0) }, id: \.self) { tag in
            let isOn = capture.tags.contains(tag)
            chip(tag, isOn: isOn) {
                if isOn { capture.tags.removeAll { $0 == tag } } else { capture.tags.append(tag) }
            }
        }
        chip("新增", "plus", isOn: false) { isNamingTag = true }
            .accessibilityLabel("新增標籤")
    }

    private func chip(
        _ title: String, _ symbol: String? = nil, isOn: Bool, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) { Chip(title: title, symbol: symbol, isOn: isOn) }
            .buttonStyle(PressStyle(scale: 0.94))
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private func round(_ title: String, _ symbol: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 16, weight: .medium))
                .foregroundStyle(theme.text.color)
                .frame(width: 44, height: 44)
                .contentShape(.circle)
        }
        .buttonStyle(PressStyle(scale: 0.9))
        .accessibilityLabel(title)
    }
}

/// A month to pick a day from; a tap is enough.
struct DayPicker: View {
    @State var day: Date
    let pick: (Date) -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        DatePicker("日期", selection: $day, displayedComponents: .date)
            .datePickerStyle(.graphical)
            .environment(\.locale, Day.locale)
            .tint(theme.accent.fill.color)
            .frame(width: 320)
            .padding(8)
            .onChange(of: day) { pick(day) }
    }
}
