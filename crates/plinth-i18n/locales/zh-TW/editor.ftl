## 編輯區的佔位頁和歡迎頁。

editor-preview-failed = 無法顯示預覽：{ $reason }
editor-show-source = 顯示原始碼
editor-no-comment = { $language } 沒有註解寫法
editor-reading = 正在讀取「{ $name }」…
editor-reading-progress = 正在讀取「{ $name }」… { $percent }%
editor-reading-failed = 無法讀取「{ $name }」
editor-open-in-browser = 在瀏覽器中檢視
editor-open-anyway = 以文字開啟
editor-open-with-default-app = 用預設應用程式開啟
editor-retry = 重試
editor-welcome-open = 開啟檔案或資料夾
editor-welcome-open-file = 開啟檔案
editor-welcome-open-folder = 開啟資料夾
editor-welcome-new-file = 新增筆記
editor-welcome-go-to-file = 前往檔案
editor-welcome-find-in-files = 在檔案中尋找
editor-welcome-toggle-sidebar = 顯示或隱藏側邊欄
editor-welcome-settings = 設定
editor-line-truncated = … 此行過長，僅顯示前 { $count } 個字元
editor-line-show-whole = 顯示整行

## 尋找、取代和多游標。

editor-no-other-match = 無其他符合項目
editor-no-match = 無符合項目
editor-too-many-matches = 符合項目過多，僅選取前 { $count } 處
editor-too-many-cursors = 游標過多，僅保留 { $count } 個
editor-find-large-filter = 檔案過大，無法只顯示符合的行
editor-replace-none = 無可取代的符合項目
editor-replaced = 已取代 { $count } 處
editor-find-large-multiline = 大檔案不支援跨行尋找
editor-replace-all-pending = 尋找尚未完成，請稍後再全部取代
editor-replace-all-too-many = 符合項目超過 10000 處，無法全部取代
editor-replace-all-gave-up = 正規表示式在部分行上回溯過多，尋找結果不完整，無法全部取代
editor-replace-too-long = 符合的文字過長，無法取代
editor-large-no-multi-cursor = 檔案過大，不支援多游標尋找

## 換行與摺疊。

editor-word-wrap-on-large = 檔案過大，無法自動換行
editor-word-wrap-on-pending = 已開啟自動換行（大檔案模式）
editor-word-wrap-on-table = 依欄對齊的表格不支援自動換行
editor-word-wrap-on = 已開啟自動換行
editor-word-wrap-off = 已關閉自動換行
editor-cjk-spacing-formatted = 已整理中英文與數字間空格
editor-cjk-spacing-clean = 目前中英文空格已符合規範
spell-check-clean = 未發現拼字問題
spell-check-found = 發現 { $count } 處拼字問題
editor-fold-large = 檔案過大，無法摺疊
editor-large-whole-file = 檔案過大，無法對整個檔案執行此操作

## 書籤、符號、定義和用法。

editor-bookmark-added = 已新增書籤
editor-bookmark-removed = 已移除書籤
editor-bookmark-none = 此檔案中暫無書籤
editor-bookmark-cleared = 已清除 { $count } 個書籤
editor-no-open-file = 未開啟檔案
editor-symbol-function = 函式
editor-symbol-method = 方法
editor-symbol-type = 型別
editor-symbol-module = 模組
editor-symbol-variable = 變數
editor-symbol-heading = 標題
editor-symbol-section = 小節
editor-places-bookmarks-count = { $count } 個書籤
editor-places-no-match = 無符合的位置
editor-places-bookmarks = 書籤

## 差異檢視。

editor-diff-identical = 無差異
editor-diff-unchanged-lines = { $count } 行未變更
editor-diff-empty-file = 空檔案

## 編碼。

editor-encoding-gb18030 = 簡體中文 (GB18030)
editor-encoding-gbk = 簡體中文 (GBK)
editor-encoding-big5 = 繁體中文 (Big5)
editor-encoding-shift-jis = 日文 (Shift JIS)
editor-encoding-euc-jp = 日文 (EUC-JP)
editor-encoding-euc-kr = 韓文 (EUC-KR)
editor-encoding-windows-1252 = 西歐 (Windows 1252)
editor-encoding-mac-roman = 西歐 (Mac Roman)
editor-encoding-windows-1250 = 中歐 (Windows 1250)
editor-encoding-windows-1251 = 西里爾文 (Windows 1251)
editor-encoding-koi8-r = 西里爾文 (KOI8-R)
editor-encoding-windows-1253 = 希臘文 (Windows 1253)
editor-encoding-windows-1254 = 土耳其文 (Windows 1254)
editor-encoding-windows-1255 = 希伯來文 (Windows 1255)
editor-encoding-windows-1256 = 阿拉伯文 (Windows 1256)
editor-encoding-windows-1257 = 波羅的海文 (Windows 1257)
editor-encoding-windows-1258 = 越南文 (Windows 1258)
editor-encoding-windows-874 = 泰文 (Windows 874)
editor-encoding-lossy = 非 UTF-8
editor-encoding-binary = 二進位
editor-encoding-unencodable = 「{ $char }」無法以 { $encoding } 編碼儲存，請使用「以指定編碼儲存」另存為 UTF-8

## 讀寫檔案。

editor-file-no-path = 檔案尚無路徑
editor-original-changed = 磁碟上的檔案在開啟後已被其他程式修改
editor-large-identity = 檔案有多個硬連結或屬於其他使用者，儲存大檔案需取代原檔案，會中斷連結或改變擁有者
editor-large-handed-save = 大檔案不能以管理員身分儲存
editor-moved-while-saving = 檔案在儲存期間被移走
editor-large-cannot-compare = 檔案過大，無法比較
editor-large-utf8-only = 檔案過大，只能依 UTF-8 開啟
editor-file-read-only = 檔案為唯讀
editor-temp-file-failed = 無法建立暫存檔
editor-large-original-truncated = 原檔案讀取失敗或已被截斷，內容不完整
editor-paste-cannot-copy = 無法複製此項
editor-paste-into-itself = 無法複製到其自身內部
editor-open-binary = 此檔案為二進位檔案，無法開啟
editor-open-too-large = 檔案過大（{ $size } MB），超過 { $limit } GB 的上限
editor-unreadable-not-found = 檔案不存在
editor-unreadable-permission = 無讀取權限
editor-unreadable-failed = 讀取失敗（{ $error }）
editor-unsupported-image = 圖片
editor-unsupported-workbook = 活頁簿
editor-unsupported-docx = Word 文件
editor-unsupported-docxml = DocxXML 文件
editor-unsupported-epub = EPUB 電子書
editor-unsupported-pdf = PDF 文件
editor-unsupported-binary = 二進位檔案或不支援的文字編碼（{ $size }），無法顯示預覽
editor-unsupported-too-large = 檔案過大（{ $size } GB，上限 { $limit } GB），無法顯示預覽
editor-unsupported-unreadable = { $reason }，無法顯示預覽
editor-size-bytes = { $count } 位元組

## 外部程式。

editor-process-timeout = 逾時
editor-process-too-large = 輸出過多
editor-process-cancelled = 已取消

## 唯讀和不能編輯的原因。

editor-readonly-pending = 檔案尚未讀取
editor-readonly-unsupported = 檔案無法預覽，無法編輯
editor-readonly-previewing = 正在預覽，切換到原始碼後才能編輯
editor-readonly-tab = 此分頁為唯讀
editor-readonly-all = 所有檔案已設為唯讀
editor-readonly-locked = 檔案已設為唯讀
editor-readonly-binary = 二進位檔案，已以唯讀方式開啟
editor-readonly-long-lines = 檔案中有超過 16 MB 的行，已以唯讀方式開啟
editor-readonly-not-utf8 = 檔案不是 UTF-8 編碼，已以唯讀方式開啟
editor-selection-too-large-to-edit = 選取範圍超過 16 MB，無法編輯

## 複製和貼上。

editor-selection-copied = 已複製所選內容
editor-selection-too-large-to-copy = 選取範圍超過 { $size } MB，無法複製
editor-paste-copied-item = 已複製「{ $name }」
editor-paste-copied-items = 已複製 { $count } 項
editor-paste-cut-item = 已剪下「{ $name }」
editor-paste-cut-items = 已剪下 { $count } 項
editor-paste-copy-failed = 無法複製「{ $name }」：{ $error }
editor-paste-failed = 無法貼上「{ $name }」：{ $error }
editor-paste-image-save-first = 請先儲存此檔案，圖片將儲存到其所在的資料夾中
editor-paste-image-markdown-only = 圖片只能貼上到 Markdown 檔案或檔案樹中
editor-paste-image-save-failed = 無法儲存圖片：{ $error }
editor-paste-clipboard-empty = 剪貼簿為空
editor-paste-clipboard-unavailable = 無法寫入系統剪貼簿
editor-paste-copy-name = { $stem } 副本{ $ext }
editor-paste-copy-name-numbered = { $stem } 副本 { $number }{ $ext }

## 磁碟衝突與差異導覽。

editor-read-file-failed = 無法讀取「{ $name }」：{ $error }
editor-disk-conflict-compare = 比較
editor-disk-conflict-take-disk = 使用磁碟版本
editor-disk-conflict-keep-mine = 保留目前修改
editor-disk-conflict-keep-both = 保留兩份
editor-disk-conflict-kept-mine = 已保留目前修改，下次儲存時將覆蓋磁碟上的版本
editor-disk-conflict-kept-both = 已將目前修改另存為「{ $name }」，並重新載入磁碟版本
editor-disk-conflict-keep-both-failed = 無法儲存衝突副本：{ $error }
editor-disk-conflict-side-disk = 磁碟上的版本
editor-disk-conflict-side-unsaved = 未儲存的修改
editor-disk-conflict-identical = 「{ $name }」與磁碟上的版本內容相同，衝突已解除
editor-disk-conflict-compare-title = 比較：{ $name }
editor-disk-conflict-took-disk-key = 「{ $name }」已改用磁碟上的版本，按 { $key } 可復原未儲存的修改
editor-disk-conflict-took-disk = 「{ $name }」已改用磁碟上的版本，復原可恢復未儲存的修改
editor-disk-conflict-reloaded = 已重新載入「{ $name }」，未儲存的修改已放棄
editor-disk-conflict-overwrite = 覆蓋
editor-disk-conflict-modified = 「{ $name }」已被其他程式修改
editor-disk-conflict-modified-detail = 儲存將以本視窗中的內容覆蓋磁碟上的版本，建議先比較兩者的差異。
editor-disk-conflict-choose-first = 「{ $name }」已被其他程式修改，請先在右上角的衝突提示中選擇要保留的版本
editor-disk-conflict-auto-merged = 已自動三方合併 { $names } 中的無衝突磁碟變更
editor-diff-no-next = 已是最後一處變更
editor-diff-no-previous = 已是第一處變更
editor-diff-identical-sides = 兩側內容相同
editor-attribution-shown = 已顯示 AI 歸屬標記
editor-attribution-hidden = 已隱藏目前文件的 AI 歸屬標記
editor-attribution-marked-ai = 已標記為 AI 內容（手動修改部分將自動轉為人類撰寫）
editor-attribution-marked-edits = 已依詞對比並標記 AI 改寫部分
editor-attribution-marked-human = 已將所選範圍恢復為人類撰寫
editor-attribution-needs-selection = 請先選取文字或剛貼上一段文字
editor-attribution-paste-hint = 偵測到可能來自 { $origin } 的貼上內容，可在指令面板或右鍵「AI 歸屬」中標記
editor-new-tab-new-note = 新增筆記
editor-new-tab-open-file = 開啟檔案
editor-new-tab-quick-open = 快速開啟
editor-new-tab-library = 瀏覽主頁
