import SwiftUI
import UniformTypeIdentifiers

/// Every font there is for notes, each written in itself.
struct FontPicker: View {
    @Environment(Appearance.self) private var appearance
    @Environment(\.theme) private var theme
    @State private var own: [Typeface] = []
    @State private var installed: [Typeface] = []
    @State private var query = ""
    @State private var isPickingFile = false
    @State private var problem: String?

    var body: some View {
        List {
            if query.isEmpty {
                Section {
                    row(.builtIn)
                    row(.swei)
                    row(.system)
                }
                .listRowBackground(theme.popupBg.color)
                Section("自己的字體") {
                    ForEach(own) { typeface in
                        row(typeface).swipeActions {
                            Button("刪除", systemImage: "trash", role: .destructive) { remove(typeface) }
                        }
                    }
                    Button { isPickingFile = true } label: {
                        Label("加入字體檔", systemImage: "plus").frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .listRowBackground(theme.popupBg.color)
            }
            section("iPhone 裡的中文字體", installed.filter(\.isChinese))
            section("只有英文的字體", installed.filter { !$0.isChinese })
        }
        .font(.interface(15, style: .subheadline))
        .foregroundStyle(theme.text.color)
        .listRowSeparatorTint(theme.border.color)
        .softTopEdge()
        .contentMargins(.top, 8, for: .scrollContent)
        .scrollContentBackground(.hidden)
        .background(theme.frameBg.color.ignoresSafeArea())
        .navigationTitle("字體")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "搜尋")
        .task {
            own = FontFiles.families.compactMap(Typeface.init(family:))
            installed = await Task.detached { Typeface.installed() }.value
        }
        .fileImporter(isPresented: $isPickingFile, allowedContentTypes: [.font], allowsMultipleSelection: true) {
            if case .success(let files) = $0 { add(files) }
        }
        .alert(problem ?? "", isPresented: Binding { problem != nil } set: { if !$0 { problem = nil } }) {
            Button("好") {}
        }
        .sensoryFeedback(.selection, trigger: appearance.typeface)
    }

    @ViewBuilder private func section(_ title: String, _ typefaces: [Typeface]) -> some View {
        let found = typefaces.filter {
            query.isEmpty || $0.name.localizedStandardContains(query) || $0.id.localizedStandardContains(query)
        }
        if !found.isEmpty {
            Section(title) { ForEach(found) { row($0) } }.listRowBackground(theme.popupBg.color)
        }
    }

    private func row(_ typeface: Typeface) -> some View {
        let isChosen = appearance.typeface.id == typeface.id
        return Button { appearance.typeface = typeface } label: {
            HStack {
                Text(typeface.name).font(Font(typeface.font(17))).lineLimit(1)
                Spacer()
                if isChosen {
                    Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(theme.accent.text.color)
                }
            }
            .frame(minHeight: 28)
            .contentShape(.rect)
        }
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }

    private func add(_ files: [URL]) {
        var added: Typeface?
        for file in files {
            do { added = try FontFiles.add(file) } catch { problem = "無法使用「\(file.lastPathComponent)」" }
        }
        own = FontFiles.families.compactMap(Typeface.init(family:))
        if let added { appearance.typeface = added }
    }

    private func remove(_ typeface: Typeface) {
        // Nothing may be drawn with a font that is gone.
        if appearance.typeface.id == typeface.id { appearance.typeface = .builtIn }
        do { try FontFiles.remove(typeface) } catch { problem = "無法刪除" }
        own = FontFiles.families.compactMap(Typeface.init(family:))
    }
}
