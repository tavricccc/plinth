import { isAuthorized } from "./auth.mjs";
import { handleMcp } from "./mcp.mjs";
import { Store } from "./store.mjs";
import { handleSync } from "./sync.mjs";

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname === "/") {
      return new Response("Plinth sync\n");
    }
    if (!isAuthorized(request, env.PLINTH_API_TOKEN)) {
      return new Response("Invalid or missing access token\n", {
        status: 401,
        headers: { "WWW-Authenticate": "Bearer" },
      });
    }
    const store = new Store(env);
    if (url.pathname === "/mcp") {
      return handleMcp(request, store, url.searchParams.get("vault") ?? "default");
    }
    const match = url.pathname.match(/^\/v1\/vaults\/([\w-]{1,64})\/(.+)$/);
    return match
      ? handleSync(request, store, match[1], match[2], url.searchParams)
      : new Response("Not found\n", { status: 404 });
  },

  async scheduled(_event, env) {
    await new Store(env).collectGarbage();
  },
};
