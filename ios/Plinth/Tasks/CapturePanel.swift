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
                    Color.black.opacity(theme.dark ? 0.4 : 0.12).contentShape(.rect)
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

    @State private var isChoosingFolder = false
    /// `nil` while the row of templates is folded up.
    @State private var templates: [NoteTemplate]?

    private enum Choice { case day, tags }

    var body: some View {
        @Bindable var capture = capture
        VStack(alignment: .leading, spacing: 12) {
            TextField("", text: $capture.text, axis: .vertical)
                .font(.interface(16))
                .lineSpacing(3)
                .lineLimit(capture.mode == .task ? 1...6 : 3...9)
                .foregroundStyle(theme.text.color)
                .tint(theme.accent.fill.color)
                .focused($isWriting)
                .padding(.horizontal, 10)
                .accessibilityLabel(capture.title(of: capture.mode))
                .onChange(of: capture.text) { finishLine(from: $0, to: $1) }
            if capture.mode == .task, choosing != nil || capture.day != nil || !capture.tags.isEmpty { options }
            HStack(spacing: 8) {
                if let todo = capture.todo {
                    delete { library.delete(todo) }
                } else if let thought = capture.thought {
                    delete { library.delete(thought) }
                } else {
                    modes
                }
                Spacer(minLength: 0)
                if capture.mode == .task {
                    toggle("日期", "calendar", .day, isOn: capture.day != nil)
                    toggle("標籤", "tag", .tags, isOn: !capture.tags.isEmpty)
                }
                if capture.mode == .note { round("展開", "arrow.up.left.and.arrow.down.right") { capture.expand() } }
                Button { capture.send() } label: {
                    Image(systemName: capture.isChanging ? "checkmark" : "arrow.up")
                        .font(.system(size: 16, weight: .bold))
                        .foregroundStyle(theme.onInk)
                        .frame(width: 38, height: 38)
                        .background(theme.ink, in: .circle)
                }
                .buttonStyle(PressStyle(scale: 0.9))
                .disabled(capture.isEmpty)
                .opacity(capture.isEmpty ? 0.3 : 1)
                .accessibilityLabel(capture.isChanging ? "完成" : "加入")
            }
            if capture.mode == .note { note }
        }
        .padding(12)
        .padding(.top, 6)
        .floating(theme, radius: 28)
        .frame(maxWidth: 560)
        .padding(.horizontal, 10)
        .padding(.bottom, 10)
        .animation(.quick, value: capture.mode)
        .animation(.quick, value: capture.isEmpty)
        .animation(.quick, value: choosing)
        .animation(.quick, value: templates == nil)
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

    /// What a new note starts from, and where it goes.
    private var note: some View {
        VStack(alignment: .leading, spacing: 0) {
            Divider().padding(.bottom, 4)
            row("doc.on.doc", "範本", detail: templates == nil ? "chevron.down" : "chevron.up") {
                templates = templates == nil ? Capture.templates : nil
            }
            .accessibilityValue(templates == nil ? "已收合" : "已展開")
            if let templates {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        chip("空白筆記", isOn: false) { capture.start(from: nil) }
                        ForEach(templates) { template in
                            chip(template.name, isOn: false) { capture.start(from: template) }
                        }
                    }
                    .padding(.horizontal, 2)
                }
                .scrollClipDisabled()
                .padding(.vertical, 6)
                .transition(.opacity)
                .accessibilityIdentifier("templates")
            }
            row(
                capture.folder.isEmpty ? "house" : library.icon(of: capture.folder).symbol,
                capture.folder.isEmpty ? "主頁" : capture.folder, detail: "chevron.up.chevron.down"
            ) { isChoosingFolder = true }
            .accessibilityLabel("儲存位置")
            .accessibilityValue(capture.folder.isEmpty ? "主頁" : capture.folder)
        }
        .sheet(isPresented: $isChoosingFolder, onDismiss: { isWriting = true }) {
            FolderSheet(title: "儲存位置", current: capture.folder) { capture.folder = $0 }
        }
        .transition(.opacity)
    }

    private func row(_ symbol: String, _ title: String, detail: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 10) {
                Image(systemName: symbol)
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(theme.textMuted.color)
                    .frame(width: 24)
                Text(title).font(.interface(14, style: .subheadline)).foregroundStyle(theme.text.color)
                    .lineLimit(1).truncationMode(.head)
                Spacer(minLength: 0)
                Image(systemName: detail).font(.caption.weight(.semibold)).foregroundStyle(theme.textDim.color)
            }
            .padding(.horizontal, 10)
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle())
    }

    private var modes: some View {
        HStack(spacing: 0) {
            ForEach(Capture.Mode.allCases, id: \.self) { mode in
                SegmentButton(title: capture.title(of: mode), symbol: capture.symbol(of: mode), isOn: capture.mode == mode) { capture.mode = mode }
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }

    /// What was chosen, or what there is to choose from. A menu would put the keyboard away.
    private var options: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                switch choosing {
                case .day: days
                case .tags: tags
                case nil:
                    if let day = capture.day { chip(Day.label(of: day), "calendar", isOn: true) { choosing = .day } }
                    ForEach(capture.tags, id: \.self) { tag in chip(tag, "tag", isOn: true) { choosing = .tags } }
                }
            }
            .padding(.horizontal, 2)
        }
        .scrollClipDisabled()
        .id(choosing)
        .transition(.opacity)
        .animation(.quick, value: capture.day)
        .animation(.quick, value: capture.tags)
    }

    /// Opens the choices for the date or the tags.
    private func toggle(_ title: String, _ symbol: String, _ choice: Choice, isOn: Bool) -> some View {
        Button {
            if choice == .tags, library.tags.isEmpty, capture.tags.isEmpty {
                isNamingTag = true
            } else {
                choosing = choosing == choice ? nil : choice
            }
        } label: {
            Image(systemName: symbol)
                .font(.system(size: 16, weight: .medium))
                .foregroundStyle(isOn || choosing == choice ? theme.accent.text.color : theme.text.color)
                .frame(width: 38, height: 38)
                .background(choosing == choice ? theme.accent.soft.color : .clear, in: .circle)
                .contentShape(.circle)
        }
        .buttonStyle(PressStyle(scale: 0.9))
        .accessibilityLabel(title)
        .accessibilityAddTraits(choosing == choice ? .isSelected : [])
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

    private func delete(_ action: @escaping () -> Void) -> some View {
        round("刪除", "trash") {
            capture.close()
            action()
        }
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
