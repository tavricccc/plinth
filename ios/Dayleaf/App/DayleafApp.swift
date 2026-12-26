import SwiftUI

@main
struct DayleafApp: App {
    @UIApplicationDelegateAdaptor private var delegate: AppDelegate
    @State private var library: Library
    @State private var sync: SyncService
    @State private var appearance: Appearance
    @State private var capture: Capture
    @State private var bars = Bars()
    @State private var desk: Desk
    @State private var history: History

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
                DayleafCore.installStarter()
            }
        }
        let desk = Desk()
        _desk = State(initialValue: desk)
        let appearance = Appearance()
        Self.setTitles()
        let library = Library()
        library.restore()
        _library = State(initialValue: library)
        let history = History(library: library)
        _history = State(initialValue: history)
        _sync = State(initialValue: SyncService(library: library))
        _appearance = State(initialValue: appearance)
        let capture = Capture(library: library)
        _capture = State(initialValue: capture)
        (Entry.library, Entry.capture) = (library, capture)
        Entry.commands = KeyCommands(
            library: library, capture: capture, desk: desk, history: history, appearance: appearance)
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
                .environment(bars)
                .environment(desk)
                .environment(history)
                .preferredColorScheme(appearance.colorScheme)
        }
        .commands {
            KeyCommands(library: library, capture: capture, desk: desk, history: history, appearance: appearance)
        }
    }
}
