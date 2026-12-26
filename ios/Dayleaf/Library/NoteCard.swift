import SwiftUI

/// A note as a small page that shows how it begins, with its name below.
struct NoteCard: View {
    let note: Note
    var isPinned = false
    var zoom: Namespace.ID?
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            page.zoomSource(note.id, in: zoom).paperShadow(theme).alignmentGuide(.cardEnd) { $0[.bottom] }
            if let day = Day.date(of: note.id) {
                // The day of the week is in the name already.
                CardLabel(name: Day.name(of: day), detail: Day.relativeLabel(of: day))
            } else {
                CardLabel(name: note.name, detail: note.modified.listLabel)
            }
        }
        .contentShape(.rect)
    }

    private var page: some View {
        Color.clear
            .aspectRatio(CardMetrics.aspect, contentMode: .fit)
            .overlay { Miniature(lines: note.lines) }
            .flatPaper(theme)
            .overlay(alignment: .topTrailing) {
                if isPinned {
                    Image(systemName: "pin.fill")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(theme.textMuted.color)
                        .frame(width: 24, height: 24)
                        .background(theme.cardBg.color, in: .circle)
                        .padding(7)
                        .transition(.scale.combined(with: .opacity))
                }
            }
    }
}

/// The diary of today, also before anything is written in it.
struct TodayCard: View {
    let note: Note?
    var zoom: Namespace.ID?
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            Color.clear
                .aspectRatio(CardMetrics.aspect, contentMode: .fit)
                .overlay {
                    if let note {
                        Miniature(lines: note.lines)
                    } else {
                        Image(systemName: "square.and.pencil")
                            .font(.system(size: 24, weight: .regular))
                            .foregroundStyle(theme.textDim.color)
                    }
                }
                .flatPaper(theme)
                .zoomSource(Day.path(for: .now), in: zoom)
                .paperShadow(theme)
                .alignmentGuide(.cardEnd) { $0[.bottom] }
            CardLabel(name: Day.name(of: .now), detail: "今天")
        }
        .contentShape(.rect)
    }
}
