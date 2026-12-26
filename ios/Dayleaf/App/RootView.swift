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
        guard !isWide, library.document == nil, !library.isSearching, !library.isChoosing, !capture.isOpen, !capture.isTyping
        else { return false }
        guard let state = library.current?.editor.state else { return true }
        return !state.isEditing && !state.isSelecting && !state.isFinding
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
            .modifier(PaperSheet(isOn: isWide, hasSidebar: desk.hasSidebar))
        }
        .background { (isWide ? theme.frameBg : theme.editorBg).color.ignoresSafeArea() }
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
        .onReceive(NotificationCenter.default.publisher(for: .NSCalendarDayChanged).receive(on: RunLoop.main)) { _ in
            library.followToday()
        }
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
            library.save()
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

/// In a wide window the screens lie on the ground as one sheet of paper, beside the sidebar. On a phone
/// the paper is the whole screen. The ground is laid around the sheet instead of cutting the screens to
/// its shape: the keyboard is not followed by what is inside of a clipped view.
private struct PaperSheet: ViewModifier {
    let isOn: Bool
    let hasSidebar: Bool
    @Environment(\.theme) private var theme
    /// The sheet reaches below the clock and the home indicator.
    @State private var insets = EdgeInsets()

    private static let margin: CGFloat = 10

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: EdgeInsets.self) { $0.safeAreaInsets } action: { insets = $0 }
            .overlay {
                if isOn {
                    let ground = Ground(margin: Self.margin, top: insets.top, bottom: insets.bottom)
                    ZStack {
                        ground.fill(theme.frameBg.color, style: FillStyle(eoFill: true))
                        ground.sheet
                            .shadow(color: .black.opacity(theme.dark ? 0.3 : 0.06), radius: 14, y: 4)
                            .mask { ground.fill(style: FillStyle(eoFill: true)) }
                    }
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
                }
            }
            .padding(.trailing, isOn ? Self.margin : 0)
            .padding(.leading, isOn && !hasSidebar ? Self.margin : 0)
    }
}

/// What is around the sheet, up to the edges of the window.
private struct Ground: Shape {
    let margin: CGFloat
    /// How far the window goes on beyond what is laid out.
    let top: CGFloat
    let bottom: CGFloat

    /// The sheet alone.
    var sheet: some Shape { Paper(ground: self) }

    private struct Paper: Shape {
        let ground: Ground
        nonisolated func path(in rect: CGRect) -> Path { Leaf.sheet.path(in: ground.paper(in: rect)) }
    }

    nonisolated func paper(in rect: CGRect) -> CGRect {
        CGRect(
            x: rect.minX, y: rect.minY - top + margin, width: rect.width,
            height: rect.height + top + bottom - 2 * margin)
    }

    nonisolated func path(in rect: CGRect) -> Path {
        var path = Path(paper(in: rect).insetBy(dx: -margin, dy: -margin))
        path.addPath(Leaf.sheet.path(in: paper(in: rect)))
        return path
    }
}
