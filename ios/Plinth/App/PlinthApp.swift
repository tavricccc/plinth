import SwiftUI

@main
struct PlinthApp: App {
    @UIApplicationDelegateAdaptor private var delegate: AppDelegate
    @State private var library: Library
    @State private var sync: SyncService
    @State private var appearance: Appearance
    @State private var capture: Capture

    init() {
        #if DEBUG
        DemoContent.installIfRequested()
        #endif
        let defaults = UserDefaults.standard
        if !defaults.bool(forKey: "starterChecked") {
            defaults.set(true, forKey: "starterChecked")
            if defaults.string(forKey: "syncServer") == nil,
               !FileManager.default.fileExists(atPath: Vault.support.path),
               !ProcessInfo.processInfo.arguments.contains("--demo") {
                PlinthCore.installStarter()
            }
        }
        let appearance = Appearance()
        Self.setTitles()
        let library = Library()
        library.restore()
        _library = State(initialValue: library)
        _sync = State(initialValue: SyncService(library: library))
        _appearance = State(initialValue: appearance)
        let capture = Capture(library: library)
        _capture = State(initialValue: capture)
        (Entry.library, Entry.capture) = (library, capture)
    }

    /// The titles of the system are too loud next to the notes.
    private static func setTitles() {
        func font(_ size: CGFloat) -> [NSAttributedString.Key: Any] {
            [.font: UIFontMetrics(forTextStyle: .title2).scaledFont(for: .document(size, bold: true))]
        }
        UINavigationBar.appearance().largeTitleTextAttributes = font(24)
        UINavigationBar.appearance().titleTextAttributes = font(16)
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(library)
                .environment(sync)
                .environment(appearance)
                .environment(capture)
                .preferredColorScheme(appearance.colorScheme)
        }
    }
}

private struct RootView: View {
    @Environment(Library.self) private var library
    @Environment(SyncService.self) private var sync
    @Environment(Appearance.self) private var appearance
    @Environment(Capture.self) private var capture
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.scenePhase) private var phase
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// While the app is open, changes from other devices and agents arrive within a minute.
    private static let interval: Duration = .seconds(60)

    private var showsTabs: Bool {
        (width != .compact || library.document == nil) && !library.isSearching && !library.isChoosing
            && !capture.isOpen
    }

    var body: some View {
        let theme = appearance.theme(for: colorScheme, typeSize: typeSize)
        Group {
            if width == .compact {
                @Bindable var library = library
                TabView(selection: $library.tab) {
                    ForEach(Library.Tab.allCases, id: \.self) { tab in
                        TabScreens(tab: tab, showsNote: true).toolbar(.hidden, for: .tabBar).tag(tab)
                    }
                }
                .overlay(alignment: .bottom) { tabs }
            } else {
                NavigationSplitView {
                    TabScreens(tab: library.tab, showsNote: false).id(library.tab)
                        .overlay(alignment: .bottom) { tabs }
                } detail: {
                    NavigationStack {
                        if let document = library.document {
                            DocumentScreen(document: document).id(ObjectIdentifier(document))
                        } else {
                            theme.frameBg.color.ignoresSafeArea()
                        }
                    }
                }
            }
        }
        .overlay { CapturePanel() }
        .overlay(alignment: .bottom) { NoticeView() }
        .environment(\.theme, theme)
        .font(.interface(16))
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
            library.remember()
            Task { await sync.sync() }
        }
    }

    private var tabs: some View {
        ZStack(alignment: .bottom) {
            if showsTabs {
                TabBar().transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.glide, value: showsTabs)
        .ignoresSafeArea(.keyboard)
    }
}

/// The first screen of a tab and those on top of it.
private struct TabScreens: View {
    let tab: Library.Tab
    /// The open note is on top; otherwise it is shown elsewhere.
    let showsNote: Bool
    @Environment(Library.self) private var library
    @Namespace private var zoom

    private var path: Binding<[Library.Route]> {
        Binding {
            library.routes(in: tab).filter { showsNote || !isNote($0) }
        } set: { routes in
            guard tab == library.tab else { return }
            library.show(showsNote ? routes : routes + library.routes.filter(isNote))
        }
    }

    private func isNote(_ route: Library.Route) -> Bool { if case .note = route { true } else { false } }

    var body: some View {
        NavigationStack(path: path) {
            Group {
                switch tab {
                case .home: LibraryView(folder: nil, zoom: zoom)
                case .calendar: CalendarView(zoom: zoom)
                case .tasks: TasksView()
                }
            }
            .navigationDestination(for: Library.Route.self) { route in
                switch route {
                case .folder(let path): LibraryView(folder: path, zoom: zoom).zooms(from: path, in: zoom)
                case .search: SearchView()
                case .note(let id):
                    NoteDestination(document: library.document?.id == id ? library.document : nil, zoom: zoom).id(id)
                }
            }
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
                DocumentScreen(document: document).id(ObjectIdentifier(document)).transition(.opacity)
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
                .font(.interface(13, style: .footnote))
                .foregroundStyle(theme.onInk)
                .tint(theme.onInk)
                .padding(.horizontal, 20)
                .frame(minHeight: 48)
                .background(theme.ink, in: .capsule)
                .shadow(color: .black.opacity(0.2), radius: 18, y: 8)
                .padding(.horizontal, 24)
                .padding(.bottom, TabBar.height + 4)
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
