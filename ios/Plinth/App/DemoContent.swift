#if DEBUG
import UIKit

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
        for (path, days, text) in notes + days {
            try? Vault.write(Data(text.utf8), to: path)
            let date = Date.now.addingTimeInterval(-days * 86_400)
            try? files.setAttributes([.modificationDate: date], ofItemAtPath: Vault.url(path).path)
        }
        if arguments.contains("--gestures") {
            let text = "# 格式總覽\n\n![月亮](assets/night.png)\n\n第一段\n\n第二段\n\n> [!TIP]\n> 按住一段就能拖曳。\n"
            try? Vault.write(Data(text.utf8), to: "格式總覽.md")
        }
        let picture = UIGraphicsImageRenderer(size: CGSize(width: 600, height: 340)).pngData { context in
            UIColor(red: 0.16, green: 0.24, blue: 0.33, alpha: 1).setFill()
            context.fill(CGRect(x: 0, y: 0, width: 600, height: 340))
            UIColor(red: 0.95, green: 0.82, blue: 0.55, alpha: 1).setFill()
            context.cgContext.fillEllipse(in: CGRect(x: 420, y: 50, width: 90, height: 90))
        }
        try? Vault.write(picture, to: "assets/night.png")
        UserDefaults.standard.set(["讀書計畫.md"], forKey: "pinned")

        // Stands for a file that was opened from the Files app.
        let downloads = URL.temporaryDirectory.appending(path: "下載項目")
        let draft = downloads.appending(path: "採訪逐字稿.md")
        try? files.createDirectory(at: downloads, withIntermediateDirectories: true)
        try? Data("# 採訪逐字稿\n\n問：什麼時候開始寫的？\n".utf8).write(to: draft)
        LocalFile.stored = [LocalFile(draft)]
    }

    /// The diary and the tasks, which depend on what day it is.
    private static var days: [(String, Double, String)] {
        func day(_ offset: Int) -> Date { Day.adding(offset, to: .now) }
        func at(_ offset: Int) -> String { "@" + Day.stamp(of: day(offset)) }
        return [
            (Todo.inbox, 0, """
                - [ ] 還圖書館的書 #生活 \(at(-1))
                - [ ] 交英文作業 #學校 \(at(0))
                - [ ] 專題開會 #專題 \(at(1))
                - [ ] 買禮物 #生活 \(at(3))
                - [ ] 報告初稿 #專題 \(at(40))
                - [x] 訂車票 #生活 \(at(-2))
                - [ ] 整理桌面
                - [ ] 挑封面照片 #專題

                """),
            (Day.path(for: day(0)), 0, """
                今天比較早起，走路去學校。路上的風很冷，但天空很乾淨，難得可以看到遠方的山。

                下午把專題的架構重新想了一次，刪掉兩個章節之後反而清楚很多。

                """),
            (Day.path(for: day(0), .thoughts), 0, """
                09:12 片頭可以用走廊的聲音

                12:40 [Markdown 語法說明](https://www.markdownguide.org/basic-syntax/)

                14:20 問老師圖書館的展示櫃能不能借，最好是靠窗那一個

                """),
            (Day.path(for: day(-1)), 1, "整天在家，晚上煮了番茄麵。\n"),
            (Day.path(for: day(-3)), 3, "放學後去書店，買了一本講字體的書。\n"),
            (Day.path(for: day(-4)), 4, "早上把簡報的順序重排，比較像在講故事。\n"),
        ]
    }

    private static let notes: [(String, Double, String)] = [
        ("格式總覽.md", 0, """
            # 格式總覽

            這是**粗體**、*斜體*、~~刪除線~~、==螢光標記==和 `inline code`，也有[連結](https://example.com)與 [[讀書計畫]]。中文 and English 混排的行高要一致。

            ## 清單

            - 第一層
              - 第二層
            - 比較長的項目，長到會換行，換行之後的第二行要對齊第一行的文字，而不是對齊圓點

            1. 先做這個
            2. 再做那個

            - [x] 買貓砂
            - [ ] 寫完第三章

            > 沒有人是一座孤島。
            > 每個人都是大陸的一部分。

            ![](assets/night.png)

            [Markdown 語法說明](https://www.markdownguide.org/basic-syntax/)

            ```swift
            let cat = "黑貓"
            print(cat)
            ```

            ---

            | 章節 | 字數 | 狀態 |
            | --- | ---: | :---: |
            | 第一章 | 3,200 | 完成 |
            | 第二章 | 1,480 | 修改中 |

            最後一段。
            """),
        ("讀書計畫.md", 3, "# 讀書計畫\n\n- [x] 《過於喧囂的孤獨》\n- [ ] 《看不見的城市》\n- [ ] 《夜行動物》\n"),
        ("小說/第三章 雨夜.md", 1, "# 第三章 雨夜\n\n雨下了整整一個禮拜。街燈把水窪照成一面一面的小鏡子，黑貓踩過去，碎了又合起來。\n\n「你又來了。」老闆頭也沒抬。\n"),
        ("小說/角色設定.md", 12, "# 角色設定\n\n## 老闆\n\n開了三十年的舊書店，記得每一本書放在哪裡。\n\n## 黑貓\n\n只在下雨的晚上出現。\n"),
        ("會議記錄.md", 5, "# 會議記錄\n\n下週四之前把大綱寄出去。\n"),
        ("日記/2026-11-02.md", 48, "今天在河邊走了很久，風很大。\n"),
    ]
}
#endif
