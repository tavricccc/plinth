import Foundation

/// The places that were on screen, to go back and forward between them.
@MainActor
@Observable
final class History {
    private static let limit = 12
    private(set) var behind: [Library.Place] = []
    private(set) var ahead: [Library.Place] = []
    @ObservationIgnored private var current: Library.Place
    @ObservationIgnored private let library: Library

    init(library: Library) {
        self.library = library
        current = library.place
    }

    /// Takes note of where the user went. Going back by other means than `back` counts as such.
    func arrive() {
        let place = library.place
        guard place != current else { return }
        if place == behind.last {
            behind.removeLast()
            ahead.append(current)
        } else {
            behind = (behind + [current]).suffix(Self.limit)
            ahead = []
        }
        current = place
    }

    func back() { travel(from: \.behind, to: \.ahead) }
    func forward() { travel(from: \.ahead, to: \.behind) }

    private func travel(
        from: ReferenceWritableKeyPath<History, [Library.Place]>, to: ReferenceWritableKeyPath<History, [Library.Place]>
    ) {
        arrive()
        guard library.close() else { return }
        let start = current
        // A note that is gone is passed over.
        while let place = self[keyPath: from].popLast() {
            guard library.show(place) else { continue }
            self[keyPath: to].append(start)
            break
        }
        // Closing alone already led somewhere else.
        current = library.place
    }
}
