import SwiftUI

/// A picture on the whole screen, there at once. The viewer of the system starts empty and fills in
/// late.
private struct PictureViewer: View {
    let url: URL
    @Environment(\.dismiss) private var dismiss
    @State private var showsButtons = true

    var body: some View {
        NavigationStack {
            ZoomingPicture(url: url) {
                withAnimation(.quick) { showsButtons.toggle() }
            } close: {
                dismiss()
            }
            .ignoresSafeArea()
            .background { Color.black.ignoresSafeArea() }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) { Button("關閉", systemImage: "xmark") { dismiss() } }
                ToolbarItemGroup(placement: .bottomBar) {
                    Spacer()
                    ShareLink("分享", item: url)
                }
            }
            .toolbar(showsButtons ? .visible : .hidden, for: .navigationBar, .bottomBar)
            .toolbarBackground(.hidden, for: .navigationBar, .bottomBar)
        }
        .tint(.white)
        .statusBarHidden(!showsButtons)
        .environment(\.colorScheme, .dark)
        .accessibilityAction(.escape) { dismiss() }
    }
}

private struct ZoomingPicture: UIViewRepresentable {
    let url: URL
    let tap: () -> Void
    let close: () -> Void

    func makeUIView(context: Context) -> PictureScroll { PictureScroll(UIImage(contentsOfFile: url.path)) }

    func updateUIView(_ view: PictureScroll, context: Context) { (view.onTap, view.onClose) = (tap, close) }
}

/// Zooms with two fingers or two taps, and closes when it is pulled away.
private final class PictureScroll: UIScrollView, UIScrollViewDelegate {
    var onTap: () -> Void = {}
    var onClose: () -> Void = {}
    private let picture: UIImageView
    private var fitted = CGSize.zero

    init(_ image: UIImage?) {
        picture = UIImageView(image: image)
        super.init(frame: .zero)
        delegate = self
        maximumZoomScale = 5
        alwaysBounceVertical = true
        contentInsetAdjustmentBehavior = .never
        showsVerticalScrollIndicator = false
        showsHorizontalScrollIndicator = false
        picture.isAccessibilityElement = true
        picture.accessibilityLabel = "圖片"
        picture.accessibilityTraits = .image
        picture.accessibilityIdentifier = "picture"
        addSubview(picture)
        let once = UITapGestureRecognizer(target: self, action: #selector(tapped))
        let twice = UITapGestureRecognizer(target: self, action: #selector(tappedTwice))
        twice.numberOfTapsRequired = 2
        once.require(toFail: twice)
        addGestureRecognizer(once)
        addGestureRecognizer(twice)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        if fitted != bounds.size, bounds.width > 0, let size = picture.image?.size, size.width > 0, size.height > 0 {
            fitted = bounds.size
            zoomScale = 1
            let scale = min(bounds.width / size.width, bounds.height / size.height)
            picture.frame = CGRect(x: 0, y: 0, width: size.width * scale, height: size.height * scale)
            contentSize = picture.frame.size
        }
        // In the middle as long as there is room around it.
        picture.center = CGPoint(
            x: max(contentSize.width, bounds.width) / 2, y: max(contentSize.height, bounds.height) / 2)
    }

    func viewForZooming(in scrollView: UIScrollView) -> UIView? { picture }

    func scrollViewDidEndDragging(_ scrollView: UIScrollView, willDecelerate: Bool) {
        if zoomScale <= 1, abs(contentOffset.y) > 70 { onClose() }
    }

    @objc private func tapped() { onTap() }

    @objc private func tappedTwice(_ recognizer: UITapGestureRecognizer) {
        let isAnimated = !UIAccessibility.isReduceMotionEnabled
        guard zoomScale <= 1 else { return setZoomScale(1, animated: isAnimated) }
        let point = recognizer.location(in: picture)
        let size = CGSize(width: bounds.width / 2.5, height: bounds.height / 2.5)
        zoom(to: CGRect(x: point.x - size.width / 2, y: point.y - size.height / 2, width: size.width, height: size.height),
             animated: isAnimated)
    }
}

extension View {
    /// Shows the picture at `url` on the whole screen while there is one.
    func showsPicture(_ url: Binding<URL?>) -> some View {
        fullScreenCover(isPresented: Binding { url.wrappedValue != nil } set: { if !$0 { url.wrappedValue = nil } }) {
            if let url = url.wrappedValue { PictureViewer(url: url) }
        }
    }
}
