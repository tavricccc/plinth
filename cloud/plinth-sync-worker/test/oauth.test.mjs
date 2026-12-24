import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";

import { UnauthorizedError } from "@modelcontextprotocol/sdk/client/auth.js";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { createTestHarness } from "wrangler";

import { Grants } from "../src/grants.mjs";
import { handleOAuth, isGranted } from "../src/oauth.mjs";

const TOKEN = "test-token";
const CALLBACK = "https://claude.ai/api/mcp/auth_callback";
const server = createTestHarness({
  workers: [
    {
      configPath: fileURLToPath(new URL("../wrangler.jsonc", import.meta.url)),
      secrets: { PLINTH_API_TOKEN: `other, ${TOKEN}` },
    },
  ],
});
let origin;
let env;

before(async () => {
  origin = new URL((await server.listen()).url).origin;
  await server.getWorker().applyD1Migrations("DB");
  env = await server.getWorker().getEnv();
});
after(() => server.close());

const register = (redirect_uris, client_name = "Claude") =>
  fetch(`${origin}/oauth/register`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ client_name, redirect_uris }),
  });

const verifier = randomBytes(32).toString("base64url");
const S256 = createHash("sha256").update(verifier).digest("base64url");

/** Query of a valid authorization request, with `changes`. */
async function request(changes = {}) {
  const { client_id } = await (await register([CALLBACK])).json();
  return {
    response_type: "code",
    client_id,
    redirect_uri: CALLBACK,
    code_challenge: S256,
    code_challenge_method: "S256",
    state: "a&b",
    resource: `${origin}/mcp`,
    ...changes,
  };
}

const authorize = (query, token) =>
  fetch(`${origin}/oauth/authorize?${new URLSearchParams(query)}`, {
    redirect: "manual",
    ...(token !== undefined && { method: "POST", body: new URLSearchParams({ token }) }),
  });

const location = (response) => new URL(response.headers.get("location"));

const exchange = async (fields) => {
  const response = await fetch(`${origin}/oauth/token`, {
    method: "POST",
    body: new URLSearchParams(fields),
  });
  return { status: response.status, ...(await response.json()) };
};

async function approve(changes) {
  const query = await request(changes);
  const code = location(await authorize(query, TOKEN)).searchParams.get("code");
  const { client_id, redirect_uri } = query;
  return { grant_type: "authorization_code", code, client_id, redirect_uri, code_verifier: verifier };
}

const refreshing = ({ client_id }, { refresh_token }) => ({
  grant_type: "refresh_token",
  client_id,
  refresh_token,
});

const ping = (token, path = "/mcp") =>
  fetch(origin + path, {
    method: "POST",
    headers: { Authorization: `Bearer ${token}` },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "ping" }),
  });

for (const [vault, redirect] of [
  ["default", CALLBACK],
  ["小說", "http://localhost:3118/callback"],
]) {
  test(`an MCP client signs in on its own to ${vault}`, async () => {
    const target = new URL(vault === "default" ? "/mcp" : `/mcp?vault=${vault}`, origin);
    const saved = {};
    let page;
    const authProvider = {
      redirectUrl: redirect,
      clientMetadata: { client_name: "Claude", redirect_uris: [redirect] },
      clientInformation: () => saved.client,
      saveClientInformation: (client) => void (saved.client = client),
      tokens: () => saved.tokens,
      saveTokens: (tokens) => void (saved.tokens = tokens),
      codeVerifier: () => saved.verifier,
      saveCodeVerifier: (value) => void (saved.verifier = value),
      redirectToAuthorization: (url) => void (page = url),
    };
    const connect = async () => {
      const transport = new StreamableHTTPClientTransport(target, { authProvider });
      const client = new Client({ name: "test", version: "1" });
      return { transport, client, done: client.connect(transport) };
    };
    const first = await connect();
    await assert.rejects(first.done, UnauthorizedError);
    assert.equal(page.searchParams.get("resource"), target.href);
    const back = await fetch(page, {
      method: "POST",
      redirect: "manual",
      body: new URLSearchParams({ token: TOKEN }),
    });
    await first.transport.finishAuth(location(back).searchParams.get("code"));

    const second = await connect();
    await second.done;
    assert.equal((await second.client.listTools()).tools.length, 9);
    await second.client.close();

    // An access token that no longer works is renewed without the user.
    const old = saved.tokens;
    saved.tokens = { ...old, access_token: "expired" };
    const third = await connect();
    await third.done;
    assert.notEqual(saved.tokens.refresh_token, old.refresh_token);
    await third.client.close();
  });
}

test("the page names the agent and where it is, and needs a valid access token", async () => {
  const { client_id } = await (await register([CALLBACK], "<b>Claude</b>")).json();
  const query = await request({ client_id });
  const shown = await authorize(query);
  assert.equal(shown.status, 200);
  assert.match(shown.headers.get("content-security-policy"), /frame-ancestors 'none'/);
  const html = await shown.text();
  assert.match(html, /claude\.ai/);
  assert.doesNotMatch(html, /<b>/);

  for (const wrong of ["", "wrong", `other, ${TOKEN}`]) {
    const refused = await authorize(query, wrong);
    assert.equal(refused.status, 403);
    assert.equal(refused.headers.get("location"), null);
  }
  const back = await authorize(query, TOKEN);
  assert.equal(back.status, 303);
  const { origin: host, pathname, searchParams } = location(back);
  assert.equal(host + pathname, CALLBACK);
  assert.equal(searchParams.get("state"), "a&b");
  assert.equal(searchParams.get("iss"), origin);
});

test("the browser is only sent to registered addresses", async () => {
  for (const uri of ["http://evil.example/", "javascript:alert(1)", "https://a@b.example/", "https://a.example/#x", 1]) {
    assert.equal((await register([uri])).status, 400, String(uri));
  }
  assert.equal((await register([])).status, 400);
  assert.equal((await register([`https://a.example/${"x".repeat(5000)}`])).status, 400);

  for (const redirect_uri of ["https://evil.example/", `${CALLBACK}/x`, "https://claude.ai:444/api/mcp/auth_callback", ""]) {
    const refused = await authorize(await request({ redirect_uri }), TOKEN);
    assert.equal(refused.status, 400, redirect_uri);
    assert.equal(refused.headers.get("location"), null);
  }
  for (const client_id of ["", "e30", "nonsense"]) {
    assert.equal((await authorize(await request({ client_id }), TOKEN)).status, 400);
  }

  const { client_id } = await (await register(["http://localhost/callback"])).json();
  const local = (redirect_uri) => request({ client_id, redirect_uri });
  assert.equal((await authorize(await local("http://localhost:4321/callback"), TOKEN)).status, 303);
  assert.equal((await authorize(await local("http://localhost:4321/other"), TOKEN)).status, 400);
});

test("requests without PKCE or for another server are refused", async () => {
  for (const [changes, error] of [
    [{ response_type: "token" }, "unsupported_response_type"],
    [{ code_challenge: "" }, "invalid_request"],
    [{ code_challenge_method: "plain" }, "invalid_request"],
    [{ resource: "https://other.example/mcp" }, "invalid_target"],
  ]) {
    const { searchParams } = location(await authorize(await request(changes), TOKEN));
    assert.equal(searchParams.get("error"), error);
    assert.equal(searchParams.get("code"), null);
  }
});

test("a code works once, and only for the agent that asked for it", async () => {
  const fields = await approve();
  const { client_id: other } = await (await register([CALLBACK], "Other")).json();
  for (const wrong of [
    { code_verifier: "wrong" },
    { client_id: other },
    { redirect_uri: "https://claude.ai/" },
    { code: "" },
  ]) {
    assert.equal((await exchange({ ...fields, ...wrong })).error, "invalid_grant");
  }
  assert.equal((await exchange({ ...fields, grant_type: "password" })).error, "unsupported_grant_type");

  const tokens = await exchange(fields);
  assert.equal(tokens.status, 200);
  assert.equal((await ping(tokens.access_token)).status, 200);
  assert.equal((await exchange(fields)).error, "invalid_grant");
  assert.equal((await ping(tokens.access_token)).status, 401, "a stolen code ends the sign-in");
});

test("an agent reaches only the MCP address the user approved", async () => {
  const { access_token, refresh_token } = await exchange(await approve());
  assert.equal((await ping(access_token)).status, 200);
  assert.equal((await ping(refresh_token)).status, 401);
  assert.equal((await ping(access_token, "/mcp?vault=other")).status, 401);
  assert.equal((await ping(access_token, "/v1/vaults/default/manifest.json")).status, 401);
});

test("a refresh token can be retried at once, but ends the sign-in when it is used later", async () => {
  const fields = await approve();
  const first = await exchange(fields);
  const refresh = refreshing(fields, first);
  assert.equal((await exchange({ ...refresh, client_id: "x" })).error, "invalid_grant");
  const second = await exchange(refresh);
  assert.equal(second.status, 200);
  assert.equal((await exchange(refresh)).status, 200);

  await env.DB.prepare("UPDATE grant_tokens SET spent_at = spent_at - 120").run();
  assert.equal((await exchange(refresh)).error, "invalid_grant");
  assert.equal((await ping(second.access_token)).status, 401);
  assert.equal((await exchange(refreshing(fields, second))).error, "invalid_grant");
});

test("replacing the access token ends the sign-ins that used it", async () => {
  const fields = await approve();
  const tokens = await exchange(fields);
  const agent = new Request(`${origin}/mcp`, {
    headers: { Authorization: `Bearer ${tokens.access_token}` },
  });
  const replaced = { DB: env.DB, PLINTH_API_TOKEN: "other" };
  const kept = { DB: env.DB, PLINTH_API_TOKEN: `${TOKEN},new` };
  assert.equal(await isGranted(agent, kept, "default"), true);
  assert.equal(await isGranted(agent, replaced, "default"), false);
  const refresh = new Request(`${origin}/oauth/token`, {
    method: "POST",
    body: new URLSearchParams(refreshing(fields, tokens)),
  });
  assert.equal((await handleOAuth(refresh, replaced)).status, 400);
});

test("expired tokens stop working and are cleaned up", async () => {
  const { access_token } = await exchange(await approve());
  await env.DB.prepare("UPDATE grant_tokens SET expires_at = 1 WHERE kind = 'access'").run();
  assert.equal((await ping(access_token)).status, 401);
  const count = async (table) => (await env.DB.prepare(`SELECT count(*) AS n FROM ${table}`).first()).n;
  await new Grants(env).collectGarbage();
  assert.ok((await count("grants")) > 0, "a grant with a refresh token stays");
  await new Grants(env).collectGarbage(Math.floor(Date.now() / 1000) + 91 * 86_400);
  assert.deepEqual([await count("grants"), await count("grant_tokens")], [0, 0]);
});
