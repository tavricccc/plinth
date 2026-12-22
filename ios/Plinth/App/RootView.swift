import SwiftUI

struct RootView: View {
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
