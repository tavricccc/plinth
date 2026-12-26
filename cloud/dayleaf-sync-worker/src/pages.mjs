const STYLE = `
:root { color-scheme: light dark; --page: #f3f3f4; --card: #fff; --field: #fff; --line: #d4d4d8; --input-line: #8a8a90; --text: #1a1b1d; --muted: #5c5d62; --ink: #1a1b1d; --ink-hover: #3a3b3f; --ink-press: #55565b; --on-ink: #fff; --press: #dddde0; --hover: #e8e8ea; --focus: #2b7ffe; --error: #b3261e; --ok: #1b6e3c; }
@media (prefers-color-scheme: dark) { :root { --page: #1e1e1f; --card: #262628; --field: #2b2b2b; --line: #3a3a3e; --input-line: #77777d; --text: #ececee; --muted: #a9a9af; --ink: #ececee; --ink-hover: #d2d2d6; --ink-press: #b4b4ba; --on-ink: #1a1b1d; --press: #3d3d40; --hover: #303032; --error: #ff9c94; --ok: #6dd599; } }
* { box-sizing: border-box; }
body { margin: 0; padding: clamp(32px, 10vw, 96px) 20px 48px; background: var(--page); color: var(--text); font: 15px/1.6 system-ui, "Microsoft JhengHei", sans-serif; }
main { max-width: 380px; margin: auto; overflow-wrap: anywhere; }
main.wide { max-width: 560px; }
h1 { margin: 0 0 8px; font-size: 24px; line-height: 1.35; }
h2 { margin: 28px 0 10px; font-size: 16px; font-weight: 600; }
p { margin: 0; color: var(--muted); }
form { margin-top: 24px; }
.field { margin-top: 14px; }
.field:first-child { margin-top: 0; }
label { display: block; margin-bottom: 6px; font-weight: 600; font-size: 14px; }
input { width: 100%; height: 44px; padding: 0 12px; border: 1px solid var(--input-line); border-radius: 8px; background: var(--field); color: var(--text); font: inherit; }
input[aria-invalid] { border-color: var(--error); }
.error { margin-top: 10px; color: var(--error); font-size: 14px; }
.notice { margin-top: 14px; padding: 10px 12px; border-radius: 8px; background: var(--card); border: 1px solid var(--line); color: var(--ok); font-size: 14px; }
.actions { display: flex; gap: 8px; margin-top: 20px; }
.actions > * { flex: 1; height: 44px; border: 0; border-radius: 8px; background: none; color: var(--text); font: inherit; font-weight: 600; line-height: 44px; text-align: center; text-decoration: none; cursor: pointer; -webkit-tap-highlight-color: transparent; }
.actions > button.primary, button.primary { background: var(--ink); color: var(--on-ink); }
.actions > button.primary { order: 1; }
.topbar { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
.topbar form { margin: 0; }
button.ghost { height: 34px; padding: 0 12px; border: 1px solid var(--line); border-radius: 8px; background: none; color: var(--text); font: inherit; font-size: 13px; font-weight: 600; cursor: pointer; }
button.danger { height: 32px; padding: 0 12px; border: 1px solid var(--line); border-radius: 8px; background: none; color: var(--error); font: inherit; font-size: 13px; font-weight: 600; cursor: pointer; flex-shrink: 0; }
.card { background: var(--card); border: 1px solid var(--line); border-radius: 10px; overflow: hidden; }
.row { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px 14px; border-top: 1px solid var(--line); }
.row:first-child { border-top: 0; }
.row form { margin: 0; }
.meta { font-size: 13px; color: var(--muted); }
.empty { padding: 14px; color: var(--muted); font-size: 14px; }
code { display: block; margin-top: 6px; padding: 10px 12px; border-radius: 8px; background: var(--card); border: 1px solid var(--line); font: 13px/1.5 ui-monospace, Consolas, monospace; word-break: break-all; }
.card-form { padding: 14px; margin-top: 0; }
.card-form button.primary { margin-top: 14px; width: 100%; height: 42px; border: 0; border-radius: 8px; font: inherit; font-weight: 600; cursor: pointer; }
:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
@media (hover: hover) and (pointer: fine) { .actions > a:hover, button.ghost:hover, button.danger:hover { background: var(--hover); } button.primary:hover { background: var(--ink-hover); } }
.actions > a:active, button.ghost:active, button.danger:active { background: var(--press); }
button.primary:active { background: var(--ink-press); }
`;

const escape = (text) => String(text).replace(/[&<>"']/g, (char) => `&#${char.charCodeAt(0)};`);

const page = (status, title, body, { wide = false } = {}) =>
  new Response(
    `<!DOCTYPE html>
<html lang="zh-Hant-TW">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Dayleaf</title>
<style>${STYLE}</style>
<main${wide ? ' class="wide"' : ""}>
${title ? `<h1>${escape(title)}</h1>` : ""}
${body}
</main>
</html>
`,
    {
      status,
      headers: {
        "Content-Type": "text/html; charset=utf-8",
        "Cache-Control": "no-store",
        // No form-action: browsers would apply it to the redirect back to the agent as well.
        "Content-Security-Policy":
          "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'",
        "X-Frame-Options": "DENY",
        "Referrer-Policy": "same-origin",
      },
    },
  );

function formatTime(unix) {
  if (!unix) return "—";
  const d = new Date(unix * 1000);
  const pad = (n) => String(n).padStart(2, "0");
  return `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())} ${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())} UTC`;
}

/**
 * Asks the user to let an agent in. `name` is whatever the agent calls itself; `host` is where the
 * browser really goes afterwards, `null` for a program on this computer.
 */
export function consentPage({ name, host, vault, cancel, failed, signedInAs }) {
  const target = host === null ? "這台電腦上的程式" : `${host} `;
  const scope = vault === "default" ? "所有筆記" : `「${vault}」裡的所有筆記`;
  const heading = `讓${name ? `「${name}」` : "這個 AI 代理"}使用你的筆記？`;
  const lead = `<p>${escape(`允許後，${target}可以讀取、新增和修改${scope}。`)}</p>`;

  if (signedInAs && !failed) {
    return page(
      200,
      heading,
      `${lead}
<p style="margin-top:10px">目前登入帳號：<strong>${escape(signedInAs)}</strong></p>
<form method="post">
<input type="hidden" name="mode" value="session">
<div class="actions"><button class="primary">允許</button><a href="${escape(cancel)}">取消</a></div>
</form>`,
    );
  }

  return page(
    failed ? 403 : 200,
    heading,
    `${lead}
<form method="post">
<div class="field">
<label for="username">帳號</label>
<input id="username" name="username" type="text" autocomplete="username" required autofocus${
      failed ? ' aria-invalid="true"' : ""
    }>
</div>
<div class="field">
<label for="password">密碼</label>
<input id="password" name="password" type="password" autocomplete="current-password" required${
      failed ? ' aria-invalid="true" aria-describedby="error"' : ""
    }>
</div>
${failed ? '<p id="error" class="error" role="alert">帳號或密碼不正確。</p>' : ""}
<div class="actions"><button class="primary">登入並允許</button><a href="${escape(cancel)}">取消</a></div>
</form>`,
  );
}

/** One-time owner account creation page. */
export function setupPage({ error = "", username = "", next = "/account" } = {}) {
  return page(
    error ? 400 : 200,
    "建立 Dayleaf 同步帳號",
    `<p>設定這台伺服器的擁有者帳號。桌面版、iOS 與 AI 代理都會透過這組帳號登入。</p>
<form method="post" action="/setup">
<input type="hidden" name="next" value="${escape(next)}">
<div class="field">
<label for="username">帳號</label>
<input id="username" name="username" type="text" value="${escape(username)}" autocomplete="username" required autofocus>
</div>
<div class="field">
<label for="password">密碼（至少 8 個字元）</label>
<input id="password" name="password" type="password" autocomplete="new-password" minlength="8" required>
</div>
<div class="field">
<label for="confirm">確認密碼</label>
<input id="confirm" name="confirm" type="password" autocomplete="new-password" minlength="8" required>
</div>
${error ? `<p class="error" role="alert">${escape(error)}</p>` : ""}
<div class="actions"><button class="primary">建立帳號</button></div>
</form>`,
  );
}

/** Owner sign-in page for the management dashboard. */
export function loginPage({ error = "", username = "", next = "/account" } = {}) {
  return page(
    error ? 403 : 200,
    "登入 Dayleaf 同步伺服器",
    `<p>管理已授權的 AI 代理與同步裝置。</p>
<form method="post" action="/login">
<input type="hidden" name="next" value="${escape(next)}">
<div class="field">
<label for="username">帳號</label>
<input id="username" name="username" type="text" value="${escape(username)}" autocomplete="username" required autofocus>
</div>
<div class="field">
<label for="password">密碼</label>
<input id="password" name="password" type="password" autocomplete="current-password" required>
</div>
${error ? `<p class="error" role="alert">${escape(error)}</p>` : ""}
<div class="actions"><button class="primary">登入</button></div>
</form>`,
  );
}

const NOTICES = {
  grant_revoked: "已撤銷該 AI 代理的授權。",
  device_revoked: "已登出該裝置。",
  password_changed: "密碼已更新。",
};

/** Owner management dashboard. */
export function accountPage({ username, origin, grants, devices, notice, error }) {
  const noticeText = NOTICES[notice] ?? "";
  const grantRows = grants.length
    ? grants
        .map(
          (g) => `<div class="row">
<div><strong>${escape(g.clientName || "AI 代理")}</strong><div class="meta">筆記庫：${escape(g.vault)} · 最後使用：${escape(formatTime(g.lastUsedAt))}</div></div>
<form method="post" action="/account/revoke-grant"><input type="hidden" name="id" value="${escape(g.id)}"><button class="danger">撤銷</button></form>
</div>`,
        )
        .join("")
    : '<div class="empty">目前沒有已授權的 AI 代理。</div>';

  const deviceRows = devices.length
    ? devices
        .map(
          (d) => `<div class="row">
<div><strong>${escape(d.label)}</strong><div class="meta">最後使用：${escape(formatTime(d.lastUsedAt))}</div></div>
<form method="post" action="/account/revoke-session"><input type="hidden" name="id" value="${escape(d.id)}"><button class="danger">登出</button></form>
</div>`,
        )
        .join("")
    : '<div class="empty">目前沒有已連線的裝置。</div>';

  return page(
    200,
    "",
    `<div class="topbar">
<div><h1>Dayleaf 同步帳號</h1><p>登入帳號：<strong>${escape(username)}</strong></p></div>
<form method="post" action="/logout"><button class="ghost">登出</button></form>
</div>
${noticeText ? `<p class="notice" role="status">${escape(noticeText)}</p>` : ""}
${error ? `<p class="error" role="alert">${escape(error)}</p>` : ""}

<h2>MCP 連線網址</h2>
<p>在 claude.ai、ChatGPT 或其他支援 OAuth 的 AI 網頁版新增連接器時填入：</p>
<code>${escape(`${origin}/mcp`)}</code>

<h2>已授權的 AI 代理</h2>
<div class="card">${grantRows}</div>

<h2>已連線的裝置</h2>
<div class="card">${deviceRows}</div>

<h2>變更密碼</h2>
<div class="card">
<form class="card-form" method="post" action="/account/password">
<div class="field"><label for="current">目前密碼</label><input id="current" name="current" type="password" autocomplete="current-password" required></div>
<div class="field"><label for="password">新密碼（至少 8 個字元）</label><input id="password" name="password" type="password" autocomplete="new-password" minlength="8" required></div>
<div class="field"><label for="confirm">確認新密碼</label><input id="confirm" name="confirm" type="password" autocomplete="new-password" minlength="8" required></div>
<button class="primary">更新密碼</button>
</form>
</div>`,
    { wide: true },
  );
}

/** Shown when it is not safe to send the browser back to where it came from. */
export const errorPage = () =>
  page(400, "連線要求無效", "<p>請回到 AI 代理，移除 Dayleaf 後重新連線。</p>");
