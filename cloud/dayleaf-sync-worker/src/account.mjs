import {
  Account,
  Sessions,
  bearerToken,
  clearSessionCookie,
  cookieToken,
  isSameOrigin,
  sessionCookie,
  validateCredentials,
} from "./auth.mjs";
import { Grants } from "./grants.mjs";
import { accountPage, errorPage, loginPage, setupPage } from "./pages.mjs";

const redirect = (location, headers = {}) =>
  new Response(null, { status: 303, headers: { Location: location, "Cache-Control": "no-store", ...headers } });

const json = (body, status = 200) =>
  Response.json(body, { status, headers: { "Cache-Control": "no-store" } });

/** Only allows relative paths on this origin as post-login redirect targets. */
function safeNext(raw) {
  if (typeof raw !== "string" || !raw.startsWith("/") || raw.startsWith("//")) return "/account";
  return raw;
}

async function form(request) {
  return (await request.formData().catch(() => null)) ?? new FormData();
}

const field = (data, name) => {
  const value = data.get(name);
  return typeof value === "string" ? value : "";
};

/**
 * Handles owner setup, web management (`/account`, `/login`, `/logout`), and device auth API
 * (`/v1/auth/login`, `/v1/auth/logout`). Returns `null` for other routes.
 */
export async function handleAccount(request, env) {
  const url = new URL(request.url);
  switch (`${request.method} ${url.pathname}`) {
    case "GET /": {
      const hasAccount = await new Account(env).exists();
      return redirect(hasAccount ? "/account" : "/setup");
    }
    case "POST /v1/auth/login":
      return deviceLogin(request, env);
    case "POST /v1/auth/logout":
      return deviceLogout(request, env);
    case "GET /setup":
    case "POST /setup":
      return setup(request, url, env);
    case "GET /login":
    case "POST /login":
      return login(request, url, env);
    case "POST /logout":
      return logout(request, env);
    case "GET /account":
      return dashboard(request, url, env);
    case "POST /account/revoke-grant":
      return revokeGrant(request, env);
    case "POST /account/revoke-session":
      return revokeSession(request, env);
    case "POST /account/password":
      return changePassword(request, env);
    default:
      return null;
  }
}

async function deviceLogin(request, env) {
  const body = await request.json().catch(() => null);
  const username = typeof body?.username === "string" ? body.username : "";
  const password = typeof body?.password === "string" ? body.password : "";
  const device = typeof body?.device === "string" ? body.device : "裝置";

  const account = new Account(env);
  if (!(await account.exists())) {
    return json({ error: "setup_required", message: "請先用瀏覽器打開伺服器網址建立帳號。" }, 409);
  }
  const verified = await account.verify(username, password);
  if (verified === null) {
    return json({ error: "invalid_credentials", message: "帳號或密碼不正確。" }, 401);
  }
  const { id, token } = await new Sessions(env).create("device", device);
  return json({ token, username: verified, sessionId: id });
}

async function deviceLogout(request, env) {
  const token = bearerToken(request);
  if (!token) return new Response("Missing token\n", { status: 401 });
  await new Sessions(env).revokeByToken(token);
  return new Response(null, { status: 204 });
}

async function setup(request, url, env) {
  const account = new Account(env);
  if (await account.exists()) return redirect("/account");

  const next = safeNext(url.searchParams.get("next"));
  if (request.method === "GET") return setupPage({ next });

  if (!isSameOrigin(request)) return errorPage();
  const data = await form(request);
  const username = field(data, "username").trim();
  const password = field(data, "password");
  const confirm = field(data, "confirm");
  const target = safeNext(field(data, "next") || next);

  const invalid = validateCredentials(username, password);
  if (invalid) return setupPage({ error: invalid, username, next: target });
  if (password !== confirm) {
    return setupPage({ error: "兩次輸入的密碼不一致。", username, next: target });
  }
  const created = await account.setup(username, password);
  if (!created) return redirect("/login");

  const session = await new Sessions(env).create("web", "瀏覽器");
  return redirect(target, { "Set-Cookie": sessionCookie(session.token, request) });
}

async function login(request, url, env) {
  const account = new Account(env);
  if (!(await account.exists())) return redirect("/setup");

  const next = safeNext(url.searchParams.get("next"));
  const sessions = new Sessions(env);
  if (request.method === "GET") {
    if ((await sessions.find(cookieToken(request), "web")) !== null) return redirect(next);
    return loginPage({ next });
  }

  if (!isSameOrigin(request)) return errorPage();
  const data = await form(request);
  const username = field(data, "username").trim();
  const password = field(data, "password");
  const target = safeNext(field(data, "next") || next);

  const verified = await account.verify(username, password);
  if (verified === null) {
    return loginPage({ error: "帳號或密碼不正確。", username, next: target });
  }
  const session = await sessions.create("web", "瀏覽器");
  return redirect(target, { "Set-Cookie": sessionCookie(session.token, request) });
}

async function logout(request, env) {
  if (!isSameOrigin(request)) return errorPage();
  await new Sessions(env).revokeByToken(cookieToken(request));
  return redirect("/login", { "Set-Cookie": clearSessionCookie(request) });
}

async function requireWebSession(request, env) {
  const account = await new Account(env).get();
  if (account === null) return { redirect: redirect("/setup") };
  const session = await new Sessions(env).find(cookieToken(request), "web");
  if (session === null) return { redirect: redirect("/login") };
  return { account, session };
}

async function dashboard(request, url, env, flash = {}) {
  const auth = await requireWebSession(request, env);
  if (auth.redirect) return auth.redirect;

  const [grants, devices] = await Promise.all([
    new Grants(env).list(),
    new Sessions(env).list("device"),
  ]);
  const notice = flash.notice ?? url.searchParams.get("notice") ?? "";
  return accountPage({
    username: auth.account.username,
    origin: url.origin,
    grants,
    devices,
    notice,
    error: flash.error ?? "",
  });
}

async function revokeGrant(request, env) {
  if (!isSameOrigin(request)) return errorPage();
  const auth = await requireWebSession(request, env);
  if (auth.redirect) return auth.redirect;
  const id = field(await form(request), "id");
  if (id) await new Grants(env).revoke(id);
  return redirect("/account?notice=grant_revoked");
}

async function revokeSession(request, env) {
  if (!isSameOrigin(request)) return errorPage();
  const auth = await requireWebSession(request, env);
  if (auth.redirect) return auth.redirect;
  const id = field(await form(request), "id");
  if (id) await new Sessions(env).revoke(id);
  return redirect("/account?notice=device_revoked");
}

async function changePassword(request, env) {
  if (!isSameOrigin(request)) return errorPage();
  const auth = await requireWebSession(request, env);
  if (auth.redirect) return auth.redirect;
  const data = await form(request);
  const current = field(data, "current");
  const next = field(data, "password");
  const confirm = field(data, "confirm");

  const invalid = validateCredentials(auth.account.username, next);
  if (invalid) return dashboard(request, new URL(request.url), env, { error: invalid });
  if (next !== confirm) {
    return dashboard(request, new URL(request.url), env, { error: "兩次輸入的新密碼不一致。" });
  }
  const ok = await new Account(env).changePassword(current, next);
  if (!ok) {
    return dashboard(request, new URL(request.url), env, { error: "目前密碼不正確。" });
  }
  return redirect("/account?notice=password_changed");
}
