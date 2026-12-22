import SwiftUI

/// What stands around the screens: the sidebar and the outline of a wide window, the sheets that are
/// opened from anywhere, and what the shortcuts of a keyboard ask of the open note.
@MainActor
@Observable
final class Desk {
    enum Sheet: Identifiable {
        case settings, trash
        var id: Self { self }
    }

    enum NoteAction { case find, replace }

    /// The window has room for more than one thing. All else in here is about such a window.
    var isWide = false
    var showsSidebar = UserDefaults.standard.object(forKey: "sidebar") as? Bool ?? true {
        didSet { UserDefaults.standard.set(showsSidebar, forKey: "sidebar") }
    }
    var showsOutline = UserDefaults.standard.bool(forKey: "outline") {
        didSet { UserDefaults.standard.set(showsOutline, forKey: "outline") }
    }
    var sheet: Sheet?
    /// Waits for the open note to do it.
    var noteAction: NoteAction?

    /// Width of the window.
    var width: CGFloat = 0
    /// The size of the text that is meant for those who see badly.
    var hasLargeText = false

    /// A page narrower than this is no pleasure to write on.
    private static let narrowest: CGFloat = 420

    var hasSidebar: Bool { isWide && showsSidebar }
    var sidebarWidth: CGFloat { hasSidebar ? sidebar : 0 }
    var sidebar: CGFloat { hasLargeText ? 340 : 264 }
    var outline: CGFloat { hasLargeText ? 340 : 280 }

    /// The sidebar goes first where there is no room for both.
    var hasOutline: Bool { isWide && showsOutline && width - sidebarWidth - outline >= Self.narrowest }

    func toggleSidebar() { withAnimation(.glide) { showsSidebar.toggle() } }

    func toggleOutline() {
        withAnimation(.glide) {
            guard !hasOutline else { return showsOutline = false }
            showsOutline = true
            if !hasOutline { showsSidebar = false }
        }
    }
}

extension View {
    /// As large as what is in it needs, where a sheet would take most of a big screen.
    @ViewBuilder func formSized() -> some View {
        if #available(iOS 18.0, *) { presentationSizing(.form) } else { self }
    }
}
