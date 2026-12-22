import SwiftUI

struct NoteRow: View {
    let note: Note
    let showsFolder: Bool
    @Environment(\.theme) private var theme
    @Environment(Library.self) private var library

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(note.name)
                .font(.interface(15, bold: true))
                .foregroundStyle(theme.text.color)
                .lineLimit(1)
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(note.modified.listLabel).layoutPriority(1)
                Text(note.excerpt.replacingOccurrences(of: "\n", with: " ")).lineLimit(1)
            }
            .font(.interface(13, style: .footnote))
            .foregroundStyle(theme.textMuted.color)
            if showsFolder, !note.folder.isEmpty {
                HStack(spacing: 5) {
                    Image(systemName: library.icon(of: note.folder).symbol).imageScale(.small)
                        .foregroundStyle(Hue.gray.symbol)
                    Text(note.folder).lineLimit(1)
                }
                .font(.interface(12, style: .caption))
                .foregroundStyle(theme.textMuted.color)
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }
}

/// A folder in the list.
struct FolderLabel: View {
    let name: String
    let symbol: String
    let color: Color
    let count: Int
    @Environment(\.theme) private var theme

    var body: some View {
        HStack(spacing: 14) {
            Image(systemName: symbol).font(.system(size: 17, weight: .medium)).foregroundStyle(color).frame(width: 24)
            Text(name).font(.interface(15, bold: true)).foregroundStyle(theme.text.color).lineLimit(1)
            Spacer()
            Text(count.formatted()).font(.interface(13, style: .footnote)).foregroundStyle(theme.textMuted.color)
            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(theme.textDim.color)
        }
        .frame(minHeight: 34)
    }
}

struct LocalFileRow: View {
    let file: LocalFile
    @Environment(\.theme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(file.name).font(.interface(15, bold: true)).foregroundStyle(theme.text.color)
            Text(file.place).font(.interface(13, style: .footnote)).foregroundStyle(theme.textMuted.color)
        }
        .lineLimit(1)
        .padding(.vertical, 8)
        .accessibilityElement(children: .combine)
    }
}

extension Date {
    /// Time for today, weekday for this week, otherwise the date.
    var listLabel: String {
        let calendar = Calendar.current
        if calendar.isDateInToday(self) { return formatted(date: .omitted, time: .shortened) }
        let days = calendar.dateComponents([.day], from: self, to: .now).day ?? 0
        if days < 7 { return formatted(.dateTime.weekday(.wide)) }
        if calendar.isDate(self, equalTo: .now, toGranularity: .year) {
            return formatted(.dateTime.month(.defaultDigits).day())
        }
        return formatted(.dateTime.year().month(.defaultDigits).day())
    }
}

/// Notes under one heading of the list.
struct NoteGroup: Identifiable {
    var title: String
    var notes: [Note]
    var id: String { title }

    static func groups(of notes: [Note], pinned: Set<String>, now: Date = .now) -> [NoteGroup] {
        var groups: [NoteGroup] = []
        let fixed = notes.filter { pinned.contains($0.id) }
        if !fixed.isEmpty { groups.append(NoteGroup(title: "已釘選", notes: fixed)) }
        for note in notes where !pinned.contains(note.id) {
            let title = title(for: note.modified, now: now)
            if groups.last?.title == title {
                groups[groups.count - 1].notes.append(note)
            } else {
                groups.append(NoteGroup(title: title, notes: [note]))
            }
        }
        return groups
    }

    private static func title(for date: Date, now: Date) -> String {
        let calendar = Calendar.current
        let days = calendar.dateComponents(
            [.day], from: calendar.startOfDay(for: date), to: calendar.startOfDay(for: now)
        ).day ?? 0
        let parts = calendar.dateComponents([.year, .month], from: date)
        return switch days {
        case ...0: "今天"
        case 1: "昨天"
        case ..<7: "過去 7 天"
        case ..<30: "過去 30 天"
        default:
            parts.year == calendar.component(.year, from: now)
                ? "\(parts.month ?? 1) 月" : "\(String(parts.year ?? 0)) 年"
        }
    }
}
