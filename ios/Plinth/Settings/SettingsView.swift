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
                    HStack(spacing: 12) {
                        Text("字").font(.system(size: 14))
                        Slider(value: $appearance.textSize, in: Appearance.sizes, step: 1) { Text("文字大小") }
                        Text("字").font(.system(size: 24))
                    }
                    .frame(minHeight: 44)
                }
                .listRowBackground(theme.cardBg.color)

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
                .listRowBackground(theme.cardBg.color)

                Section {
                    LabeledContent("版本", value: version)
                }
                .listRowBackground(theme.cardBg.color)
            }
            .foregroundStyle(theme.text.color)
            .scrollContentBackground(.hidden)
            .background(theme.frameBg.color.ignoresSafeArea())
            .navigationTitle("設定")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("完成") { dismiss() } }
            }
        }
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

/// Every theme as a small page in its own colors.
private struct ThemePicker: View {
    @Environment(Appearance.self) private var appearance
    @Environment(\.theme) private var theme

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 14) {
                swatch(nil, name: "自動", colors: ["day", "night"])
                ForEach(Theme.all) { swatch($0.id, name: $0.nameZhTw, colors: [$0.id]) }
            }
            .padding(.vertical, 8)
            .padding(.horizontal, 2)
        }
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
                                Text("文").font(.system(size: 18, weight: .semibold))
                                    .foregroundStyle(page.text.color)
                            }
                        }
                    }
                }
                .frame(width: 56, height: 56)
                .clipShape(.rect(cornerRadius: 12))
                .overlay {
                    RoundedRectangle(cornerRadius: 12)
                        .strokeBorder(
                            isChosen ? theme.accent.color : theme.border.color, lineWidth: isChosen ? 2 : 1)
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
