import SwiftUI

@main
struct PlinthApp: App {
    @State private var library: Library
    @State private var sync: SyncService
    @State private var appearance: Appearance

    init() {
        #if DEBUG
        DemoContent.installIfRequested()
        #endif
        let library = Library()
        _library = State(initialValue: library)
        _sync = State(initialValue: SyncService(library: library))
        _appearance = State(initialValue: Appearance())
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(library)
                .environment(sync)
                .environment(appearance)
                .preferredColorScheme(appearance.colorScheme)
        }
    }
}

private struct RootView: View {
    @Environment(Library.self) private var library
    @Environment(SyncService.self) private var sync
    @Environment(Appearance.self) private var appearance
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.scenePhase) private var phase

    @Environment(\.horizontalSizeClass) private var width
    @Namespace private var zoom

    /// While the app is open, changes from other devices and agents arrive within a minute.
    private static let interval: Duration = .seconds(60)

    /// The screens on a phone, or those of the sidebar.
    private func path(withNote: Bool) -> Binding<[Library.Route]> {
        Binding {
            withNote ? library.routes : library.routes.filter { if case .note = $0 { false } else { true } }
        } set: { routes in
            if withNote {
                library.show(routes)
            } else {
                library.show(routes + (library.document.map { [Library.Route.note($0.id)] } ?? []))
            }
        }
    }

    private func screen(for route: Library.Route) -> some View {
        Group {
            switch route {
            case .folder(let path):
                LibraryView(folder: path, zoom: zoom).zooms(from: path, in: zoom)
            case .tasks:
                TasksView().zooms(from: TasksView.zoomID, in: zoom)
            case .note(let id):
                NoteDestination(document: library.document?.id == id ? library.document : nil, zoom: zoom).id(id)
            }
        }
    }

    var body: some View {
        let theme = appearance.theme(for: colorScheme)
        Group {
            if width == .compact {
                NavigationStack(path: path(withNote: true)) {
                    LibraryView(folder: nil, zoom: zoom)
                        .navigationDestination(for: Library.Route.self) { screen(for: $0) }
                }
            } else {
                NavigationSplitView {
                    NavigationStack(path: path(withNote: false)) {
                        LibraryView(folder: nil, zoom: zoom)
                            .navigationDestination(for: Library.Route.self) { screen(for: $0) }
                    }
                } detail: {
                    NavigationStack {
                        if let document = library.document {
                            NoteScreen(document: document).id(ObjectIdentifier(document))
                        } else {
                            theme.frameBg.color.ignoresSafeArea()
                        }
                    }
                }
            }
        }
        .overlay(alignment: .bottom) { NoticeView() }
        .environment(\.theme, theme)
        .tint(theme.ink)
        .onOpenURL { library.open(file: $0) }
        .task(id: phase) {
            guard phase == .active else { return }
            await library.reload()
            while !Task.isCancelled {
                await sync.sync()
                try? await Task.sleep(for: Self.interval)
            }
        }
        .onChange(of: phase) {
            guard phase == .background else { return }
            library.document?.save()
            Task { await sync.sync() }
        }
    }
}

/// Keeps showing its note while the screen slides away after the note was closed.
private struct NoteDestination: View {
    @State private var document: NoteDocument?
    /// Card that the screen grows out of; a new note has none.
    @State private var source: String?
    @Environment(Library.self) private var library
    private let zoom: Namespace.ID

    init(document: NoteDocument?, zoom: Namespace.ID) {
        _document = State(initialValue: document)
        let path = document.flatMap { $0.editor.wantsFocus || $0.isLocal ? nil : $0.path }
        _source = State(initialValue: path)
        self.zoom = zoom
    }

    var body: some View {
        ZStack {
            if let document {
                NoteScreen(document: document).id(ObjectIdentifier(document)).transition(.opacity)
            }
        }
        .zooms(from: source, in: zoom)
        // Another day of the diary shows up in the same place.
        .onChange(of: library.document.map { ObjectIdentifier($0) }) {
            guard let next = library.document, next.id == document?.id else { return }
            withAnimation(.easeInOut(duration: 0.2)) { document = next }
        }
    }
}

/// A message at the bottom that goes away by itself.
private struct NoticeView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            if let notice = library.notice {
                HStack(spacing: 16) {
                    Text(notice.text).lineLimit(2)
                    if let undo = notice.undo {
                        Button("復原") {
                            library.notice = nil
                            undo()
                        }
                        .fontWeight(.semibold)
                        .frame(minHeight: 44)
                    }
                }
                .font(.subheadline)
                .foregroundStyle(theme.onInk)
                .tint(theme.onInk)
                .padding(.horizontal, 20)
                .frame(minHeight: 48)
                .background(theme.ink, in: .capsule)
                .shadow(color: .black.opacity(0.2), radius: 18, y: 8)
                .padding(.horizontal, 24)
                .padding(.bottom, 72)
                .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                .task(id: notice.id) {
                    AccessibilityNotification.Announcement(notice.text).post()
                    try? await Task.sleep(for: .seconds(5))
                    if !Task.isCancelled { library.notice = nil }
                }
            }
        }
        .animation(.snappy(duration: 0.22), value: library.notice?.id)
    }
}
