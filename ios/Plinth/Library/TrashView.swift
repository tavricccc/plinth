import SwiftUI

/// Deleted notes, which can come back for 30 days.
struct TrashView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var items = Trash.items()
    @State private var removing: Trash.Item?

    var body: some View {
        NavigationStack {
            List(items) { item in
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(item.name).foregroundStyle(theme.text.color).lineLimit(1)
                        Text("還剩 \(daysLeft(item)) 天")
                            .font(.subheadline)
                            .foregroundStyle(theme.textMuted.color)
                    }
                    Spacer()
                    Button("復原") {
                        library.restore(item)
                        items = Trash.items()
                    }
                    .buttonStyle(.borderless)
                    .frame(minHeight: 44)
                }
                .listRowBackground(Color.clear)
                .listRowSeparatorTint(theme.border.color)
                .swipeActions {
                    Button("永久刪除", systemImage: "trash") { removing = item }
                        .tint(theme.error.color)
                }
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
            .background(theme.editorBg.color.ignoresSafeArea())
            .overlay {
                if items.isEmpty {
                    Text("沒有刪除的筆記").foregroundStyle(theme.textMuted.color)
                }
            }
            .navigationTitle("最近刪除")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("完成") { dismiss() } }
            }
            .confirmationDialog(
                "永久刪除「\(removing?.name ?? "")」？",
                isPresented: Binding { removing != nil } set: { if !$0 { removing = nil } },
                titleVisibility: .visible,
                presenting: removing
            ) { item in
                Button("永久刪除", role: .destructive) {
                    do { try Trash.remove(item) } catch { library.notice = .init(text: "無法刪除") }
                    items = Trash.items()
                }
            }
        }
    }

    private func daysLeft(_ item: Trash.Item) -> Int {
        max(1, 30 - Int(-item.deleted.timeIntervalSinceNow / 86_400))
    }
}
