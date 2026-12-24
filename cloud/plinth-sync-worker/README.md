# Plinth 同步伺服器

一個 Cloudflare Worker，讓電腦、手機和 AI 代理共用同一份筆記。筆記存在 D1；超過 1.4 MB 的附件才需要 R2。

## 部署

```bash
npm install
npx cf auth login
npx cf d1 create --name plinth-sync --primary-location-hint apac
npx cf r2 buckets create --name plinth-sync --location-hint apac
# 把印出的資料庫 uuid 填進 cloudflare.config.ts 和 wrangler.jsonc
npx cf d1 migrations apply <資料庫 uuid> --dir migrations
npx cf deploy --secrets-file <檔案>    # 內容是 {"PLINTH_API_TOKEN": "<openssl rand -hex 16 的結果>"}
```

之後更新先套用資料庫變更，再部署，金鑰會保留：

```bash
npx cf d1 migrations apply <資料庫 uuid> --dir migrations
npm run deploy
```

`PLINTH_API_TOKEN` 可以用逗號放多組，每台裝置一組，弄丟一台時只換那一組。

不想用 R2：刪掉 `cloudflare.config.ts` 和 `wrangler.jsonc` 裡的 `BLOBS`，超過 1.4 MB 的附件就不會同步。

## 連線

| 用戶端 | 網址 |
| --- | --- |
| iPhone、iPad | `https://<worker>` 加金鑰 |
| 桌面版 | 在側欄下方點「連接同步伺服器」，輸入主機名稱和金鑰，也可以從「設定 › 工作區」進入 |
| AI 代理（MCP） | `https://<worker>/mcp` |

桌面版只填主機名稱時，會和 iPhone 一樣使用 `https://<worker>/v1/vaults/default`。自訂路徑請填完整 HTTPS 網址。儲存後，雲端筆記會與伺服器雙向同步。第一次連線前在雲端筆記裡寫的內容也會上傳。

按側欄下方的資料夾圖示可以另外開啟本機資料夾，這些檔案不會自動加入雲端筆記。按「雲端筆記」可以切回同步中的視窗。移除同步設定會保留電腦上的筆記。

### AI 代理

在 claude.ai 的「設定 › 連接器」新增自訂連接器，填入 `https://<worker>/mcp`。瀏覽器會開啟這台伺服器的登入頁，輸入金鑰並允許後就能使用。Claude Code 也可以這樣登入：

```bash
claude mcp add --transport http plinth https://<worker>/mcp
```

加入後在 Claude Code 裡執行 `/mcp` 登入。沒有瀏覽器時，可以直接附上金鑰：

```bash
claude mcp add --transport http plinth https://<worker>/mcp --header "Authorization: Bearer <金鑰>"
```

登入的代理只能使用 MCP，不能走裝置的同步介面，也拿不到金鑰。連續 90 天沒有使用就要重新登入。要中斷代理的連線，請換掉登入時輸入的那組金鑰；替代理另設一組金鑰，就不會影響其他裝置。

桌面版的端對端加密要關閉，否則伺服器讀不懂內容，搜尋和 MCP 都無法運作。

## 運作方式

- `GET/PUT /v1/vaults/{vault}/manifest.json`：檔案清單，由資料庫即時產生。讀取可帶上次的 `If-None-Match`，版本相同回 304，不重傳清單。寫入要帶 `If-Match`，版本不符回 412。
- `GET/HEAD/PUT /v1/vaults/{vault}/objects/{sha256}.bin`：檔案內容，以雜湊命名。
- `GET /v1/vaults/{vault}/history?path=<筆記路徑>`：這篇筆記的歷史版本，新的在前。加上 `&version=<版本>` 取得該版本的原文。
- 每次變更都是一筆完整交易：要嘛全部寫入，要嘛完全沒寫。
- 舊版本保留 90 天，每天自動清理一次。
- 從「最近刪除」永久刪除（或滿 30 天過期）時，該項目的舊版本和附件會立即清除。Cloudflare D1 自己的時間點備份不受影響，會依 Cloudflare 的保留期限過期。

## 測試

```bash
npm test             # Worker、資料庫、MCP、登入
npm run test:engine  # 用桌面版的同步引擎實際跑一遍
```
