import SwiftUI

struct SettingsView: View {
    @Environment(Appearance.self) private var appearance
    @Environment(SyncService.self) private var sync
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var server = ""
    @State private var token = ""

    var body: some View {
        @Bindable var appearance = appearance
        NavigationStack {
            Form {
                Section("外觀") {
                    ThemePicker()
                    HuePicker()
                    HStack(spacing: 12) {
                        Text("字").font(.system(size: 14))
                        Slider(value: $appearance.textSize, in: Appearance.sizes, step: 1) { Text("文字大小") }
                            .tint(theme.accent.fill.color)
                        Text("字").font(.system(size: 24))
                    }
                    .frame(minHeight: 44)
                }
                .listRowBackground(theme.popupBg.color)

                Section("同步") {
                    LabeledContent("伺服器") {
                        TextField("", text: $server, prompt: Text(verbatim: "plinth-sync.example.workers.dev"))
                            .textContentType(.URL)
                            .keyboardType(.URL)
                    }
                    LabeledContent("金鑰") {
                        SecureField("", text: $token)
                    }
                    if hasChanges {
                        Button("連線") { sync.configure(server: server, token: token) }
                    } else if sync.state != .off {
                        Button { Task { await sync.sync() } } label: { status }
                            .disabled(sync.state == .running)
                    }
                }
                .multilineTextAlignment(.trailing)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .listRowBackground(theme.popupBg.color)

                Section {
                    LabeledContent("版本", value: version)
                }
                .listRowBackground(theme.popupBg.color)
            }
            .foregroundStyle(theme.text.color)
            .scrollContentBackground(.hidden)
            .background(theme.frameBg.color.ignoresSafeArea())
            .navigationTitle("設定")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { DoneButton { dismiss() } }
            }
        }
        .tint(theme.ink)
        .onAppear { (server, token) = (sync.server, sync.token) }
        .preferredColorScheme(appearance.colorScheme)
    }

    private var hasChanges: Bool { server != sync.server || token != sync.token }

    private var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    @ViewBuilder private var status: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(sync.state == .running ? "同步中…" : "立即同步")
            switch sync.state {
            case .idle(let date?):
                Text("上次同步：\(date.formatted(date: .abbreviated, time: .shortened))")
                    .font(.subheadline)
                    .foregroundStyle(theme.textMuted.color)
            case .failed(let reason):
                Text(reason)
                    .font(.subheadline)
                    .foregroundStyle(theme.error.color)
                    .multilineTextAlignment(.leading)
            default:
                EmptyView()
            }
        }
    }
}

/// The ten colors that what is chosen can have.
private struct HuePicker: View {
    @Environment(Appearance.self) private var appearance
    @Environment(\.theme) private var theme

    var body: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 0), count: 5), spacing: 4) {
            ForEach(Hue.allCases) { hue in
                let isChosen = appearance.hue == hue
                let fill = Accent.of(hue, dark: theme.dark).fill.color
                Button {
                    UISelectionFeedbackGenerator().selectionChanged()
                    withAnimation(.quick) { appearance.hue = hue }
                } label: {
                    Circle().fill(fill).frame(width: 30, height: 30)
                        .padding(5)
                        .overlay { Circle().strokeBorder(isChosen ? fill : .clear, lineWidth: 2.5) }
                        .frame(maxWidth: .infinity, minHeight: 48)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(hue.name)
                .accessibilityAddTraits(isChosen ? .isSelected : [])
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("強調色")
    }
}

/// The appearances as small pages in their own colors.
private struct ThemePicker: View {
    @Environment(Appearance.self) private var appearance
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 14) {
            swatch(nil, name: "自動", colors: ["day", "night"])
            ForEach(Theme.all) { swatch($0.id, name: $0.nameZhTw, colors: [$0.id]) }
        }
        .padding(.vertical, 8)
    }

    private func swatch(_ id: String?, name: String, colors: [String]) -> some View {
        let isChosen = appearance.themeID == id
        return Button {
            UISelectionFeedbackGenerator().selectionChanged()
            appearance.themeID = id
        } label: {
            VStack(spacing: 6) {
                HStack(spacing: 0) {
                    ForEach(colors, id: \.self) { color in
                        if let page = Theme.all.first(where: { $0.id == color }) {
                            ZStack {
                                page.editorBg.color
                                Text("文").font(.document(19, bold: true))
                                    .foregroundStyle(page.text.color)
                            }
                        }
                    }
                }
                .frame(maxWidth: .infinity)
                .frame(height: 72)
                .clipShape(.rect(cornerRadius: 14))
                .overlay {
                    RoundedRectangle(cornerRadius: 14)
                        .strokeBorder(
                            isChosen ? theme.accent.fill.color : theme.border.color, lineWidth: isChosen ? 2.5 : 1)
                }
                Text(name)
                    .font(.footnote.weight(isChosen ? .semibold : .regular))
                    .foregroundStyle(isChosen ? theme.text.color : theme.textMuted.color)
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityIdentifier("theme-" + (id ?? "auto"))
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}
