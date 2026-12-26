# Dayleaf 同步伺服器

一個 Cloudflare Worker，讓電腦、手機和 AI 代理共用同一份筆記。筆記存在 D1；超過 1.4 MB 的附件才需要 R2。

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

部署完成後，用瀏覽器打開 `https://<worker>`（會自動導向 `/setup`），建立這台伺服器的單一擁有者帳號與密碼。帳號建立後不開放再次註冊。

之後更新先套用資料庫變更，再部署：

```bash
npx cf d1 migrations apply <資料庫 uuid> --dir migrations
npm run deploy
```

不想用 R2：刪掉 `cloudflare.config.ts` 和 `wrangler.jsonc` 裡的 `BLOBS`，超過 1.4 MB 的附件就不會同步。

## 連線

| 用戶端 | 網址 | 驗證方式 |
| --- | --- | --- |
| iPhone、iPad | `https://<worker>` | 帳號與密碼登入 |
| 桌面版 | 在側欄下方點「連接同步伺服器」，或從「設定 › 工作區」進入 | 帳號與密碼登入 |
| AI 代理（MCP） | `https://<worker>/mcp` | OAuth 2.1 帳號授權 |
| 管理後台 | `https://<worker>/account` | 查看／撤銷已授權的 AI 與裝置、變更密碼 |

桌面版只填主機名稱時，會和 iPhone 一樣使用 `https://<worker>/v1/vaults/default`。自訂路徑請填完整 HTTPS 網址。登入後，雲端筆記會與伺服器雙向同步。第一次連線前在雲端筆記裡寫的內容也會上傳。

### AI 代理（MCP OAuth 2.1）

在 claude.ai、ChatGPT 或其他支援 MCP OAuth 的 AI 網頁版新增連接器，填入 `https://<worker>/mcp`。瀏覽器會開啟這台伺服器的授權頁，輸入帳號密碼並按「允許」就完成連線。Claude Code 也可以直接加入：

```bash
claude mcp add --transport http dayleaf https://<worker>/mcp
```

加入後在 Claude Code 裡執行 `/mcp` 登入。

- `/mcp` 只接受 OAuth 2.1 通行證，不再支援靜態金鑰。
- 授權的 AI 代理只能存取被允許的筆記庫，不能走裝置的同步介面。
- 連續 90 天沒有使用就要重新授權；也可以隨時到 `https://<worker>/account` 單獨撤銷任何一個 AI 代理或裝置的連線。
- 桌面版的端對端加密要關閉，否則伺服器讀不懂內容，搜尋和 MCP 都無法運作。

## 運作方式

- `POST /v1/auth/login`、`POST /v1/auth/logout`：裝置登入並換發獨立的裝置 session token，登出或撤銷時立即失效。
- `GET/PUT /v1/vaults/{vault}/manifest.json`：檔案清單，由資料庫即時產生。讀取可帶上次的 `If-None-Match`，版本相同回 304，不重傳清單。寫入要帶 `If-Match`，版本不符回 412。
- `GET/HEAD/PUT /v1/vaults/{vault}/objects/{sha256}.bin`：檔案內容，以雜湊命名。
- `GET /v1/vaults/{vault}/history?path=<筆記路徑>`：這篇筆記的歷史版本，新的在前。加上 `&version=<版本>` 取得該版本的原文。
- 每次變更都是一筆完整交易：要嘛全部寫入，要嘛完全沒寫。
- 舊版本保留 90 天，每天自動清理一次。

## 測試

```bash
npm test             # Worker、資料庫、帳號、MCP、OAuth
npm run test:engine  # 用桌面版的同步引擎實際跑一遍
```
