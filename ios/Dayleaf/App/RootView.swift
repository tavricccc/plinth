import SwiftUI

struct RootView: View {
    @Environment(Library.self) private var library
    @Environment(SyncService.self) private var sync
    @Environment(Appearance.self) private var appearance
    @Environment(Capture.self) private var capture
    @Environment(Desk.self) private var desk
    @Environment(History.self) private var history
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.scenePhase) private var phase
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// While the app is open, changes from other devices and agents arrive within a minute.
    private static let interval: Duration = .seconds(60)

    private var isWide: Bool { width == .regular && height == .regular }

    private var showsTabs: Bool {
        library.document == nil && !library.isSearching && !library.isChoosing && !capture.isOpen
    }

    var body: some View {
        let theme = appearance.theme(for: colorScheme, typeSize: typeSize)
        @Bindable var library = library
        @Bindable var desk = desk
        // The screens are the same ones in every width, so that nothing is lost when it changes.
        HStack(spacing: 0) {
            if desk.hasSidebar {
                Sidebar().transition(reduceMotion ? .opacity : .move(edge: .leading))
            }
            TabView(selection: $library.tab) {
                ForEach(Library.Tab.allCases, id: \.self) { tab in
                    TabScreens(tab: tab).toolbar(.hidden, for: .tabBar).tag(tab)
                }
            }
            .overlay(alignment: .bottom) { tabs }
        }
        .background { theme.frameBg.color.ignoresSafeArea() }
        .background { JumpKeys(isOn: isWide) }
        .overlay { CapturePanel() }
        .overlay(alignment: .bottom) { NoticeView().padding(.leading, desk.sidebarWidth) }
        .onChange(of: isWide, initial: true) { (desk.isWide, library.stacksNotes) = (isWide, isWide) }
        .onChange(of: library.document?.isTypst == true, initial: true) { desk.hasTypst = $1 }
        .onChange(of: typeSize.isAccessibilitySize, initial: true) { desk.hasLargeText = $1 }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { desk.width = $0 }
        .onChange(of: library.place) { history.arrive() }
        .sheet(item: $desk.sheet) { sheet in
            switch sheet {
            case .settings: SettingsView()
            case .trash: TrashView()
            }
        }
        .environment(\.theme, theme)
        .interfaceFont(16)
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
                TabBar(showsPlaces: !isWide).transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.glide, value: showsTabs)
        .ignoresSafeArea(.keyboard)
    }
}
