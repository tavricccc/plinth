# Plinth 同步伺服器

一個 Cloudflare Worker，讓電腦、手機和 AI 代理共用同一份筆記。筆記存在 D1；超過 1.4 MB 的附件才需要 R2。

## 部署

```bash
npm install
npx wrangler login
npx wrangler d1 create plinth-sync --location apac   # 把印出的 database_id 填進 wrangler.jsonc
npm run migrate
npm run deploy
npx wrangler secret put PLINTH_API_TOKEN             # 例如 openssl rand -hex 32 的結果
```

`PLINTH_API_TOKEN` 可以用逗號放多組，每台裝置一組，弄丟一台時只換那一組。

要同步大附件：在 Cloudflare 後台啟用 R2，執行 `npx wrangler r2 bucket create plinth-sync`，取消 `wrangler.jsonc` 裡 `r2_buckets` 的註解，再部署一次。

## 連線

| 用戶端 | 網址 |
| --- | --- |
| iPhone、iPad | `https://<worker>` 加金鑰 |
| 桌面版 | 同步通道選 WebDAV，網址 `https://<worker>/v1/vaults/default`，金鑰放 `credentials.json` 的 `token` |
| AI 代理（MCP） | `https://<worker>/mcp` |

```bash
claude mcp add --transport http plinth https://<worker>/mcp --header "Authorization: Bearer <金鑰>"
```

claude.ai 網頁版的連接器只接受 OAuth 登入，不能直接用這組金鑰。

桌面版的端對端加密要關閉，否則伺服器讀不懂內容，搜尋和 MCP 都無法運作。

## 運作方式

- `GET/PUT /v1/vaults/{vault}/manifest.json`：檔案清單，由資料庫即時產生。寫入要帶 `If-Match`，版本不符回 412。
- `GET/HEAD/PUT /v1/vaults/{vault}/objects/{sha256}.bin`：檔案內容，以雜湊命名。
- 每次變更都是一筆完整交易：要嘛全部寫入，要嘛完全沒寫。
- 舊版本保留 90 天，每天自動清理一次。

## 測試

```bash
npm test             # Worker、資料庫、MCP
npm run test:engine  # 用桌面版的同步引擎實際跑一遍
```
