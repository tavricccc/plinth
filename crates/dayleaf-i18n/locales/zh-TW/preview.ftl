## 預覽：圖片、SVG 和 Markdown 的預覽。

## 預覽模式

preview-mode-unsupported = 僅支援預覽 SVG、JSON、Markdown、Typst、CSV 和 TSV 檔案
preview-json-loading = 正在產生 JSON 結構圖…
preview-json-syntax = JSON 格式有誤：第 { $line } 行，第 { $column } 欄
preview-json-limit = 此 JSON 超出結構圖的預覽上限，請在原始碼檢視中檢視
preview-json-fit = 符合視窗大小
preview-mode-source = 程式碼
preview-mode-split = 分割
preview-typst-package = 不支援線上套件（@preview/…），可以改成引用筆記庫裡的檔案
preview-typst-crash = Typst 處理這段內容時出錯，復原剛才的修改就能恢復畫面
preview-mode-preview = 預覽

## 圖片無法開啟或解碼的原因

preview-image-format-unsupported = 不支援的圖片格式
preview-image-not-regular-file = 不是一般檔案
preview-image-too-large = 圖片過大
preview-image-decode-failed = 無法解碼圖片（{ $error }）
preview-image-format-unknown = 無法識別的圖片格式
preview-image-empty = 圖片為空
preview-image-dimensions-too-large = { $width } × { $height }，尺寸過大
preview-image-size-mismatch = 解碼後的尺寸與宣告不符
preview-image-palette-unexpanded = 調色盤未展開
preview-image-truncated = 檔案不完整
preview-image-size-unreadable = 無法讀取圖片尺寸
preview-image-no-frames = 圖片不包含任何影格
preview-image-bitmap-header-unknown = 無法識別的點陣圖標頭
preview-image-width-invalid = 寬度無效
preview-image-bmp-compressed = 不支援壓縮的 BMP
preview-image-palette-incomplete = 調色盤不完整
preview-image-bmp-depth-unsupported = 不支援 { $bits } 位元的 BMP
preview-image-icon-empty = 圖示中不包含影像

## SVG 無法開啟的原因

preview-svg-nesting-too-deep = 元素巢狀超過 { $max } 層
preview-svg-entities-too-large = 實體展開後的內容過多
preview-svg-xml-error = XML 格式錯誤（{ $error }）
preview-svg-not-svg = 不是 SVG 檔案

## SVG 中未能繪製的內容（在狀態列列出）

preview-svg-missing-selectors = 部分 CSS 選擇器
preview-svg-missing-too-many-effects = 過多的裁剪、遮色片、圖樣和濾鏡
preview-svg-missing-animation = 動畫
preview-svg-missing-foreign-object = 嵌入的網頁內容
preview-svg-missing-markers = 箭頭標記
preview-svg-missing-remote-images = 網路圖片
preview-svg-missing-image-not-found = 找不到的圖片
preview-svg-missing-nested-svg = 嵌入的 SVG 圖片
preview-svg-missing-image-undecodable = 無法解碼的圖片
preview-svg-missing-images-too-large = 過多的內嵌圖片
preview-svg-missing-filter-effects = 部分濾鏡效果
preview-svg-missing-clip-text = 裁剪路徑中的文字
preview-svg-missing-text = 文字
preview-svg-missing-text-path = 沿路徑排列的文字

## Markdown 預覽

preview-markdown-embed-loading = 正在尋找筆記
preview-markdown-embed-missing = 找不到筆記
preview-markdown-embed-choose = 有多篇同名筆記，點一下選擇
preview-markdown-image-alt = 圖片
preview-markdown-diagram-expand = 展開全部
preview-markdown-diagram-collapse = 收合
preview-markdown-code-copied = 已複製程式碼
preview-markdown-code-plain = 純文字
preview-markdown-link-hint = 按住 { $key } 按一下連結，或按一下此卡片開啟
preview-markdown-heading-not-found = 未在文件中找到此標題
preview-markdown-link-file-not-found = 找不到連結指向的檔案
preview-markdown-link-ambiguous = 有多篇同名筆記，請在連結中加上資料夾
preview-markdown-link-open-failed = 無法開啟連結：{ $error }
preview-markdown-cache-folder-invalid = 快取資料夾無效
preview-markdown-download-failed = 下載失敗
preview-image-edit = 編輯圖片原始碼
preview-image-replace = 取代圖片
preview-image-preview = 預覽圖片
preview-image-delete = 刪除圖片
preview-image-deleted = 已刪除圖片

## Markdown 表格工具列

preview-table-insert-row = 插入列
preview-table-insert-column = 插入欄
preview-table-delete-row = 刪除列
preview-table-delete-column = 刪除欄
preview-table-delete = 刪除表格
preview-table-copied = 已複製表格
preview-table-row-copied = 已複製列
preview-table-column-copied = 已複製欄
preview-table-row-cut = 已剪下列
preview-table-column-cut = 已剪下欄
preview-callout-plain = 轉為一般引用

## 表格預覽
preview-table-invalid = 不是有效的 xlsx 檔案
preview-table-unsupported = 不支援加密或 zip64 格式的 xlsx 檔案
preview-office-damaged = 檔案已損壞（{ $part }）
preview-table-too-large = 檔案過大
preview-table-no-sheets = 活頁簿中無可顯示的工作表
preview-table-empty = 此工作表為空
preview-table-truncated = 表格過大，僅顯示前一部分
preview-table-sheet = 工作表 { $number }

## 在瀏覽器中開啟
preview-browser-open = 在瀏覽器中開啟
preview-html-static = 靜態 HTML 預覽
preview-browser-unsaved = 已在瀏覽器中開啟；瀏覽器顯示上次儲存的內容，不含未儲存的修改
preview-browser-failed = 無法開啟瀏覽器：{ $error }

## Word 文件預覽

preview-docx-invalid = 不是有效的 docx 檔案
preview-docx-unsupported = 不支援加密或 zip64 格式的 docx 檔案
preview-docx-too-large = 檔案過大
preview-docx-comment = 註解（{ $author }）：
preview-docx-chart = 圖表
preview-docx-chart-titled = 圖表：{ $title }
preview-docx-chart-series = { $count } 組資料：{ $names }
preview-docx-chart-category = 類別
preview-docx-image-unsupported = 圖片「{ $name }」為 { $format } 格式，無法預覽

## EPUB 電子書預覽

preview-epub-invalid = 不是有效的 EPUB 檔案
preview-epub-unsupported = 不支援加密或 zip64 格式的 EPUB 檔案
preview-epub-drm = 無法預覽受數位版權管理（DRM）保護的電子書
preview-epub-too-large = 檔案過大
preview-epub-chapter-damaged = 無法讀取「{ $name }」：檔案已損壞

## PDF 預覽

preview-pdf-unsupported = 目前系統不支援預覽 PDF
preview-pdf-invalid = 不是有效的 PDF 檔案
preview-pdf-zoom = PDF 縮放 { $zoom }%
preview-pdf-page = 第 { $page } / { $total } 頁
preview-picture-zoom = 圖片縮放 { $zoom }%
preview-pdf-encrypted = 不支援預覽加密的 PDF
preview-pdf-empty = PDF 中無頁面
preview-pdf-render-failed = 無法呈現此頁
preview-pdf-render-failed-code = 無法呈現此頁（錯誤代碼 { $code }）

## 輸入 / 喚出的寫作指令

preview-slash-hint-before = 輸入
preview-slash-hint-after = 喚出指令…
preview-slash-heading-1 = 一級標題
preview-slash-heading-2 = 二級標題
preview-slash-heading-3 = 三級標題
preview-slash-bullet = 項目符號清單
preview-slash-ordered = 編號清單
preview-slash-task = 待辦清單
preview-slash-image = 插入圖片…
preview-slash-file = 插入檔案…
preview-slash-quote = 引用
preview-slash-callout = 提示區塊
preview-slash-details = 摺疊區塊
preview-slash-code = 程式碼區塊
preview-slash-table = 表格
preview-slash-divider = 分隔線
preview-slash-date = 日期
preview-slash-diagram = 流程圖
preview-slash-math = LaTeX 公式區塊

## 選取文字後的格式工具列

preview-tool-bold = 粗體
preview-tool-italic = 斜體
preview-tool-strike = 刪除線
preview-tool-code = 行內程式碼
preview-tool-highlight = 醒目提示
preview-tool-link = 連結

preview-mermaid-unsupported = 無法繪製這張 Mermaid 圖

## Obsidian Bases（.base 資料庫）

base-new-note = + 新增
base-filter-placeholder = 篩選記錄…
base-group-by = 分組
base-group-none = 不分組
base-group-empty = （空）
base-sort-asc = 遞增排列
base-sort-desc = 遞減排列
base-sort-clear = 還原預設排序
base-summary = 彙總
base-summary-none = 無
base-summary-count = 計數
base-summary-empty = 空值數
base-summary-filled = 非空數
base-summary-unique = 唯一值數
base-summary-sum = 總和
base-summary-average = 平均值
base-summary-min = 最小值
base-summary-max = 最大值
base-summary-median = 中位數
base-summary-range = 全距
base-summary-checked = 已勾選
base-summary-unchecked = 未勾選
base-item-count = { $count } 項
base-empty = 沒有符合的筆記
base-parse-error = 無法解析資料庫檔案
base-untitled = 未命名
base-filter = 篩選
base-filter-all = 全部條件
base-filter-any = 任一條件
base-filter-match = 符合
base-filter-add = + 新增篩選
base-filter-clear = 清空
base-filter-value-placeholder = 輸入值…
base-filter-empty = 目前檢視暫無篩選條件，點選下方新增
base-op-is = 等於
base-op-is-not = 不等於
base-op-contains = 包含
base-op-not-contains = 不包含
base-op-is-empty = 為空
base-op-is-not-empty = 非空
base-op-gt = >
base-op-gte = ≥
base-op-lt = <
base-op-lte = ≤
base-op-in-folder = 屬於資料夾
base-properties = 屬性欄
base-col-hide = 隱藏此欄
base-col-move-left = 向左移動一欄
base-col-move-right = 向右移動一欄
base-view-table = 表格檢視
base-view-cards = 卡片畫廊檢視
base-view-list = 精簡清單檢視
base-view-duplicate = 複製此檢視
base-view-delete = 刪除此檢視
base-embed-open = 開啟
base-embed-not-found = 找不到引用的資料庫檔案
base-embed-more = 其餘 { $count } 項未展開

## 純淨寫作模式（隱藏語法）與浮動編輯

preview-syntax-hidden-on = 已切換為純淨寫作模式（隱藏語法標記）
preview-syntax-hidden-off = 已切換為即時預覽模式（顯示游標處語法）
popover-link-title = 編輯連結
popover-link-text = 文字
popover-link-url = 連結
popover-link-apply = 確定
popover-link-copied = 已複製連結
popover-link-remove = 取消連結
popover-math-title = 編輯公式
popover-math-latex = 公式
popover-math-placeholder = 輸入 LaTeX 公式…
popover-math-apply = 確定
popover-cancel = 取消
