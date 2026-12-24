const STYLE = `
:root { color-scheme: light dark; --page: #f3f3f4; --field: #fff; --line: #8a8a90; --text: #1a1b1d; --muted: #5c5d62; --ink: #1a1b1d; --ink-hover: #3a3b3f; --ink-press: #55565b; --on-ink: #fff; --press: #dddde0; --hover: #e8e8ea; --focus: #2b7ffe; --error: #b3261e; }
@media (prefers-color-scheme: dark) { :root { --page: #1e1e1f; --field: #2b2b2b; --line: #77777d; --text: #ececee; --muted: #a9a9af; --ink: #ececee; --ink-hover: #d2d2d6; --ink-press: #b4b4ba; --on-ink: #1a1b1d; --press: #3d3d40; --hover: #303032; --error: #ff9c94; } }
* { box-sizing: border-box; }
body { margin: 0; padding: clamp(40px, 14vw, 140px) 24px 40px; background: var(--page); color: var(--text); font: 15px/1.6 system-ui, "Microsoft JhengHei", sans-serif; }
main { max-width: 360px; margin: auto; overflow-wrap: anywhere; }
h1 { margin: 0 0 12px; font-size: 24px; line-height: 1.35; }
p { margin: 0; color: var(--muted); }
form { margin-top: 32px; }
label { display: block; margin-bottom: 6px; font-weight: 600; }
input { width: 100%; height: 44px; padding: 0 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--field); color: var(--text); font: inherit; }
input[aria-invalid] { border-color: var(--error); }
#error { margin-top: 6px; color: var(--error); }
.actions { display: flex; gap: 8px; margin-top: 20px; }
.actions > * { flex: 1; height: 44px; border: 0; border-radius: 8px; background: none; color: var(--text); font: inherit; font-weight: 600; line-height: 44px; text-align: center; text-decoration: none; cursor: pointer; -webkit-tap-highlight-color: transparent; }
button { order: 1; }
.actions > button { background: var(--ink); color: var(--on-ink); }
:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
@media (hover: hover) and (pointer: fine) { a:hover { background: var(--hover); } .actions > button:hover { background: var(--ink-hover); } }
.actions > a:active { background: var(--press); }
.actions > button:active { background: var(--ink-press); }
`;

const escape = (text) => text.replace(/[&<>"']/g, (char) => `&#${char.charCodeAt(0)};`);

const page = (status, title, body) =>
  new Response(
    `<!DOCTYPE html>
<html lang="zh-Hant-TW">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Plinth</title>
<style>${STYLE}</style>
<main>
<h1>${escape(title)}</h1>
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
        "Referrer-Policy": "no-referrer",
      },
    },
  );

/**
 * Asks the user to let an agent in. `name` is whatever the agent calls itself; `host` is where the
 * browser really goes afterwards, `null` for a program on this computer.
 */
export function consentPage({ name, host, vault, cancel, failed }) {
  const target = host === null ? "這台電腦上的程式" : `${host} `;
  const scope = vault === "default" ? "所有筆記" : `「${vault}」裡的所有筆記`;
  return page(
    failed ? 403 : 200,
    `讓${name ? `「${name}」` : "這個 AI 代理"}使用你的筆記？`,
    `<p>${escape(`允許後，${target}可以讀取、新增和修改${scope}。`)}</p>
<form method="post">
<label for="token">同步伺服器金鑰</label>
<input id="token" name="token" type="password" autocomplete="current-password" required autofocus${
      failed ? ' aria-invalid="true" aria-describedby="error"' : ""
    }>
${failed ? '<p id="error" role="alert">金鑰不對，請和 App 裡設定的那一組核對。</p>' : ""}
<div class="actions"><button>允許</button><a href="${escape(cancel)}">取消</a></div>
</form>`,
  );
}

/** Shown when it is not safe to send the browser back to where it came from. */
export const errorPage = () =>
  page(400, "連線要求無效", "<p>請回到 AI 代理，移除 Plinth 後重新連線。</p>");
