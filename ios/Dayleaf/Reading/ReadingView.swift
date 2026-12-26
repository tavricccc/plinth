import SwiftUI

/// A finished note with real tables and pictures.
struct ReadingView: View {
    let note: ParsedNote
    let folder: URL
    /// Heading to scroll to.
    @Binding var target: Int?
    /// Stands above the text.
    var header: AnyView?
    /// Stands below it.
    var footer: AnyView?
    var bottomInset = PageMetrics.bottom
    let toggle: (Int) -> Void

    var body: some View {
        ScrollViewReader { scroll in
            PageScroll(bottomInset: bottomInset) {
                header
                BlockList(blocks: note.blocks, anchors: note.headings.map(\.utf16Start))
                    .fixedSize(horizontal: false, vertical: true)
                footer.padding(.top, 20).padding(.horizontal, -10)
            }
            .onChange(of: target) {
                guard let target else { return }
                withAnimation(.glide) { scroll.scrollTo(target, anchor: .top) }
                self.target = nil
            }
        }
        .environment(\.noteFolder, folder)
        .environment(\.toggleTask, toggle)
        .accessibilityIdentifier("reading")
    }
}

private struct SelectsTextKey: EnvironmentKey { static let defaultValue = true }
private struct ShowsLinkCardsKey: EnvironmentKey { static let defaultValue = true }
private struct NoteFolderKey: EnvironmentKey { static let defaultValue = Vault.root }
private struct ToggleTaskKey: EnvironmentKey { static let defaultValue: (Int) -> Void = { _ in } }

private struct OpenPictureKey: EnvironmentKey { static let defaultValue: (URL) -> Void = { _ in } }
private struct KeepPictureKey: EnvironmentKey { static let defaultValue: ((Span) -> Void)? = nil }
private struct RemovePictureKey: EnvironmentKey { static let defaultValue: (Span) -> Void = { _ in } }

extension EnvironmentValues {
    var openPicture: (URL) -> Void {
        get { self[OpenPictureKey.self] }
        set { self[OpenPictureKey.self] = newValue }
    }
    var removePicture: (Span) -> Void {
        get { self[RemovePictureKey.self] }
        set { self[RemovePictureKey.self] = newValue }
    }
    /// Saves a picture on the web in the vault; `nil` where that is not possible.
    var keepPicture: ((Span) -> Void)? {
        get { self[KeepPictureKey.self] }
        set { self[KeepPictureKey.self] = newValue }
    }
}

extension EnvironmentValues {
    /// Holding text selects it, which does not go together with a menu.
    var selectsText: Bool {
        get { self[SelectsTextKey.self] }
        set { self[SelectsTextKey.self] = newValue }
    }
    /// Links on a line of their own stand as cards, which ask the site for its icon.
    var showsLinkCards: Bool {
        get { self[ShowsLinkCardsKey.self] }
        set { self[ShowsLinkCardsKey.self] = newValue }
    }
    var noteFolder: URL {
        get { self[NoteFolderKey.self] }
        set { self[NoteFolderKey.self] = newValue }
    }
    var toggleTask: (Int) -> Void {
        get { self[ToggleTaskKey.self] }
        set { self[ToggleTaskKey.self] = newValue }
    }
}
