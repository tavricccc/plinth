import SwiftUI

/// The open file: a note, a Typst document, or an HTML page.
struct DocumentScreen: View {
    let document: NoteDocument

    var body: some View {
        if document.isPage {
            PageScreen(document: document)
        } else if document.isTypst {
            TypstScreen(document: document)
        } else {
            NoteScreen(document: document)
        }
    }
}

/// An HTML file as a static page, or its source. The page is drawn from its text like a note, so no
/// script, event handler, frame or form in it ever runs, and nothing loads from the web.
struct PageScreen: View {
    let document: NoteDocument

    @Environment(Library.self) private var library
    @Environment(\.theme) private var theme
    @Environment(\.openURL) private var openURL
    @State private var page: ParsedNote?
    @State private var target: Int?
    @State private var showsSource = false
    @State private var isRenaming = false
    @State private var isMoving = false
    @State private var picture: URL?

    var body: some View {
        ZStack {
            if let problem = document.problem {
                EmptyMessage(problem, symbol: "exclamationmark.triangle")
            } else if showsSource {
                SourceView(text: document.editor.text, theme: theme)
                    .ignoresSafeArea(edges: .bottom)
                    .overlay { TopFade() }
                    .transition(.opacity)
            } else if let page {
                ReadingView(
                    note: page, folder: Vault.url(Vault.folder(of: document.path)), target: $target, toggle: { _ in }
                )
                .environment(\.showsLinkCards, false)
                .transition(.opacity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background { theme.frameBg.color.ignoresSafeArea() }
        .navigationTitle(document.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { toolbar }
        .environment(\.openPicture, { picture = $0 })
        .showsPicture($picture)
        .environment(\.openURL, OpenURLAction { follow($0.absoluteString); return .handled })
        .sheet(isPresented: $isMoving) { MoveSheet(items: [document.path]) }
        .alert("重新命名", isPresented: $isRenaming) {
            RenameFields(name: Vault.stem(of: document.path)) { library.rename(document.path, to: $0) }
        }
        .task(id: document.revision) {
            let text = document.editor.text
            page = await Task.detached { DayleafCore.parse(page: text) }.value
        }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .topBarTrailing) {
            if document.isLocal {
                Button("匯入", systemImage: "square.and.arrow.down") { library.addOpenFile() }
            }
            Button(
                showsSource ? "預覽" : "原始碼",
                systemImage: showsSource ? "eye" : "chevron.left.forwardslash.chevron.right"
            ) {
                withAnimation(.quick) { showsSource.toggle() }
            }
            .contentTransition(.symbolEffect(.replace))
            Menu("更多", systemImage: "ellipsis") {
                ShareLink("分享", item: Vault.url(document.path))
                if !document.isLocal {
                    Section {
                        NoteActions(path: document.path, rename: { isRenaming = true }, move: { isMoving = true })
                    }
                }
            }
        }
    }

    /// Pages on the web and mail open in their apps, everything else is a file next to this one.
    private func follow(_ link: String) {
        let scheme = URL(string: link)?.scheme?.lowercased()
        if scheme == NoteLink.scheme {
            library.follow(NoteLink.target(of: link), from: document.path)
        } else if let scheme, ["http", "https", "mailto"].contains(scheme), let url = URL(string: link) {
            openURL(url)
        }
    }
}

/// Text to read and copy, laid out as it scrolls so that long files open at once.
struct SourceView: UIViewRepresentable {
    let text: String
    let theme: Theme

    func makeUIView(context: Context) -> SourceText {
        let view = SourceText()
        view.isEditable = false
        view.alwaysBounceVertical = true
        if #available(iOS 26.0, *) { view.topEdgeEffect.style = .soft }
        view.adjustsFontForContentSizeCategory = true
        view.font = UIFontMetrics(forTextStyle: .footnote).scaledFont(for: .monospacedSystemFont(ofSize: 13, weight: .regular))
        view.accessibilityIdentifier = "source"
        return view
    }

    func updateUIView(_ view: SourceText, context: Context) {
        view.sheet.apply(theme)
        view.textColor = theme.text.ui
        view.tintColor = theme.accent.fill
        if view.text != text { view.text = text }
    }
}

/// Stands on the same sheet as the page that it is the source of.
final class SourceText: UITextView {
    let sheet = Sheet()

    init() {
        super.init(frame: .zero, textContainer: nil)
        backgroundColor = .clear
        textContainer.lineFragmentPadding = 0
        insertSubview(sheet, at: 0)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func layoutSubviews() {
        let width = min(bounds.width - 2 * PageMetrics.margin, PageMetrics.widest)
        let side = (bounds.width - width) / 2
        let inset = UIEdgeInsets(
            top: 4 + PageMetrics.padding, left: side + PageMetrics.padding, bottom: 48, right: side + PageMetrics.padding)
        if width > 0, textContainerInset != inset { textContainerInset = inset }
        super.layoutSubviews()
        sheet.place(in: self, side...(side + max(width, 0)))
    }
}
