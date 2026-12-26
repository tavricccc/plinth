import SwiftUI

/// The two versions of a note that was changed in the same place on two devices, one at a time.
struct VersionsView: View {
    let versions: Vault.Versions
    /// The version that was on screen.
    let current: String

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var shown: String
    @State private var target: Int?

    init(versions: Vault.Versions, shown: String) {
        self.versions = versions
        current = shown
        _shown = State(initialValue: shown)
    }

    private var other: String { current == versions.note ? versions.copy : versions.note }

    private var text: String? { (try? Vault.read(shown)).flatMap { try? TextFormat.decode($0).0 } }

    var body: some View {
        let text = text
        NavigationStack {
            Group {
                if let text {
                    Group {
                        if Vault.isTypst(shown) {
                            TypstReading(text: text, path: shown)
                        } else {
                            ReadingView(
                                note: DayleafCore.parse(text), folder: Vault.url(Vault.folder(of: shown)), target: $target
                            ) { _ in }
                        }
                    }
                    .id(shown)
                } else {
                    EmptyMessage("無法讀取這個版本", symbol: "doc")
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(theme.frameBg.color.ignoresSafeArea())
            .safeAreaInset(edge: .bottom) {
                VStack(spacing: 4) {
                    Button {
                        library.keep(shown, of: versions)
                        dismiss()
                    } label: {
                        Text("保留這個版本").fontWeight(.semibold).foregroundStyle(theme.onInk).frame(maxWidth: .infinity, minHeight: 34)
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(text == nil)
                    Button("兩份都保留") {
                        library.keepBoth(versions)
                        dismiss()
                    }
                    .frame(minHeight: 44)
                }
                .interfaceFont(15, style: .subheadline)
                .padding(.horizontal, 20)
                .padding(.top, 10)
                .background(theme.frameBg.color)
            }
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消", systemImage: "xmark") { dismiss() } }
                ToolbarItem(placement: .principal) {
                    Picker("版本", selection: $shown) {
                        Text("目前版本").tag(current)
                        Text("另一個版本").tag(other)
                    }
                    .pickerStyle(.segmented)
                    .frame(width: 210)
                }
            }
        }
        .tint(theme.ink)
    }
}
