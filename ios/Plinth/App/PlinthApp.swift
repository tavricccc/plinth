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

    @ViewBuilder private var detail: some View {
        if let document = library.document {
            NoteScreen(document: document).id(ObjectIdentifier(document))
        } else {
            Color.clear
        }
    }

    /// While the app is open, changes from other devices and agents arrive within a minute.
    private static let interval: Duration = .seconds(60)

    var body: some View {
        let theme = appearance.theme(for: colorScheme)
        Group {
            if width == .compact {
                NavigationStack {
                    LibraryView()
                        .navigationDestination(isPresented: Binding {
                            library.document != nil
                        } set: { shown in
                            if !shown { library.close() }
                        }) { detail }
                }
            } else {
                NavigationSplitView {
                    LibraryView()
                } detail: {
                    NavigationStack { detail }
                }
            }
        }
        .overlay(alignment: .bottom) { NoticeView() }
        .environment(\.theme, theme)
        .tint(theme.accent.color)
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

/// A message at the bottom that goes away by itself.
private struct NoticeView: View {
    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            if let notice = library.notice {
                HStack(spacing: 16) {
                    Text(notice.text).lineLimit(2).foregroundStyle(theme.text.color)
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
                .padding(.horizontal, 18)
                .frame(minHeight: 48)
                .background(theme.popupBg.color, in: .rect(cornerRadius: 16))
                .overlay { RoundedRectangle(cornerRadius: 16).strokeBorder(theme.border.color) }
                .shadow(color: .black.opacity(0.12), radius: 16, y: 6)
                .padding(.horizontal, 20)
                .padding(.bottom, 64)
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
