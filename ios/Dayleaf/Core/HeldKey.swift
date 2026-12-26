import Foundation

/// A shortcut that is held down is pressed over and over by the system, first after half a second. That
/// would undo what it did, or make one note after the other.
@MainActor
enum HeldKey {
    private static let pause: TimeInterval = 0.6
    private static var last: (key: String, state: Int, time: TimeInterval)?

    /// Does it for the first press only. Where `state` is another one, something happened in between and
    /// the key was pressed anew.
    static func once(_ key: String, state: () -> Int = { 0 }, _ action: () -> Void) {
        let now = ProcessInfo.processInfo.systemUptime
        let isHeld = last.map { $0.key == key && $0.state == state() && now - $0.time < pause } ?? false
        if !isHeld { action() }
        last = (key, state(), now)
    }
}
