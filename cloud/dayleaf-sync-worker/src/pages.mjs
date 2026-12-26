const escape = (text) => String(text).replace(/[&<>"']/g, (char) => `&#${char.charCodeAt(0)};`);

const page = (status, title, body, { wide = false } = {}) =>
  new Response(
    `<!DOCTYPE html>
<html lang="zh-Hant-TW">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Dayleaf</title>
<meta name="theme-color" content="#e9eee8" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#171b18" media="(prefers-color-scheme: dark)">
<link rel="icon" href="/icon.svg">
<link rel="stylesheet" href="/fonts/fonts.css">
<link rel="stylesheet" href="/css/tokens.css">
<link rel="stylesheet" href="/css/account.css">
<main${wide ? ' class="wide"' : ""}>
${title ? `<img class="logo" src="/icon.svg" alt=""><h1>${escape(title)}</h1>` : ""}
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
          "default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; base-uri 'none'; frame-ancestors 'none'",
        "X-Frame-Options": "DENY",
        "Referrer-Policy": "same-origin",
      },
    },
  );

/** When something was last used, on the owner's clock. */
const formatTime = (unix, timeZone) =>
  unix
    ? new Date(unix * 1000).toLocaleString("zh-TW", { timeZone, dateStyle: "medium", timeStyle: "short", hourCycle: "h23" })
    : "—";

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
<p>目前登入帳號：<strong>${escape(signedInAs)}</strong></p>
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
    "建立 Dayleaf 帳號",
    `<p>電腦、手機、網頁和 AI 代理都用這組帳號登入。忘記密碼就無法從這裡找回。</p>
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
    "登入 Dayleaf",
    `<form method="post" action="/login">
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
export function accountPage({ username, origin, grants, devices, notice, error, timeZone }) {
  const noticeText = NOTICES[notice] ?? "";
  const grantRows = grants.length
    ? grants
        .map(
          (g) => `<div class="row">
<div><strong>${escape(g.clientName || "AI 代理")}</strong><div class="meta">${g.vault === "default" ? "" : `筆記庫：${escape(g.vault)}，`}最後使用：${escape(formatTime(g.lastUsedAt, timeZone))}</div></div>
<form method="post" action="/account/revoke-grant"><input type="hidden" name="id" value="${escape(g.id)}"><button class="danger">撤銷</button></form>
</div>`,
        )
        .join("")
    : '<p>還沒有。</p>';

  const deviceRows = devices.length
    ? devices
        .map(
          (d) => `<div class="row">
<div><strong>${escape(d.label)}</strong><div class="meta">最後使用：${escape(formatTime(d.lastUsedAt, timeZone))}</div></div>
<form method="post" action="/account/revoke-session"><input type="hidden" name="id" value="${escape(d.id)}"><button class="danger">登出</button></form>
</div>`,
        )
        .join("")
    : '<p>還沒有。</p>';

  return page(
    200,
    "",
    `<div class="topbar">
<a class="back" href="/" aria-label="回到 Dayleaf"><svg viewBox="0 0 20 20"><path d="M12 4.5 6.5 10l5.5 5.5"/></svg></a><h1>${escape(username)}</h1>
<form method="post" action="/logout"><button class="quiet">登出</button></form>
</div>
${noticeText ? `<p class="notice" role="status">${escape(noticeText)}</p>` : ""}
${error ? `<p class="error" role="alert">${escape(error)}</p>` : ""}

<h2>連接 AI</h2>
<p>在 Claude 或 ChatGPT 新增連接器時，貼上這個網址。</p>
<code>${escape(`${origin}/mcp`)}</code>

<h2>已授權的 AI 代理</h2>
${grantRows}

<h2>已連線的裝置</h2>
${deviceRows}

<h2>變更密碼</h2>
<form method="post" action="/account/password">
<div class="field"><label for="current">目前密碼</label><input id="current" name="current" type="password" autocomplete="current-password" required></div>
<div class="field"><label for="password">新密碼（至少 8 個字元）</label><input id="password" name="password" type="password" autocomplete="new-password" minlength="8" required></div>
<div class="field"><label for="confirm">確認新密碼</label><input id="confirm" name="confirm" type="password" autocomplete="new-password" minlength="8" required></div>
<div class="actions"><button class="primary">更新密碼</button></div>
</form>`,
    { wide: true },
  );
}

/** Shown when it is not safe to send the browser back to where it came from. */
export const errorPage = () =>
  page(400, "連線要求無效", "<p>請回到 AI 代理，移除 Dayleaf 後重新連線。</p>");
