## 面板

terminal-dock-bottom = 停靠到底部
terminal-dock-right = 停靠到右側
terminal-dock-right-narrow = 視窗較窄，終端機暫時停靠在底部
terminal-tab-default-name = 終端機
terminal-new = 新增終端機
terminal-module-disabled = 終端機模組未啟用

## 終端機元件

terminal-helper-missing = 找不到終端機元件，請重新安裝 Plinth
terminal-helper-start-failed = 無法啟動終端機元件：{ $error }
terminal-needs-conpty = 終端機需要 Windows 10 1809 或更新版本
terminal-helper-exited = 終端機元件已結束
terminal-helper-version-mismatch = 終端機元件的版本與 Plinth 不一致，請重新安裝 Plinth
terminal-process-exited = 處理程序已結束（結束碼 { $code }）
terminal-disconnected = 終端機連線已中斷
terminal-restart = 重新啟動
terminal-restart-confirm = 要重新啟動此終端機嗎？
terminal-restart-confirm-detail = 此終端機的連線已中斷，重新啟動將結束其中仍在執行的程式。
terminal-restart-confirm-action = 重新啟動

## 指令和輸出

terminal-command-fallback = 指令
terminal-quoted-command = 「{ $command }」
terminal-command-failed = { $name }失敗，結束碼 { $code }（{ $duration }）
terminal-command-finished = { $name }已完成（{ $duration }）
terminal-command-copied = 已複製指令
terminal-no-failed-commands = 無失敗的指令
terminal-no-error-location = 最後一個失敗指令的輸出中找不到檔案位置
terminal-error-position = 錯誤 { $index }/{ $total }：{ common-key-enter } 開啟
terminal-folded-lines-unit = { $count ->
       *[other] 行
    }
terminal-selection-copied = 已複製所選內容
terminal-link-open-failed = 無法開啟連結：{ $error }
terminal-notification = { $title }：{ $body }

## 尋找

terminal-find-placeholder = 在終端機中尋找
terminal-find-searching = 正在尋找…
terminal-find-no-results = 無結果

## 關閉確認

terminal-quit-confirm-one = 要結束並終止「{ $name }」嗎？
terminal-quit-confirm-many = 要結束並終止 { $count } 個正在執行的程式嗎？
terminal-quit-confirm-detail = 終端機中仍有程式在執行，結束 Plinth 將終止這些程式。
terminal-close-window-confirm-one = 要關閉視窗並終止「{ $name }」嗎？
terminal-close-window-confirm-many = 要關閉視窗並終止 { $count } 個正在執行的程式嗎？
terminal-close-window-confirm-detail = 此視窗的終端機中仍有程式在執行，關閉視窗將終止這些程式。
terminal-switch-folder-confirm-one = 要開啟另一個資料夾並終止「{ $name }」嗎？
terminal-switch-folder-confirm-many = 要開啟另一個資料夾並終止 { $count } 個正在執行的程式嗎？
terminal-switch-folder-confirm-detail = 終端機中仍有程式在執行。在此視窗中開啟其他資料夾將關閉目前資料夾的終端機，並終止這些程式。
terminal-switch-folder-confirm-button = 開啟
terminal-close-folder-confirm-one = 要關閉資料夾並終止「{ $name }」嗎？
terminal-close-folder-confirm-many = 要關閉資料夾並終止 { $count } 個正在執行的程式嗎？
terminal-close-folder-confirm-detail = 終端機中仍有程式在執行，關閉資料夾將終止這些程式。
terminal-close-confirm = 要終止「{ $name }」嗎？
terminal-close-confirm-detail = 關閉此終端機分頁將終止其中正在執行的程式。
terminal-paste-confirm = 要將 { $count } 行文字貼上到終端機嗎？
terminal-paste-confirm-detail = 終端機中的程式未開啟括號貼上，每一行將作為獨立指令立即執行。

terminal-shell-select = 選擇 Shell
terminal-python-confirm = 要為終端機載入此專案的 Python 環境嗎？
terminal-python-confirm-detail = 環境位於 { $path }。載入後，其中的程式會優先於系統中的同名指令執行。請僅在信任此專案時載入。
terminal-python-confirm-action = 載入
terminal-python-confirm-decline = 不載入
