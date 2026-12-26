import { handleAccount } from "./account.mjs";
import { Account, Sessions, cookieToken, isDeviceAuthorized, isSameOrigin } from "./auth.mjs";
import { Grants } from "./grants.mjs";
import { handleMcp } from "./mcp.mjs";
import { challenge, handleOAuth, isGranted, vaultOf } from "./oauth.mjs";
import { Store } from "./store.mjs";
import { handleSync } from "./sync.mjs";
import { handleWeb } from "./web.mjs";

const APP_CSP =
  "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self'; connect-src 'self'; manifest-src 'self'; worker-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

const redirect = (location) =>
  new Response(null, { status: 303, headers: { Location: location, "Cache-Control": "no-store" } });

async function serveApp(request, env) {
  if (!(await new Account(env).exists())) return redirect("/setup");
  const session = await new Sessions(env).find(cookieToken(request), "web");
  if (session === null) return redirect("/login?next=/");
  if (!env.ASSETS) {
    return new Response("Dayleaf web app assets are not configured\n", { status: 500 });
  }
  const asset = await env.ASSETS.fetch(request);
  const headers = new Headers(asset.headers);
  headers.set("Content-Security-Policy", APP_CSP);
  headers.set("Cache-Control", "no-store");
  headers.set("X-Frame-Options", "DENY");
  headers.set("X-Content-Type-Options", "nosniff");
  return new Response(asset.body, { status: asset.status, headers });
}

export default {
  async fetch(request, env) {
    const account = await handleAccount(request, env);
    if (account !== null) return account;

    const signIn = await handleOAuth(request, env);
    if (signIn !== null) return signIn;

    const url = new URL(request.url);
    if ((request.method === "GET" || request.method === "HEAD") && (url.pathname === "/" || url.pathname === "/index.html")) {
      return serveApp(request, env);
    }

    const isMcp = url.pathname === "/mcp";
    const vault = vaultOf(url);

    // MCP only accepts OAuth tokens.
    if (isMcp) {
      if (!(await isGranted(request, env, vault))) {
        return new Response("Unauthorized\n", {
          status: 401,
          headers: { "WWW-Authenticate": challenge(request) },
        });
      }
      return handleMcp(request, new Store(env), vault, {
        timeZone: env.TIME_ZONE || "Asia/Taipei",
      });
    }

    // /v1/vaults/... accepts either a device bearer token or a web session cookie.
    const deviceOk = await isDeviceAuthorized(request, env);
    let cookieOk = false;
    if (!deviceOk) {
      const session = await new Sessions(env).find(cookieToken(request), "web");
      cookieOk = session !== null;
    }
    if (!deviceOk && !cookieOk) {
      return new Response("Invalid or missing session token\n", {
        status: 401,
        headers: { "WWW-Authenticate": "Bearer" },
      });
    }
    if (cookieOk && request.method !== "GET" && request.method !== "HEAD" && !isSameOrigin(request)) {
      return new Response("Cross-origin request denied\n", { status: 403 });
    }

    const match = url.pathname.match(/^\/v1\/vaults\/([\w-]{1,64})\/(.+)$/);
    if (!match) return new Response("Not found\n", { status: 404 });

    const store = new Store(env);
    const web = await handleWeb(request, store, match[1], match[2], url.searchParams);
    if (web !== null) return web;
    return handleSync(request, store, match[1], match[2], url.searchParams);
  },

  async scheduled(_event, env) {
    await new Store(env).collectGarbage();
    await new Grants(env).collectGarbage();
    await new Sessions(env).collectGarbage();
  },
};
