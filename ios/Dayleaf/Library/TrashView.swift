import SwiftUI

/// Deleted notes and folders, which can come back for 30 days.
struct TrashView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var items = Trash.items()
    @State private var removing: Trash.Item?

    var body: some View {
        NavigationStack {
            List(items) { item in
                HStack(spacing: 14) {
                    Image(systemName: item.isFolder ? "folder" : "doc.text")
                        .font(.system(size: 20))
                        .foregroundStyle(
                            item.isFolder ? Hue.gray.symbol : theme.textMuted.color)
                        .frame(width: 26)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(item.name).foregroundStyle(theme.text.color).lineLimit(1)
                        Text("還剩 \(daysLeft(item)) 天")
                            .interfaceFont(13, style: .footnote)
                            .foregroundStyle(theme.textMuted.color)
                    }
                    Spacer()
                    Button("復原") {
                        library.restore(item)
                        withAnimation(.glide) { items = Trash.items() }
                    }
                    .fontWeight(.semibold)
                    .buttonStyle(.borderless)
                    .frame(minHeight: 44)
                }
                .listRowBackground(theme.popupBg.color)
                .listRowSeparatorTint(theme.border.color)
                .swipeActions {
                    Button("永久刪除", systemImage: "trash") { removing = item }
                        .tint(theme.error.color)
                }
            }
            .interfaceFont(15, style: .subheadline)
            .softTopEdge()
            .listStyle(.insetGrouped)
            .scrollContentBackground(.hidden)
            .background(theme.frameBg.color.ignoresSafeArea())
            .overlay {
                if items.isEmpty {
                    EmptyMessage("沒有刪除的項目", symbol: "trash")
                }
            }
            .navigationTitle("最近刪除")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { DoneButton { dismiss() } }
            }
            .confirmationDialog(
                "永久刪除「\(removing?.name ?? "")」？",
                isPresented: Binding { removing != nil } set: { if !$0 { removing = nil } },
                titleVisibility: .visible,
                presenting: removing
            ) { item in
                Button("永久刪除", role: .destructive) {
                    library.purge(item)
                    withAnimation(.glide) { items = Trash.items() }
                }
            } message: { _ in
                Text("永久刪除後無法復原。雲端筆記的變更會同步到其他裝置。")
            }
        }
        .tint(theme.ink)
        .formSized()
    }

    private func daysLeft(_ item: Trash.Item) -> Int {
        max(1, 30 - Int(-item.deleted.timeIntervalSinceNow / 86_400))
    }
}
