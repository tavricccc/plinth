import AppIntents
import UIKit

/// Ways into the app from outside: its icon on the home screen, the Shortcuts app and Siri, and through
/// them the action button and the lock screen.
@MainActor
enum Entry {
    static var library: Library?
    static var capture: Capture?
    static var commands: KeyCommands?

    /// Opens the panel of the "+" button, on top of whatever is on screen.
    static func open(_ mode: Capture.Mode) {
        capture?.close()
        capture?.open(mode)
    }

    /// Opens the diary of today, ready to write, where the calendar is.
    static func writeDiary() {
        capture?.close()
        guard let library else { return }
        if library.tab != .calendar { library.go(to: .calendar) }
        library.writeDiary()
    }
}

// MARK: Holding the icon

final class AppDelegate: UIResponder, UIApplicationDelegate {
    /// The system looks for text only where the caret is; `KeyCommands` does so in any open note.
    override func buildMenu(with builder: any UIMenuBuilder) {
        super.buildMenu(with: builder)
        if builder.system == .main { builder.remove(menu: .find) }
    }

    func application(
        _ application: UIApplication, configurationForConnecting session: UISceneSession,
        options: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        if let item = options.shortcutItem { SceneDelegate.open(item) }
        let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
        configuration.delegateClass = SceneDelegate.self
        return configuration
    }
}

final class SceneDelegate: NSObject, UIWindowSceneDelegate {
    func windowScene(
        _ windowScene: UIWindowScene, performActionFor item: UIApplicationShortcutItem
    ) async -> Bool {
        Self.open(item)
    }

    /// The types of the items in `Info.plist` are the modes of the panel, and the diary.
    @discardableResult
    static func open(_ item: UIApplicationShortcutItem) -> Bool {
        if item.type == "diary" {
            Entry.writeDiary()
            return true
        }
        guard let mode = Capture.Mode(rawValue: item.type) else { return false }
        Entry.open(mode)
        return true
    }
}

// MARK: Shortcuts

struct CaptureFailure: Error, CustomLocalizedStringResourceConvertible {
    var localizedStringResource: LocalizedStringResource { "沒有存到，請打開 Dayleaf 再試一次" }
}

struct AddThoughtIntent: AppIntent {
    static let title: LocalizedStringResource = "隨手記"
    static let description = IntentDescription("把一段話加到今天的隨手記，不用打開 App。")

    @Parameter(title: "內容", inputOptions: .init(multiline: true), requestValueDialog: "要記什麼？")
    var text: String

    static var parameterSummary: some ParameterSummary { Summary("把 \(\.$text) 記到今天") }

    @MainActor
    func perform() async throws -> some IntentResult & ProvidesDialog {
        guard Entry.library?.jot(text.trimmingCharacters(in: .whitespacesAndNewlines)) != nil else { throw CaptureFailure() }
        return .result(dialog: "已加到隨手記")
    }
}

struct AddTaskIntent: AppIntent {
    static let title: LocalizedStringResource = "新增待辦"
    static let description = IntentDescription("加一件待辦，不用打開 App。")

    @Parameter(title: "內容", requestValueDialog: "要做什麼？")
    var text: String

    @Parameter(title: "日期", kind: .date)
    var day: Date?

    static var parameterSummary: some ParameterSummary { Summary("新增待辦 \(\.$text)") { \.$day } }

    @MainActor
    func perform() async throws -> some IntentResult & ProvidesDialog {
        guard Entry.library?.addTasks(text, day: day) != nil else { throw CaptureFailure() }
        return .result(dialog: "已加到待辦")
    }
}

struct OpenCaptureIntent: AppIntent {
    static let title: LocalizedStringResource = "開始寫"
    static let description = IntentDescription("打開 Dayleaf，直接開始打字。")
    static let openAppWhenRun = true

    @MainActor
    func perform() async throws -> some IntentResult {
        Entry.open(.day)
        return .result()
    }
}

struct WriteDiaryIntent: AppIntent {
    static let title: LocalizedStringResource = "寫日記"
    static let description = IntentDescription("打開今天的日記，直接開始寫。")
    static let openAppWhenRun = true

    @MainActor
    func perform() async throws -> some IntentResult {
        Entry.writeDiary()
        return .result()
    }
}

struct DayleafShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: AddThoughtIntent(), phrases: ["用 \(.applicationName) 記一下", "記到 \(.applicationName)"],
            shortTitle: "隨手記", systemImageName: "scribble.variable")
        AppShortcut(
            intent: AddTaskIntent(), phrases: ["用 \(.applicationName) 新增待辦", "加到 \(.applicationName) 待辦"],
            shortTitle: "新增待辦", systemImageName: "checkmark.circle")
        AppShortcut(
            intent: WriteDiaryIntent(), phrases: ["用 \(.applicationName) 寫日記"],
            shortTitle: "寫日記", systemImageName: "book.closed")
        AppShortcut(
            intent: OpenCaptureIntent(), phrases: ["用 \(.applicationName) 開始寫"],
            shortTitle: "開始寫", systemImageName: "square.and.pencil")
    }
}
