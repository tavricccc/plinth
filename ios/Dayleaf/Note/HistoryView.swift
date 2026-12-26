import SwiftUI

/// Earlier versions of a note, by day.
struct HistoryView: View {
    let document: NoteDocument
    let restore: (String) -> Void

    @Environment(Library.self) private var library
    @Environment(SyncService.self) private var sync
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var phone: [NoteVersion] = []
    @State private var server: [NoteVersion] = []
    @State private var problem: String?
    @State private var isLoading = true

    private var days: [(day: Date, versions: [NoteVersion])] {
        let all = Library.merged(phone: phone, server: server)
        return Dictionary(grouping: all) { Calendar.current.startOfDay(for: $0.date) }
            .sorted { $0.key > $1.key }.map { ($0.key, $0.value) }
    }

    var body: some View {
        let current = document.savedHash
        NavigationStack {
            List {
                if let problem {
                    Section {
                        HStack {
                            Text(problem).foregroundStyle(theme.textMuted.color)
                            Spacer()
                            Button("重試") { Task { await load() } }.fontWeight(.semibold).buttonStyle(.borderless)
                        }
                    }
                    .listRowBackground(theme.popupBg.color)
                }
                ForEach(days, id: \.day) { day, versions in
                    Section(Self.title(of: day)) {
                        ForEach(versions) { version in
                            NavigationLink(value: version) { row(version, isCurrent: version.hash == current) }
                        }
                    }
                    .listRowBackground(theme.popupBg.color)
                    .listRowSeparatorTint(theme.border.color)
                }
            }
            .interfaceFont(15, style: .subheadline)
            .foregroundStyle(theme.text.color)
            .softTopEdge()
            .scrollContentBackground(.hidden)
            .background(theme.frameBg.color.ignoresSafeArea())
            .overlay {
                if days.isEmpty {
                    if isLoading { ProgressView() } else if problem == nil { EmptyMessage("還沒有版本", symbol: "clock") }
                }
            }
            .navigationTitle("版本紀錄")
            .navigationBarTitleDisplayMode(.inline)
            .navigationDestination(for: NoteVersion.self) { version in
                VersionPreview(
                    version: version, path: document.path, isCurrent: version.hash == current, load: { try await data(of: version) }
                ) { text in
                    dismiss()
                    restore(text)
                }
            }
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { DoneButton { dismiss() } }
            }
        }
        .tint(theme.ink)
        .formSized()
        .task { await load() }
    }

    private func row(_ version: NoteVersion, isCurrent: Bool) -> some View {
        HStack {
            Text(version.date.formatted(date: .omitted, time: .shortened))
            Spacer()
            if isCurrent {
                Text("目前版本").foregroundStyle(theme.textMuted.color)
            } else if case .phone = version.source, sync.client != nil {
                Text("只在這支手機").foregroundStyle(theme.textMuted.color)
            }
        }
        .frame(minHeight: 28)
    }

    private static func title(of day: Date) -> String {
        if Calendar.current.isDateInToday(day) { return "今天" }
        if Calendar.current.isDateInYesterday(day) { return "昨天" }
        return Day.title(of: day)
    }

    private func load() async {
        isLoading = true
        defer { isLoading = false }
        phone = library.versionsOnPhone(of: document.path)
        guard let client = sync.client else { return }
        do {
            server = try await client.versions(of: document.path)
            problem = nil
            library.forgetOnPhone(phone, knownTo: server)
        } catch HistoryClient.Failure.unauthorized {
            problem = "金鑰不正確"
        } catch HistoryClient.Failure.unsupported {
            problem = "伺服器需要更新才能讀取雲端的版本"
        } catch {
            guard !Task.isCancelled else { return }
            problem = "連不上伺服器，只列出這支手機上的版本"
        }
    }

    private func data(of version: NoteVersion) async throws -> Data {
        switch version.source {
        case .phone(let url): return try Data(contentsOf: url)
        case .server(let number):
            guard let client = sync.client else { throw HistoryClient.Failure.offline }
            return try await client.text(of: document.path, version: number)
        }
    }
}

/// One earlier version as it reads, and the button that brings it back.
private struct VersionPreview: View {
    let version: NoteVersion
    let path: String
    let isCurrent: Bool
    let load: () async throws -> Data
    let restore: (String) -> Void

    @Environment(\.theme) private var theme
    @State private var text: String?
    @State private var failed = false
    @State private var target: Int?

    var body: some View {
        Group {
            if let text {
                if Vault.isTypst(path) {
                    TypstReading(text: text, path: path)
                } else {
                    ReadingView(note: DayleafCore.parse(text), folder: Vault.url(Vault.folder(of: path)), target: $target) { _ in }
                }
            } else if failed {
                EmptyMessage("無法讀取這個版本", symbol: "doc")
            } else {
                ProgressView()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(theme.frameBg.color.ignoresSafeArea())
        .safeAreaInset(edge: .bottom) {
            if let text, !isCurrent {
                Button { restore(text) } label: {
                    Text("還原這個版本").interfaceFont(15, bold: true, style: .subheadline).foregroundStyle(theme.onInk)
                        .frame(maxWidth: .infinity, minHeight: 34)
                }
                .buttonStyle(.borderedProminent)
                .padding(.horizontal, 20)
                .padding(.vertical, 10)
                .background(theme.frameBg.color)
            }
        }
        .navigationTitle(version.date.formatted(date: .abbreviated, time: .shortened))
        .navigationBarTitleDisplayMode(.inline)
        .task {
            do { text = try TextFormat.decode(await load()).0 } catch { failed = true }
        }
    }
}
