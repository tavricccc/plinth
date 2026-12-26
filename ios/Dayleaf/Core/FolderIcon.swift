/// The symbols to choose from for a folder. The names are stored.
enum FolderIcon: String, CaseIterable, Identifiable {
    case folder, diary = "book.closed", thoughts = "scribble.variable", book, school = "graduationcap"
    case work = "briefcase", idea = "lightbulb", heart, star, home = "house", travel = "airplane", camera
    case music = "music.note", art = "paintpalette", game = "gamecontroller", food = "fork.knife", shopping = "cart"
    case sport = "dumbbell", nature = "leaf", money = "creditcard"

    var id: String { rawValue }
    var symbol: String { rawValue }

    var name: String {
        switch self {
        case .folder: "資料夾"
        case .diary: "日記"
        case .thoughts: "隨手記"
        case .book: "書"
        case .school: "學校"
        case .work: "工作"
        case .idea: "靈感"
        case .heart: "愛心"
        case .star: "星星"
        case .home: "家"
        case .travel: "旅行"
        case .camera: "相機"
        case .music: "音樂"
        case .art: "畫畫"
        case .game: "遊戲"
        case .food: "食物"
        case .shopping: "購物"
        case .sport: "運動"
        case .nature: "自然"
        case .money: "花費"
        }
    }
}

extension Day.Part {
    var icon: FolderIcon { self == .diary ? .diary : .thoughts }
}
