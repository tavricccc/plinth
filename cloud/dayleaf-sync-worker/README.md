# Dayleaf 同步伺服器

一個 Cloudflare Worker，讓電腦、手機、網頁版和 AI 代理共用同一份筆記。筆記存在 D1；超過 1.4 MB 的附件才需要 R2。

## 部署

```bash
npm install
npx cf auth login
npx cf d1 create --name dayleaf-sync --primary-location-hint apac
npx cf r2 buckets create --name dayleaf-sync --location-hint apac
# 把印出的資料庫 uuid 填進 cloudflare.config.ts 和 wrangler.jsonc
npx cf d1 migrations apply <資料庫 uuid> --dir migrations
npm run deploy
```

部署完成後，用瀏覽器打開 `https://dayleaf.tavric.qzz.io`（會自動導向 `/setup`），建立這台伺服器的單一擁有者帳號與密碼。帳號建立後不開放再次註冊。

之後更新先套用資料庫變更，再部署：

```bash
npx cf d1 migrations apply <資料庫 uuid> --dir migrations
npm run deploy
```

不想用 R2：刪掉 `cloudflare.config.ts` 和 `wrangler.jsonc` 裡的 `BLOBS`，超過 1.4 MB 的附件就不會同步。

## 連線

| 用戶端 | 網址 | 驗證方式 |
| --- | --- | --- |
| 網頁版 | `https://dayleaf.tavric.qzz.io` | 帳號與密碼登入（Cookie session） |
| iPhone、iPad | `https://dayleaf.tavric.qzz.io` | 帳號與密碼登入 |
| 桌面版 | 在側欄下方點「連接同步伺服器」，或從「設定 › 工作區」進入 | 帳號與密碼登入 |
| AI 代理（MCP） | `https://dayleaf.tavric.qzz.io/mcp` | OAuth 2.1 帳號授權 |
| 管理後台 | `https://dayleaf.tavric.qzz.io/account` | 查看／撤銷已授權的 AI 與裝置、變更密碼 |

桌面版只填主機名稱時，會和 iPhone 一樣使用 `https://dayleaf.tavric.qzz.io/v1/vaults/default`。自訂路徑請填完整 HTTPS 網址。登入後，雲端筆記會與伺服器雙向同步。

### AI 代理（MCP OAuth 2.1）

在 claude.ai、ChatGPT 或其他支援 MCP OAuth 的 AI 網頁版新增連接器，填入 `https://dayleaf.tavric.qzz.io/mcp`。瀏覽器會開啟這台伺服器的授權頁，輸入帳號密碼並按「允許」就完成連線。Claude Code 也可以直接加入：

```bash
claude mcp add --transport http dayleaf https://dayleaf.tavric.qzz.io/mcp
```

加入後在 Claude Code 裡執行 `/mcp` 登入。

提供的 MCP 工具（`serverInfo: dayleaf 2.0.0`）：

- 筆記：`list_notes`、`list_folders`、`search_notes`、`read_note`、`create_note`、`edit_note`、`append_note`、`update_note`、`move_note`（會一併改寫其他筆記裡的 `[[wiki link]]` 與相對 Markdown 連結）、`delete_note`（移到 `.dayleaf/trash/` 可還原）、`note_history`
- 每日與任務：`day_overview`、`list_tasks`、`add_task`、`update_task`、`write_diary`、`add_thought`

時區由環境變數 `TIME_ZONE` 設定，預設 `Asia/Taipei`。

## API

`/v1/vaults/{vault}/...` 接受裝置 Bearer token 或網頁版 Cookie session（Cookie 非 GET/HEAD 請求須為同源；MCP token 不能存取）。

### 網頁版 API

- `GET /v1/vaults/{vault}/notes`：回傳 `{ version, notes, files }`（含 `.md`、`.markdown`、`.txt`、`.typ`，排除 `.dayleaf/`），支援 `ETag` / `If-None-Match` 回 304。
- `POST /v1/vaults/{vault}/edit`：接收 `{ changes: [{ path, text, base } | { path, base, delete: true } | { path, base, from }] }`。全部成功或全部不寫入（單一 commit，author 為 `web`）；`base` 不符時回 409 `{ conflicts }`；刪除會移到 `.dayleaf/trash/<unix>-<32hex>/<path>`。
- `GET /v1/vaults/{vault}/file?path=...`：取得任意檔案原始內容，附帶 `Content-Type`、`ETag`、`X-Content-Type-Options: nosniff` 與嚴格 `sandbox` CSP。
- `PUT /v1/vaults/{vault}/file?path=...`：上傳原始檔案（例如 `assets/` 圖片），已有不同內容回 409，成功回 `{ path, sha256 }`。

### 裝置同步 API

- `POST /v1/auth/login`、`POST /v1/auth/logout`：裝置登入與登出。
- `GET/PUT /v1/vaults/{vault}/manifest.json`：檔案清單（支援 `If-None-Match` 與 `If-Match`）。
- `GET/HEAD/PUT /v1/vaults/{vault}/objects/{sha256}.bin`：檔案內容，以雜湊命名。
- `GET /v1/vaults/{vault}/history?path=<筆記路徑>`：歷史版本，加上 `&version=<版本>` 取得原文。

## 測試

```bash
npm test             # 共用模組、Worker、資料庫、帳號、Web API、MCP、OAuth
npm run test:engine  # 用桌面版的同步引擎實際跑一遍
```
