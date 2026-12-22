#if DEBUG
import Foundation

/// Notes for the UI tests, which start the app with `--demo` to get the same vault every time.
enum DemoContent {
    static func installIfRequested() {
        let arguments = ProcessInfo.processInfo.arguments
        guard arguments.contains("--demo") else { return }
        let files = FileManager.default
        for folder in [Vault.root, Vault.support] {
            for name in (try? files.contentsOfDirectory(atPath: folder.path)) ?? [] {
                try? files.removeItem(at: folder.appending(path: name))
            }
        }
        for key in ["listMode", "folder", "folderTints", "folderIcons", "pinned", "theme", "textSize", "typeface", "accent", "draft", "syncServer", "syncedAt", "localFiles"] {
            UserDefaults.standard.removeObject(forKey: key)
        }
        if let i = arguments.firstIndex(of: "--theme"), i + 1 < arguments.count {
            UserDefaults.standard.set(arguments[i + 1], forKey: "theme")
        }
        guard !arguments.contains("--empty") else { return }
        if let i = arguments.firstIndex(of: "--accent"), i + 1 < arguments.count {
            UserDefaults.standard.set(Int(arguments[i + 1]), forKey: "accent")
        }
        if let i = arguments.firstIndex(of: "--typeface"), i + 1 < arguments.count {
            UserDefaults.standard.set(arguments[i + 1], forKey: "typeface")
        }
        PlinthCore.installStarter()
        if arguments.contains("--gestures") {
            let text = "# 格式總覽\n\n![月亮](assets/night.png)\n\n第一段\n\n第二段\n\n> [!TIP]\n> 按住一段就能拖曳。\n"
            try? Vault.write(Data(text.utf8), to: "格式總覽.md")
        }
        if arguments.contains("--properties") {
            let text = """
                ---
                # 來自桌面
                title: 雨夜 # 暫定
                tags:
                  - 小說
                  - 草稿
                done: false
                count: 3
                day: 2026-12-22
                source: {book: 甲, pages: [1, 2]}
                ---

                # 雨夜

                正文。

                """
            try? Vault.write(Data(text.utf8), to: "雨夜.md")
        }
        if arguments.contains("--versions") {
            try? Vault.write(Data("# 會議\n\n改到星期三下午。\n".utf8), to: "會議.md")
            try? Vault.write(Data("# 會議\n\n改到星期五上午。\n".utf8), to: "會議.sync-conflict-1700000000.md")
        }
        // Stands for a file that was opened from the Files app.
        let downloads = URL.temporaryDirectory.appending(path: "下載項目")
        let draft = downloads.appending(path: "採訪逐字稿.md")
        try? files.createDirectory(at: downloads, withIntermediateDirectories: true)
        try? Data("# 採訪逐字稿\n\n問：什麼時候開始寫的？\n".utf8).write(to: draft)
        LocalFile.stored = [LocalFile(draft)]
    }
}
#endif
