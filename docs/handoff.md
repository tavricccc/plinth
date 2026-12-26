# Dayleaf 個人版接手紀錄

2026-12-27 · Windows、iPhone / iPad、網頁、Cloudflare Workers

只寫現在有效的事。以前的決策編號和逐項進度在 Git 歷史（這個檔案在 `c4a95528` 以前的版本）。

## 產品方向

- **平台**：Windows、iPhone / iPad 和網頁版（`cloud/dayleaf-sync-worker/public/`）。macOS 和 Linux 桌面版程式碼已刪除。
- **與上游無關**：不必保持接近。以好用、快、好維護為準。
- **Typst**：Windows、iPhone、iPad 都能編輯。不做協作、線上套件和所見即所得。
- **沒有的功能**：分頁、擴充功能、主題匯入、自訂配色、終端機、命令面板、Vim、SSH 工作空間、AI 來源紀錄。舊設定安靜略過，不動使用者資料夾裡的檔案。
- **外觀**：三端共用一份設計，寫在 `docs/design/README.md`，數值以網頁版的 `css/tokens.css` 為準。自動、淺色、深色，加 11 種強調色，預設葉綠。
- **四個地方**：今天（主頁）、日曆、待辦、筆記，三端順序和行為相同。今天和待辦底下是輸入列，讀得懂「明天」「週三」「1/5」「#標籤」；規則各寫一份：網頁 `js/words.mjs`、Rust `crates/dayleaf-markdown`、iOS `Core/`，改規則要三邊一起改，測試也相同。
- **Windows**：一個窗格一次一篇筆記，保留左右對照。大綱從右邊打開。
- **iPhone**：單篇閱讀與資料夾導覽。
- **iPad**：自己的版面。側欄放四個地方和最近的筆記，其餘是一張紙，大綱在右邊，操作接近電腦版。窄視窗就是 iPhone 版面。只有一個視窗。

## 同步規則

同步單位是整個筆記庫資料夾，三端共用 `crates/dayleaf-config/src/sync/`：`engine.rs` 是一輪的流程，`scan.rs` 讀本機檔案，`round.rs` 決定每個檔案怎麼處理。

- 庫內檔案都同步，不看副檔名。看不懂的檔案也保留。相對路徑、子資料夾、空資料夾、改名、移動、刪除、還原都要一致。
- 傳不上去的檔案略過，列出檔名和原因，不當成刪除，其他檔案照常。單檔上限 50 MB，沒有 R2 時 1.4 MB。
- 單一檔案的問題（被其他程式鎖住、Windows 不接受的名稱、伺服器缺內容、同名的檔案和資料夾）只略過那個檔案，列在 `SyncSummary::blocked`。只有連線或整體狀態的問題才中止整輪。
- 只改檔名大小寫算改名，兩端的內容照常合併。
- 本機資料夾被清空（基線至少兩個檔案，名稱和內容一個都對不上）時從伺服器補回，不當成刪除。伺服器清單變空時反過來重新上傳。
- 一輪中途失敗也會更新基線；送出清單前先寫 `*.pending.json`，回應遺失時用它認出已經送達的內容。少了任何一個，下次編輯就會多出衝突副本。
- 下載的檔案沿用原本的修改時間。大小和修改時間都沒變的檔案不重讀。
- Windows 在庫內有變動後 3 秒同步，視窗沒有焦點也會；有焦點時另外每 60 秒一次。
- 兩端改到同一處：衝突副本也同步，筆記上提示有兩個版本。
- 只留在本機：沒改過的示範筆記、Windows 的本機版本紀錄、手機上還沒同步的版本、憑證、快取、鎖檔、各裝置的偏好。庫外檔案不自動納入。
- 刪除放在 App 內的最近刪除 30 天。永久刪除會一併清掉雲端歷史。
- 圖片存進庫內 `assets`。網路圖片維持原網址，使用者選「存入筆記庫」才存。
- **圖片壓縮**：插入的圖片預設轉成 WebP，品質 84%，設定存在各裝置。規則和編碼共用 `crates/dayleaf-preview/src/shrink.rs`：最多約 1200 萬像素、1.3 MB；解碼由系統做（Windows 用 WIC，iOS 用 ImageIO），才會轉正照片並換成 sRGB。原檔比較小就留原檔；GIF、動畫、SVG 和 ICO 不動。
- **沒人用的圖片**：每次同步成功後由 `crates/dayleaf-config/src/sync/pictures.rs` 清理，兩個 App 共用。只管雲端庫的 `assets`，沒用滿一小時才移到 `.dayleaf/trash/<時間>-picture-…`，不列在最近刪除，30 天後刪掉；筆記又用到時自動放回。最近刪除裡的筆記用到的圖片算有在用。有檔案讀不到就整次不做。
- **待辦頁**：已完成的列在下方「已完成」，可以收合。
- **動畫**：Windows 版只看 App 自己的設定，不管系統的動畫效果。iOS 仍跟隨「減少動態效果」。
- 自訂範本雙向同步。

## 程式碼要點

- **解析**：打字時只重讀受影響的段落。`Markdown::far_ranges` 記下和其他段落互相影響的範圍，碰到才整篇重讀。iPhone 走 `crates/dayleaf-mobile-ffi/src/last.rs`，用同一套。
- **匯出**：HTML 和 iPhone 的 PDF、圖片共用 `crates/dayleaf-preview/src/export/html.rs`，看起來和 App 裡一樣。電腦版的 PDF、圖片是另一套（`export/raster.rs`）。
- **間距**：iPhone 在 `Rhythm` 和 `PageMetrics`，Windows 在 `crates/dayleaf-theme/src/style.rs` 的 SHEET。
- **字型**：Windows 用資源圓體 TW（`release/windows/fonts/`）。iPhone 用 SF Pro Rounded，缺的字由 `ios/Dayleaf/Resources/DayleafHanRounded-*.ttc` 補（`scripts/ios-font.py` 產生）。同一個檔案裡有兩套字型：App 用的不含空白和拉丁字母，Typst 用的叫 `Resource Han Rounded TW`，和 Windows 排出來一樣。
- **Windows 文字平滑**：依系統的 ClearType 設定，紅、綠、藍各算一次邊緣（`text/smoothing.rs`）；縮放 200% 以上、離屏圖片和匯出用灰階。設定在開視窗時讀取。
- **Typst**：排版、去標記摘要、標記按鍵和匯出都在 `crates/dayleaf-typst`，不依賴編輯器和介面，iPhone 用同一套。Windows 每份顯示中的文件一條執行緒（`app/preview/pdf/typst.rs`），頁面沿用 PDF 檢視。堆疊固定 64 MB，因為 `third_party/stacker` 不會加大堆疊（iOS 不必編 C）。Typst 的訊息只有英文。
- **Typst 字型**：和官方 App 相同，放在 `release/windows/fonts/`，中文用資源圓體。沒有附 New Computer Modern 內文字型。
- **iOS 的 Typst**：介面在 `ios/Dayleaf/Typst/`，橋接在 `Bridge/TypstCore.swift` 和 `crates/dayleaf-mobile-ffi/src/typst.rs`（位置在這裡從 UTF-8 換成 UTF-16）。`TypstHost` 每份文件一個引擎，在自己的佇列上只排最新的文字。iPhone 和窄視窗切換原始碼與頁面；iPad 三選一，選擇會記住。並排放不下時先收側邊欄，再收大綱。
- **`.typ` 也是筆記**：`Vault.isNote` 包含它，只適用 Markdown 的功能要用 `Vault.isMarkdown` 擋。從 Markdown 連過去要寫副檔名（`[[報告.typ]]`）。
- **Typst 原始碼的中文字型**：`SourceStyler` 直接指定筆記的中文字型。交給系統找替代字型，長文件每打一個字會慢 3 倍以上。
- **iOS 捲動頂端**：用 `softTopEdge()`，不要用 `.automatic`。
- **計時測試**：`testLongNotesStayFast` 要單獨跑。
- **舊檔案編碼**：只看內容猜，不參考系統語言。試過參考地區，認對的反而變少。

## 網頁版

- 沒有框架，也不用建置，只有編輯器例外：來源是 `web/editor.js`，改完跑 `npm run build:web` 產生 `public/js/editor.js`，兩個檔案一起提交。
- 登入後一次讀進所有筆記的文字，之後只傳改動（`POST /v1/vaults/{vault}/edit`，附上原本的雜湊值，伺服器發現有人先改過就拒絕）。
- 編輯器裡自製的元件（圖片、勾選框）只能改自己外框裡面的內容。換掉外框本身，編輯器會當成打字寫進筆記。
- 字型由 `scripts/web-fonts.py` 切成小塊，瀏覽器只下載用到的字。

## 發佈與後端

- 分支 `feat/cloud-library-home` 備份在 `personal`（`tavricccc/dayleaf`）。絕不推送到 `origin` / DEEIX-AI。
- Worker 名稱為 `dayleaf`，部署在 `https://dayleaf.tavric.qzz.io`。D1 和 R2 維持內部名稱 `plinth-sync`，因為 Cloudflare 無法改名。筆記庫的隱藏資料夾改為 `.dayleaf`（雲端資料未使用舊名稱）。部署用 `npm run deploy`，設定在 `cloudflare.config.ts` 和 `wrangler.config.ts`；測試和本機執行讀 `wrangler.jsonc`。
- 舊的 Worker `plinth-sync` 還開著，用同一個資料庫。所有裝置都換到新網址後可以刪掉。
- 重新打包 Windows 時，先清掉 `bundle/stage/fonts` 的舊檔。
- **上游授權**：dbed7fdd 之後是 GPL。不可移植：384660f8、04b70486、54732b9c、5d4fc0de、9381d149、3e29a07b、5cd73af4、f0aa0571。可移植：1084d693、1618b366、dc542b2f、3aa91bea。

## 接下來

1. 舊的 AI 來源紀錄檔還在使用者的庫裡，要清除須先問。

## 需要使用者親手試

觸控板捲到邊界的回彈、實體中文輸入法、字體選檔視窗、跨裝置同步（`testSyncWithTheWorker` 需要真正的伺服器）、iPhone 和 iPad 實機。
