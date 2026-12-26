import { handleAccount } from "./account.mjs";
import { Sessions, isDeviceAuthorized } from "./auth.mjs";
import { Grants } from "./grants.mjs";
import { handleMcp } from "./mcp.mjs";
import { challenge, handleOAuth, isGranted, vaultOf } from "./oauth.mjs";
import { Store } from "./store.mjs";
import { handleSync } from "./sync.mjs";

export default {
  async fetch(request, env) {
    const account = await handleAccount(request, env);
    if (account !== null) return account;

    const signIn = await handleOAuth(request, env);
    if (signIn !== null) return signIn;

    const url = new URL(request.url);
    const isMcp = url.pathname === "/mcp";
    const vault = vaultOf(url);

    // MCP only accepts OAuth tokens; device sync only accepts signed-in device session tokens.
    if (isMcp) {
      if (!(await isGranted(request, env, vault))) {
        return new Response("Unauthorized\n", {
          status: 401,
          headers: { "WWW-Authenticate": challenge(request) },
        });
      }
      return handleMcp(request, new Store(env), vault);
    }

    if (!(await isDeviceAuthorized(request, env))) {
      return new Response("Invalid or missing session token\n", {
        status: 401,
        headers: { "WWW-Authenticate": "Bearer" },
      });
    }
    const store = new Store(env);
    const match = url.pathname.match(/^\/v1\/vaults\/([\w-]{1,64})\/(.+)$/);
    return match
      ? handleSync(request, store, match[1], match[2], url.searchParams)
      : new Response("Not found\n", { status: 404 });
  },

  async scheduled(_event, env) {
    await new Store(env).collectGarbage();
    await new Grants(env).collectGarbage();
    await new Sessions(env).collectGarbage();
  },
};
