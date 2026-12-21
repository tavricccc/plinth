## 多個領域共用的文案：通用按鈕和選項。

common-cancel = 取消
common-dont-ask = 不再詢問
common-open = 開啟
common-save = 儲存
common-save-as-label = 儲存為：
common-list-separator = 、
common-reveal-in-finder = 在 Finder 中顯示
common-reveal-in-folder = { $platform ->
    [windows] 在檔案總管中顯示
   *[other] 在資料夾中顯示
}
common-key-enter = { $platform ->
    [macos] ↩
   *[other] Enter
}
common-close = 關閉
common-close-dialog-first = 請先關閉目前的對話框

## 移到垃圾桶

common-trash = { $platform ->
    [macos] 垃圾桶
   *[other] 資源回收筒
}
common-trash-confirm-folder = 要將資料夾「{ $name }」及其內容移到{ common-trash }嗎？
common-trash-confirm-item = 要將「{ $name }」移到{ common-trash }嗎？
common-trash-confirm-items = 要將這 { $count } 項移到{ common-trash }嗎？
common-trash-confirm-detail = 可從{ common-trash }還原。
common-trash-move = 移到{ common-trash }
common-trash-workspace-confirm-folder = 要將資料夾「{ $name }」及其內容移到工作區 .trash/ 嗎？
common-trash-workspace-confirm-item = 要將「{ $name }」移到工作區 .trash/ 嗎？
common-trash-workspace-confirm-items = 要將這 { $count } 項移到工作區 .trash/ 嗎？
common-trash-workspace-confirm-detail = 項目會保留在目前工作區根目錄的 .trash/ 資料夾中。
common-trash-workspace-move = 移到 .trash/
workspace-links-confirm-title = 更新指向「{ $name }」的連結嗎？
workspace-links-confirm-detail = 在 { $files } 篇筆記中偵測到 { $links } 處舊路徑引用。
workspace-links-confirm-button = 更新連結
common-trash-moved-item = 已移到{ common-trash }：{ $name }
common-trash-moved-items = 已將 { $count } 項移到{ common-trash }
common-delete-confirm-folder = 要永久刪除資料夾「{ $name }」及其內容嗎？
common-delete-confirm-item = 要永久刪除「{ $name }」嗎？
common-delete-confirm-items = 要永久刪除這 { $count } 項嗎？
common-delete-confirm-detail = 不會經過{ common-trash }，刪除後無法復原。
common-delete-button = 永久刪除
common-deleted-item = 已刪除：{ $name }
common-deleted-items = 已刪除 { $count } 項
common-trash-delete-failed = 無法刪除「{ $name }」：{ $error }
common-trash-invalid-path = 路徑無效
common-trash-no-file-manager = 系統檔案管理服務無法使用
common-trash-failed = 無法移到{ common-trash }
common-trash-failed-code = 無法移到{ common-trash }（錯誤代碼 { $code }）
common-trash-cancelled = 已取消，未移到{ common-trash }
common-trash-unsupported = 此平台不支援移到資源回收筒
common-trash-in-progress = 正在刪除檔案，請稍候

## 開啟連結（終端機、Markdown 預覽）
common-link-scheme-not-allowed = 僅支援 http、https 和 mailto 連結

## 新增工作樹、新增分支對話框

## 移到「應用程式」資料夾

app-move-title = 要將 Plinth 移到「應用程式」資料夾嗎？
app-move-detail = Plinth 目前在「{ $folder }」中直接執行，無法自動更新。移到「應用程式」資料夾後，原檔案將移到垃圾桶，系統中只保留這一份 Plinth。
app-move-detail-image = Plinth 目前從磁碟映像檔執行，無法自動更新。移到「應用程式」資料夾後，磁碟映像檔將被退出，系統中只保留這一份 Plinth。
app-move-button = 移到「應用程式」資料夾
app-move-stay = 不移動
app-move-failed = 無法移到「應用程式」資料夾：{ $error }
app-move-target-running = 「應用程式」資料夾中的 Plinth 正在執行，請先結束它
app-move-trash-failed = 無法將「{ $path }」移到垃圾桶
app-move-copy-failed = 複製失敗（{ $status }）
app-move-relaunch-failed = 無法重新啟動 Plinth：{ $error }
app-move-unknown-location = 無法確定 Plinth 的位置
close-confirm-quit = 要結束嗎？
close-confirm-window = 要關閉此視窗嗎？
net-proxy = 連不上代理伺服器
net-proxy-auth = 代理伺服器要求驗證
net-certificate = 無法驗證伺服器的憑證
net-timeout = 連線逾時
net-network = 連不上伺服器
net-server = 伺服器傳回錯誤
net-invalid = 收到的內容無效
recent-trash = 最近刪除
recent-trash-restore = 復原
recent-trash-empty = 沒有刪除的項目
recent-trash-purge = 永久刪除後無法復原。雲端筆記的變更會同步到其他裝置。
recent-trash-confirm = 要將這 { $count } 項移到「最近刪除」嗎？
recent-trash-detail = 保留 30 天。雲端筆記的變更會同步到其他裝置。
recent-trash-move = 移到最近刪除
recent-trash-moved = 已將 { $count } 項移到「最近刪除」
versions-banner = 「{ $name }」有兩個版本
versions-keep-this = 保留這個版本
versions-use-other = 改用另一個
versions-side-this = 這個版本
versions-side-other = 另一個版本
versions-kept-one = 已保留一個版本，另一個移到「最近刪除」
versions-kept-both = 另一個版本已另存為「{ $name }」
