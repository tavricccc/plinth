import SwiftUI

struct SettingsView: View {
    @Environment(Appearance.self) private var appearance
    @Environment(SyncService.self) private var sync
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var server = ""
    @State private var username = ""
    @State private var password = ""
    @AppStorage(Photo.compressesKey) private var compressesPictures = true
    @AppStorage(Photo.qualityKey) private var pictureQuality = Photo.defaultQuality

    var body: some View {
        @Bindable var appearance = appearance
        NavigationStack {
            Form {
                Section("外觀") {
                    Group {
                        ThemePicker()
                        HuePicker()
                        TextSample()
                    }
                    // The lines between them are as wide as they are, not as the text in them.
                    .alignmentGuide(.listRowSeparatorLeading) { _ in 0 }
                    NavigationLink { FontPicker() } label: {
                        LabeledContent { Text(appearance.typeface.name) } label: {
                            Label { Text("字體") } icon: { LetterSymbol() }
                        }
                    }
                    HStack(spacing: 12) {
                        Text("字").font(.document(13))
                        Slider(value: $appearance.textSize, in: Appearance.sizes, step: 1) { Text("文字大小") }
                            .tint(theme.accent.fill.color)
                        Text("字").font(.document(21))
                    }
                    .frame(minHeight: 44)
                }
                .listRowBackground(theme.popupBg.color)

                Section("圖片") {
                    Toggle(isOn: $compressesPictures.animation(.quick)) {
                        Label("自動壓縮成 WebP", systemImage: "photo")
                    }
                    .tint(theme.accent.fill.color)
                    if compressesPictures {
                        HStack(spacing: 12) {
                            Text("品質")
                            // Steps would draw a dot for each percent.
                            Slider(
                                value: Binding { pictureQuality } set: { pictureQuality = $0.rounded() },
                                in: Photo.qualities
                            ) { Text("圖片品質") }
                            .tint(theme.accent.fill.color)
                            Text("\(Int(pictureQuality))%").monospacedDigit()
                                .foregroundStyle(theme.textMuted.color)
                                .frame(minWidth: 44, alignment: .trailing)
                        }
                        .frame(minHeight: 44)
                    }
                }
                .listRowBackground(theme.popupBg.color)

                Section("同步") {
                    LabeledContent {
                        TextField("", text: $server, prompt: Text(verbatim: "dayleaf-sync.example.workers.dev"))
                            .textContentType(.URL)
                            .keyboardType(.URL)
                            .accessibilityLabel("伺服器")
                    } label: {
                        Label("伺服器", systemImage: "server.rack")
                    }
                    LabeledContent {
                        TextField("", text: $username)
                            .textContentType(.username)
                            .accessibilityLabel("帳號")
                    } label: {
                        Label("帳號", systemImage: "person")
                    }
                    LabeledContent {
                        SecureField("", text: $password, prompt: Text(sync.token.isEmpty ? "" : "••••••••"))
                            .textContentType(.password)
                            .accessibilityLabel("密碼")
                    } label: {
                        Label("密碼", systemImage: "lock")
                    }
                    if needsSignIn {
                        Button(sync.isSigningIn ? "登入中…" : "登入") {
                            Task {
                                if await sync.signIn(server: server, username: username, password: password) {
                                    password = ""
                                }
                            }
                        }
                        .disabled(sync.isSigningIn)
                    } else if sync.state != .off {
                        Button { Task { await sync.sync() } } label: { status }
                            .disabled(sync.state == .running)
                        Button("登出", role: .destructive) {
                            Task {
                                await sync.signOut()
                                password = ""
                            }
                        }
                    }
                    if case .failed(let reason) = sync.state, needsSignIn {
                        Text(reason)
                            .interfaceFont(13, style: .footnote)
                            .foregroundStyle(theme.error.color)
                            .multilineTextAlignment(.leading)
                    }
                }
                .multilineTextAlignment(.trailing)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .listRowBackground(theme.popupBg.color)

                Section {
                    LabeledContent { Text(version) } label: { Label("版本", systemImage: "info.circle") }
                }
                .listRowBackground(theme.popupBg.color)
            }
            .interfaceFont(15, style: .subheadline)
            .foregroundStyle(theme.text.color)
            .listRowSeparatorTint(theme.border.color)
            .softTopEdge()
            .contentMargins(.top, 8, for: .scrollContent)
            .scrollContentBackground(.hidden)
            .background(theme.frameBg.color.ignoresSafeArea())
            .navigationTitle("設定")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { DoneButton { dismiss() } }
            }
        }
        .tint(theme.ink)
        .onAppear { (server, username, password) = (sync.server, sync.username, "") }
        .preferredColorScheme(appearance.colorScheme)
        .formSized()
    }

    private var needsSignIn: Bool {
        sync.token.isEmpty || server != sync.server || username != sync.username || !password.isEmpty
    }

    private var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    @ViewBuilder private var status: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(sync.state == .running ? "同步中…" : "立即同步")
            switch sync.state {
            case .idle(let date?):
                Text("上次同步：\(date.formatted(date: .abbreviated, time: .shortened))")
                    .interfaceFont(13, style: .footnote)
                    .foregroundStyle(theme.textMuted.color)
                if !sync.oversized.isEmpty {
                    Text("檔案太大，未同步：\(sync.oversized.joined(separator: "、"))")
                        .interfaceFont(13, style: .footnote)
                        .foregroundStyle(theme.error.color)
                        .multilineTextAlignment(.leading)
                }
                if !sync.blocked.isEmpty {
                    Text("無法同步：\(sync.blocked.joined(separator: "、"))")
                        .interfaceFont(13, style: .footnote)
                        .foregroundStyle(theme.error.color)
                        .multilineTextAlignment(.leading)
                }
            case .failed(let reason):
                Text(reason)
                    .interfaceFont(13, style: .footnote)
                    .foregroundStyle(theme.error.color)
                    .multilineTextAlignment(.leading)
            default:
                EmptyView()
            }
        }
    }
}

/// What a note looks like with the chosen font and size.
private struct TextSample: View {
    @Environment(Appearance.self) private var appearance

    var body: some View {
        let size = UIFontMetrics(forTextStyle: .body).scaledValue(for: appearance.textSize)
        VStack(alignment: .leading, spacing: size * 0.4) {
            Text("標題").font(.document(size * TextScale.heading(1), bold: true))
            Text("內文和 English 是這個大小").font(.document(size)).lineSpacing(size * 0.24)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, 6)
        .accessibilityHidden(true)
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
                    .interfaceFont(12, bold: isChosen, style: .caption)
                    .foregroundStyle(isChosen ? theme.text.color : theme.textMuted.color)
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityIdentifier("theme-" + (id ?? "auto"))
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}
