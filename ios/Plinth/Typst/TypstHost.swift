import SwiftUI

/// Typesets one document in the background and keeps what came out of it. Only the newest text counts,
/// and pictures of the pages come after everything else.
@MainActor
@Observable
final class TypstHost {
    /// So long after the last letter, what is wrong with a text is said; before that it may be half a word.
    private static let quiet: Duration = .milliseconds(500)

    /// The last good pages.
    private(set) var pages: [TypstPage] = []
    private(set) var messages: [TypstMessage] = []
    /// Something was typeset, whether it went well or not.
    private(set) var isReady = false
    /// The document uses other files, so that it may look different although its text is the same.
    @ObservationIgnored private(set) var usesFiles = false

    @ObservationIgnored let view = PagesView()
    /// There are other messages, or they are at other places. Gives the text that these are places in.
    @ObservationIgnored var onMessages: ([TypstMessage], String) -> Void = { _, _ in }
    /// A tap on a page leads there.
    @ObservationIgnored var onTarget: (TypstTarget) -> Void = { _ in }

    @ObservationIgnored private var engine: TypstEngine
    @ObservationIgnored private let queue = DispatchQueue(label: "typst", qos: .userInitiated)
    @ObservationIgnored private var isWorking = false
    @ObservationIgnored private var lastEdit: ContinuousClock.Instant?
    @ObservationIgnored private var waiting: Task<Void, Never>?

    // What is still to be done.
    @ObservationIgnored private var text: String?
    @ObservationIgnored private var location: (at: Int, always: Bool)?
    @ObservationIgnored private var tap: TypstSpot?
    @ObservationIgnored private var search: (spots: [TypstSpot], found: (Int) -> Void)?

    init(path: String) {
        engine = TypstEngine(path: path)
        view.onTap = { [weak self] spot in
            self?.tap = spot
            self?.work()
        }
        view.onNeed = { [weak self] in self?.work() }
    }

    /// Goes on in another place, which the names of other files start from. The text is to be typeset anew.
    func moved(to path: String) { engine = TypstEngine(path: path) }

    /// Typesets `text`. While it `isBeingWritten`, new messages wait for a pause.
    func typeset(_ text: String, isBeingWritten: Bool = false) {
        self.text = text
        lastEdit = isBeingWritten ? .now : nil
        work()
    }

    /// Brings the page with the text at `location` on screen, unless it is there already or `always` holds.
    func show(_ location: Int, always: Bool = false) {
        self.location = (location, always || self.location?.always == true)
        work()
    }

    /// Finds the text in the middle of what is on screen.
    func locate(_ found: @escaping (Int) -> Void) {
        search = (view.places, found)
        work()
    }

    // MARK: Work

    private func work() {
        guard !isWorking else { return }
        isWorking = true
        Task {
            while let job = next() { await job() }
            isWorking = false
        }
    }

    private func next() -> (() async -> Void)? {
        if let text {
            self.text = nil
            return { [self] in take(await run { $0.typeset(text) }, of: text) }
        }
        if let location {
            self.location = nil
            return { [self] in
                let spot = await run { $0.find(location.at) }
                if let spot { view.show(spot, always: location.always) }
            }
        }
        if let tap {
            self.tap = nil
            return { [self] in if let target = await run({ $0.click(tap) }) { onTarget(target) } }
        }
        if let search {
            self.search = nil
            return { [self] in
                let found = await run { engine in
                    search.spots.lazy.compactMap { spot -> Int? in
                        if case .text(let at)? = engine.click(spot) { at } else { nil }
                    }.first
                }
                if let found { search.found(found) }
            }
        }
        if let part = view.nextPart() {
            return { [self] in
                let image = await run {
                    $0.picture(of: part.page, from: part.rect.origin, scale: part.scale, width: part.width, height: part.height)
                }
                view.take(image, for: part)
            }
        }
        return nil
    }

    private func run<T: Sendable>(_ job: @escaping @Sendable (TypstEngine) -> T) async -> T {
        await withCheckedContinuation { continuation in
            queue.async { [engine] in continuation.resume(returning: job(engine)) }
        }
    }

    private func take(_ result: TypstResult, of text: String) {
        if pages != result.pages { pages = result.pages }
        usesFiles = result.files
        view.show(result.pages)
        take(result.messages, of: text)
        if !isReady { isReady = true }
    }

    /// Those that are known already stay where they are, new ones wait until nobody writes.
    private func take(_ new: [TypstMessage], of text: String) {
        waiting?.cancel()
        let isKnown = { (message: TypstMessage) in self.messages.contains { $0.isSame(as: message) } }
        guard let lastEdit, !new.allSatisfy(isKnown) else { return say(new, of: text) }
        say(new.filter(isKnown), of: text)
        waiting = Task {
            try? await Task.sleep(until: lastEdit + Self.quiet, clock: .continuous)
            if !Task.isCancelled { say(new, of: text) }
        }
    }

    private func say(_ new: [TypstMessage], of text: String) {
        if messages != new { messages = new }
        onMessages(new, text)
    }
}

/// The pages of `host` in SwiftUI.
struct PagesScroll: UIViewRepresentable {
    let host: TypstHost
    let theme: Theme
    /// Hidden pages are not drawn.
    var isShown = true
    /// Height of what floats above the pages.
    var topInset: CGFloat = 0

    func makeUIView(context: Context) -> PagesView { host.view }

    func updateUIView(_ view: PagesView, context: Context) {
        view.apply(theme)
        if view.contentInset.top != topInset { view.contentInset.top = topInset }
        view.isShown = isShown
    }
}

/// An earlier version of a document as its pages, or as its source if there are none.
struct TypstReading: View {
    let text: String
    let path: String

    @Environment(\.theme) private var theme
    @State private var host: TypstHost?

    var body: some View {
        ZStack {
            if let host {
                if host.isReady, host.pages.isEmpty {
                    SourceView(text: text, theme: theme)
                } else {
                    PagesScroll(host: host, theme: theme)
                    if !host.isReady { ProgressView() }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .ignoresSafeArea(edges: .bottom)
        .overlay { TopFade() }
        .task {
            let host = TypstHost(path: path)
            self.host = host
            host.typeset(text)
        }
    }
}
