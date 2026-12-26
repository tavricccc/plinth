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
        for key in ["listMode", "folder", "folderTints", "folderIcons", "pinned", "theme", "textSize", "typeface", "accent", "draft", "syncServer", "syncedAt", "localFiles", "recentTemplates", "place", "sidebar", "outline", "typst", "line", "lineThoughts", "showsDoneTasks"] {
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
        DayleafCore.installStarter()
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
        if arguments.contains("--typst") {
            let text = """
                #set page(margin: 2.2cm)
                #set par(justify: true)

                = 溪谷散步 <top>

                清晨出發，沿著溪谷往上走。*陽光*照進樹林，空氣裡有 _泥土_ 的味道。詳情見 #link("https://typst.app")[官方網站]。

                #image("assets/night.png", width: 40%)

                == 路程

                全長 $s = v t$，走得慢的人要多一點時間：

                $ t = integral_0^s 1 / v(x) dif x $

                #table(
                  columns: 3,
                  [地點], [公里], [時間],
                  [登山口], [0], [6:30],
                  [瀑布], [2.4], [7:40],
                )

                - 水和雨衣
                - 地圖

                #pagebreak()

                == 回程

                最後一班車 `17:20` 開，回到 #link(<top>)[開頭]。

                """
            try? Vault.write(Data(text.utf8), to: "溪谷散步.typ")
            let chapter = "\n雨下了*整整*一個禮拜，街燈把水窪照成鏡子。" + String(repeating: "她數著 $n + 1$ 盞燈往前走。", count: 30) + "\n"
            let chapters = (1...30).map { "\n= 第 \($0) 章\n" + chapter + chapter }.joined()
            try? Vault.write(Data(chapters.utf8), to: "長篇.typ")
        }
        if arguments.contains("--embeds") {
            let text = "# 首頁\n\n![[會議紀錄]]\n\n![[工作/會議紀錄#結論|星期三的會議]]\n\n![[靈感]]\n\n![[還沒寫的]]\n\n"
                + "![[讀書筆記]]\n\n句子裡的 ![[會議紀錄]] 和 [[會議紀錄]]。\n"
            for (path, text) in [
                "首頁.md": text, "工作/會議紀錄.md": "# 會議紀錄\n\n## 結論\n", "讀書筆記.md": "# 讀書筆記\n",
                "靈感.md": "一\n", "工作/靈感.md": "二\n",
            ] { try? Vault.write(Data(text.utf8), to: path) }
        }
        if arguments.contains("--long") {
            let name = "一個很長很長的筆記名稱，長到一行放不下，只好用刪節號結尾"
            let folder = "一個很長很長的資料夾名稱，長到一行放不下"
            let tasks = """
                - [ ] 這是一件說明很長的事，長到一行寫不完，方塊還是要對齊第一行 #學校 #很長的標籤名稱 @\(Day.stamp(of: Day.adding(3, to: .now)))
                - [ ] 短 @\(Day.stamp(of: Day.adding(-2, to: .now)))
                - [ ] 今天要做的一件說明很長的事，長到一行寫不完，也沒有日期可以看 @\(Day.stamp(of: .now))
                """
            for (path, text) in [
                name + ".md": "# \(name)\n\n內容。\n", folder + "/一則.md": "# 一則\n\n內容。\n", "長待辦.md": tasks + "\n",
            ] { try? Vault.write(Data(text.utf8), to: path) }
        }
        if arguments.contains("--page") {
            let html = """
                <!doctype html><html><head><title>旅行計畫</title><style>body { color: red }</style>
                <script>document.title = "script ran"</script></head>
                <body onload="alert('ran')"><h1>旅行計畫</h1>
                <p>下週出發，<strong>記得帶護照</strong>。看 <a href="行李.html">行李清單</a> 或
                <a href="javascript:alert('ran')">危險連結</a>。</p>
                <table><tr><th>日期</th><th>城市</th></tr><tr><td>5/1</td><td>京都</td></tr>
                <tr><td>5/3</td><td>奈良</td></tr></table>
                <ul><li>機票</li><li>住宿</li></ul><img src="assets/night.png" alt="月亮" onerror="alert('ran')">
                <iframe src="https://example.com">frame</iframe>
                <form action="https://example.com"><button onclick="alert('ran')">送出</button></form>
                <script>document.write("<p>script ran</p>")</script></body></html>
                """
            try? Vault.write(Data(html.utf8), to: "旅行計畫.html")
            try? Vault.write(Data("<title>行李</title><p>牙刷</p>".utf8), to: "行李.html")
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
