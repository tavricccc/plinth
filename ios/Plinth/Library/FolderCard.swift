import SwiftUI

/// A folder with its newest notes sticking out of it. It opens under the finger, and wider when
/// something is held over it. The shape and the motion are those of the desktop app.
struct FolderCard: View {
    let name: String
    let notes: [Note]
    let count: Int
    let color: Hue
    var icon = FolderIcon.folder
    var isOpen = false
    /// Something is about to be dropped into it.
    var isTarget = false
    var path = ""
    var zoom: Namespace.ID?
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            Color.clear
                .aspectRatio(CardMetrics.aspect, contentMode: .fit)
                .overlay { GeometryReader { folder(in: $0.size) } }
                .zoomSource(path, in: zoom)
                .background {
                    FolderSide(isFront: false).fill(color.folder)
                        .shadow(color: shadow, radius: 14, y: 8)
                }
                .contentShape(.contextMenuPreview, .rect(cornerRadius: 18))
            CardLabel(name: name, detail: "\(count) 篇")
        }
        .contentShape(.rect)
    }

    private var shadow: Color {
        color == .gray ? .black.opacity(theme.dark ? 0.4 : 0.1) : color.color.opacity(theme.dark ? 0.22 : 0.32)
    }

    private func folder(in size: CGSize) -> some View {
        let flap: CGFloat = isOpen || isTarget ? 1 : 0
        let mouth: CGFloat = isTarget ? 1 : 0
        return ZStack(alignment: .topLeading) {
            FolderSide(isFront: false)
                .fill(color.folder.gradient)
                .brightness(color == .gray ? -0.13 : -0.1)
            ForEach(Array(notes.prefix(3).enumerated()).reversed(), id: \.element.id) { index, note in
                paper(note, at: index, in: size, flap: flap, mouth: mouth)
            }
            FolderSide(isFront: true, flap: flap, mouth: mouth)
                .fill(color.folder)
                .overlay {
                    FolderSide(isFront: true, flap: flap, mouth: mouth)
                        .fill(LinearGradient(
                            colors: [.white.opacity(0.26), .white.opacity(0)],
                            startPoint: .center, endPoint: .bottom))
                }
                .overlay {
                    FolderSide(isFront: true, flap: flap, mouth: mouth)
                        .stroke(
                            LinearGradient(
                                colors: [.white.opacity(0.65), .white.opacity(0)],
                                startPoint: .center, endPoint: .bottom),
                            lineWidth: 1.2)
                }
                .overlay {
                    if color == .gray {
                        FolderSide(isFront: true, flap: flap, mouth: mouth).stroke(theme.border.color, lineWidth: 0.75)
                    }
                }
                .overlay(alignment: .bottomLeading) {
                    // A folder on a folder would say nothing.
                    if icon != .folder {
                        Image(systemName: icon.symbol)
                            .font(.system(size: size.width * 0.12, weight: .medium))
                            .foregroundStyle(color == .gray ? theme.textMuted.color : .white.opacity(0.92))
                            .padding(size.width * 0.085)
                    }
                }
                .shadow(color: .black.opacity(0.12), radius: 5, y: -2)
                .animation(.interpolatingSpring(stiffness: 260, damping: 21), value: isOpen)
                .animation(.interpolatingSpring(stiffness: 300, damping: 23), value: isTarget)
        }
    }

    /// Where the papers rest, and how far they come out: offset by width and height, and degrees.
    private static let rest: [(CGFloat, CGFloat, Double)] = [(0, 0.16, 0), (0.03, 0.125, 2.5), (-0.035, 0.1, -3)]
    private static let pulled: [(CGFloat, CGFloat, Double)] = [(0, -0.07, 0), (0.03, -0.065, 2), (-0.03, -0.06, -2.5)]
    private static let springs: [(Double, Double)] = [(320, 21), (230, 18), (170, 15.5)]

    private func paper(_ note: Note, at index: Int, in size: CGSize, flap: CGFloat, mouth: CGFloat) -> some View {
        let rest = Self.rest[index]
        let pulled = Self.pulled[index]
        let out = flap + mouth * 0.4
        return Miniature(name: note.name, lines: note.lines)
            .frame(width: size.width * 0.8, height: size.height * 0.64)
            .background(theme.popupBg.color)
            .clipShape(.rect(cornerRadius: 9))
            .overlay { RoundedRectangle(cornerRadius: 9).strokeBorder(theme.border.color, lineWidth: 0.5) }
            .shadow(color: .black.opacity(0.14), radius: 3, y: 1)
            .rotationEffect(.degrees(rest.2 + pulled.2 * out))
            .offset(
                x: size.width * (0.1 + rest.0 + pulled.0 * out),
                y: size.height * (rest.1 + pulled.1 * out))
            .animation(
                .interpolatingSpring(stiffness: Self.springs[index].0, damping: Self.springs[index].1),
                value: out)
    }
}

/// Back or front of a folder: a tab on the left that slopes down to the right.
private struct FolderSide: Shape {
    var isFront: Bool
    /// 0 closed, 1 tilted towards the viewer.
    var flap: CGFloat = 0
    var mouth: CGFloat = 0

    var animatableData: AnimatablePair<CGFloat, CGFloat> {
        get { AnimatablePair(flap, mouth) }
        set { (flap, mouth) = (newValue.first, newValue.second) }
    }

    func path(in rect: CGRect) -> Path {
        let (w, h) = (rect.width, rect.height)
        let radius = min(18, w * 0.12, h * 0.12)
        let unit = min(w / 190, 1)
        let lean = h * (0.03 * flap + 0.045 * mouth)
        let left = isFront ? h * 0.42 + lean : 0
        let right = isFront ? h * 0.47 + lean : h * 0.06
        let inset = isFront ? -3 * flap - 7 * mouth : 0
        let step = w * (isFront ? 0.44 : 0.4)
        let slope: [CGFloat] = isFront ? [-16, 6, 6, 26] : [-22, -6, -2, 14]
        let x = slope.map { step + $0 * unit }

        func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: rect.minX + x, y: rect.minY + y) }
        var path = Path()
        path.move(to: point(inset, left + radius))
        path.addQuadCurve(to: point(inset + radius, left), control: point(inset, left))
        path.addLine(to: point(x[0], left))
        path.addCurve(to: point(x[3], right), control1: point(x[1], left), control2: point(x[2], right))
        path.addLine(to: point(w - inset - radius, right))
        path.addQuadCurve(to: point(w - inset, right + radius), control: point(w - inset, right))
        path.addLine(to: point(w, h - radius))
        path.addQuadCurve(to: point(w - radius, h), control: point(w, h))
        path.addLine(to: point(radius, h))
        path.addQuadCurve(to: point(0, h - radius), control: point(0, h))
        path.closeSubpath()
        return path
    }
}

/// Opens the folder while it is pressed.
struct FolderButtonStyle: ButtonStyle {
    let card: (_ isPressed: Bool) -> FolderCard

    func makeBody(configuration: Configuration) -> some View { card(configuration.isPressed) }
}
