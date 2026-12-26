import SwiftUI

/// The first screen of a tab and those on top of it.
struct TabScreens: View {
    let tab: Library.Tab
    @Environment(Library.self) private var library
    @Namespace private var zoom

    /// A screen and how many are below it. The search and notes from before can come back further up,
    /// and a stack in which the same screen changes its place never comes to rest.
    private struct Step: Hashable {
        let depth: Int
        let route: Library.Route
    }

    private var path: Binding<[Step]> {
        Binding { library.routes(in: tab).enumerated().map { Step(depth: $0.offset, route: $0.element) } } set: { steps in
            guard tab == library.tab else { return }
            library.show(steps.map(\.route))
        }
    }

    var body: some View {
        NavigationStack(path: path) {
            Group {
                switch tab {
                case .home: LibraryView(folder: nil, zoom: zoom)
                case .calendar: CalendarView(zoom: zoom)
                case .tasks: TasksView()
                }
            }
            .leadsToSidebar()
            .navigationDestination(for: Step.self) { step in
                Group {
                    switch step.route {
                    case .folder(let path): LibraryView(folder: path, zoom: zoom).zooms(from: path, in: zoom)
                    case .search: SearchView()
                    case .note(let id):
                        NoteDestination(document: library.document?.id == id ? library.document : nil, zoom: zoom).id(id)
                    }
                }
                .leadsToSidebar()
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
            withAnimation(.quick) { document = next }
        }
    }
}
