import { isAuthorized } from "./auth.mjs";
import { Grants } from "./grants.mjs";
import { handleMcp } from "./mcp.mjs";
import { challenge, handleOAuth, isGranted, vaultOf } from "./oauth.mjs";
import { Store } from "./store.mjs";
import { handleSync } from "./sync.mjs";

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname === "/") {
      return new Response("Plinth sync\n");
    }
    const signIn = await handleOAuth(request, env);
    if (signIn !== null) return signIn;

    // Agents that signed in may only use MCP; devices need an access token.
    const isMcp = url.pathname === "/mcp";
    const vault = vaultOf(url);
    if (
      !isAuthorized(request, env.PLINTH_API_TOKEN) &&
      !(isMcp && (await isGranted(request, env, vault)))
    ) {
      return new Response("Invalid or missing access token\n", {
        status: 401,
        headers: { "WWW-Authenticate": isMcp ? challenge(request) : "Bearer" },
      });
    }
    const store = new Store(env);
    if (isMcp) return handleMcp(request, store, vault);
    const match = url.pathname.match(/^\/v1\/vaults\/([\w-]{1,64})\/(.+)$/);
    return match
      ? handleSync(request, store, match[1], match[2], url.searchParams)
      : new Response("Not found\n", { status: 404 });
  },

  async scheduled(_event, env) {
    await new Store(env).collectGarbage();
    await new Grants(env).collectGarbage();
  },
};
