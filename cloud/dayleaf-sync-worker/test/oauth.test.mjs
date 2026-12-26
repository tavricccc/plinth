import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";

import { UnauthorizedError } from "@modelcontextprotocol/sdk/client/auth.js";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { createTestHarness } from "wrangler";

import { Account, Sessions } from "../src/auth.mjs";
import { Grants } from "../src/grants.mjs";

const USER = "tavric";
const PASS = "correct-horse-battery";
const CALLBACK = "https://claude.ai/api/mcp/auth_callback";
const server = createTestHarness({
  workers: [
    {
      configPath: fileURLToPath(new URL("../wrangler.jsonc", import.meta.url)),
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

const authorize = (query, creds, headers = {}) =>
  fetch(`${origin}/oauth/authorize?${new URLSearchParams(query)}`, {
    redirect: "manual",
    headers,
    ...(creds !== undefined && { method: "POST", body: new URLSearchParams(creds) }),
  });

const location = (response) => new URL(response.headers.get("location"), origin);

const exchange = async (fields) => {
  const response = await fetch(`${origin}/oauth/token`, {
    method: "POST",
    body: new URLSearchParams(fields),
  });
  return { status: response.status, ...(await response.json()) };
};

async function approve(changes) {
  const query = await request(changes);
  const code = location(await authorize(query, { username: USER, password: PASS })).searchParams.get("code");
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

test("first visit redirects to single-owner setup and blocks second registration", async () => {
  const front = await fetch(`${origin}/`, { redirect: "manual" });
  assert.equal(front.status, 303);
  assert.equal(front.headers.get("location"), "/setup");

  const authBeforeSetup = await authorize(await request());
  assert.equal(authBeforeSetup.status, 303);
  assert.match(authBeforeSetup.headers.get("location"), /^\/setup\?next=/);

  const loginBeforeSetup = await fetch(`${origin}/v1/auth/login`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username: USER, password: PASS }),
  });
  assert.equal(loginBeforeSetup.status, 409);

  const tooShort = await fetch(`${origin}/setup`, {
    method: "POST",
    redirect: "manual",
    headers: { Origin: "null", "Sec-Fetch-Site": "same-origin" },
    body: new URLSearchParams({ username: USER, password: "123", confirm: "123" }),
  });
  assert.equal(tooShort.status, 400);

  const crossSite = await fetch(`${origin}/setup`, {
    method: "POST",
    redirect: "manual",
    headers: { Origin: "https://evil.example", "Sec-Fetch-Site": "cross-site" },
    body: new URLSearchParams({ username: USER, password: PASS, confirm: PASS }),
  });
  assert.equal(crossSite.status, 400);

  const created = await fetch(`${origin}/setup`, {
    method: "POST",
    redirect: "manual",
    body: new URLSearchParams({ username: USER, password: PASS, confirm: PASS }),
  });
  assert.equal(created.status, 303);
  assert.equal(created.headers.get("location"), "/account");
  assert.match(created.headers.get("set-cookie") ?? "", /dayleaf_session=/);

  // A second account can never be created.
  const second = await fetch(`${origin}/setup`, {
    method: "POST",
    redirect: "manual",
    body: new URLSearchParams({ username: "other", password: PASS, confirm: PASS }),
  });
  assert.equal(second.status, 303);
  assert.equal(second.headers.get("location"), "/account");
  assert.equal(await new Account(env).verify("other", PASS), null);
});

for (const [vault, redirect] of [
  ["default", CALLBACK],
  ["小說", "http://localhost:3118/callback"],
]) {
  test(`an MCP client signs in on its own with account credentials to ${vault}`, async () => {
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
      body: new URLSearchParams({ username: USER, password: PASS }),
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

test("the page names the agent and where it is, and requires valid account credentials", async () => {
  const { client_id } = await (await register([CALLBACK], "<b>Claude</b>")).json();
  const query = await request({ client_id });
  const shown = await authorize(query);
  assert.equal(shown.status, 200);
  assert.match(shown.headers.get("content-security-policy"), /frame-ancestors 'none'/);
  const html = await shown.text();
  assert.match(html, /claude\.ai/);
  assert.doesNotMatch(html, /<b>/);

  for (const wrong of [
    { username: "", password: "" },
    { username: USER, password: "wrong-password" },
    { username: "wrong", password: PASS },
  ]) {
    const refused = await authorize(query, wrong);
    assert.equal(refused.status, 403);
    assert.equal(refused.headers.get("location"), null);
  }
  const back = await authorize(query, { username: USER.toUpperCase(), password: PASS });
  assert.equal(back.status, 303);
  const { origin: host, pathname, searchParams } = location(back);
  assert.equal(host + pathname, CALLBACK);
  assert.equal(searchParams.get("state"), "a&b");
  assert.equal(searchParams.get("iss"), origin);

  // Subsequent consent with the web session cookie does not ask for the password again.
  const cookie = back.headers.get("set-cookie").split(";")[0];
  const signedInPage = await authorize(await request({ client_id }), undefined, { Cookie: cookie });
  assert.match(await signedInPage.text(), /name="mode" value="session"/);
  const oneClick = await authorize(await request({ client_id }), { mode: "session" }, { Cookie: cookie });
  assert.equal(oneClick.status, 303);
  assert.ok(location(oneClick).searchParams.get("code"));
});

test("the browser is only sent to registered addresses", async () => {
  for (const uri of ["http://evil.example/", "javascript:alert(1)", "https://a@b.example/", "https://a.example/#x", 1]) {
    assert.equal((await register([uri])).status, 400, String(uri));
  }
  assert.equal((await register([])).status, 400);
  assert.equal((await register([`https://a.example/${"x".repeat(5000)}`])).status, 400);

  for (const redirect_uri of ["https://evil.example/", `${CALLBACK}/x`, "https://claude.ai:444/api/mcp/auth_callback", ""]) {
    const refused = await authorize(await request({ redirect_uri }), { username: USER, password: PASS });
    assert.equal(refused.status, 400, redirect_uri);
    assert.equal(refused.headers.get("location"), null);
  }
  for (const client_id of ["", "e30", "nonsense"]) {
    assert.equal((await authorize(await request({ client_id }), { username: USER, password: PASS })).status, 400);
  }

  const { client_id } = await (await register(["http://localhost/callback"])).json();
  const local = (redirect_uri) => request({ client_id, redirect_uri });
  assert.equal((await authorize(await local("http://localhost:4321/callback"), { username: USER, password: PASS })).status, 303);
  assert.equal((await authorize(await local("http://localhost:4321/other"), { username: USER, password: PASS })).status, 400);
});

test("requests without PKCE or for another server are refused", async () => {
  for (const [changes, error] of [
    [{ response_type: "token" }, "unsupported_response_type"],
    [{ code_challenge: "" }, "invalid_request"],
    [{ code_challenge_method: "plain" }, "invalid_request"],
    [{ resource: "https://other.example/mcp" }, "invalid_target"],
  ]) {
    const { searchParams } = location(await authorize(await request(changes), { username: USER, password: PASS }));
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

test("device tokens cannot reach MCP, and MCP tokens cannot reach device sync", async () => {
  const { access_token, refresh_token } = await exchange(await approve());
  assert.equal((await ping(access_token)).status, 200);
  assert.equal((await ping(refresh_token)).status, 401);
  assert.equal((await ping(access_token, "/mcp?vault=other")).status, 401);
  assert.equal((await ping(access_token, "/v1/vaults/default/manifest.json")).status, 401);

  const loginRes = await fetch(`${origin}/v1/auth/login`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username: USER, password: PASS, device: "Windows" }),
  });
  assert.equal(loginRes.status, 200);
  const { token: deviceToken } = await loginRes.json();
  assert.equal((await ping(deviceToken, "/mcp")).status, 401);
  assert.equal(
    (await fetch(`${origin}/v1/vaults/default/manifest.json`, {
      headers: { Authorization: `Bearer ${deviceToken}` },
    })).status,
    200,
  );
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

test("owner can individually revoke an AI grant or device session from /account and via /oauth/revoke", async () => {
  const fields = await approve();
  const tokens = await exchange(fields);
  assert.equal((await ping(tokens.access_token)).status, 200);

  // Revoke via RFC 7009 endpoint
  const rev = await fetch(`${origin}/oauth/revoke`, {
    method: "POST",
    body: new URLSearchParams({ token: tokens.refresh_token }),
  });
  assert.equal(rev.status, 200);
  assert.equal((await ping(tokens.access_token)).status, 401);

  // Create another grant and device, sign in to /account, and revoke both individually
  const grant2 = await exchange(await approve());
  const devRes = await fetch(`${origin}/v1/auth/login`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username: USER, password: PASS, device: "iPhone" }),
  });
  const { token: devToken, sessionId } = await devRes.json();

  const webLogin = await fetch(`${origin}/login`, {
    method: "POST",
    redirect: "manual",
    body: new URLSearchParams({ username: USER, password: PASS }),
  });
  assert.equal(webLogin.status, 303);
  const cookie = webLogin.headers.get("set-cookie").split(";")[0];

  const dash = await fetch(`${origin}/account`, { headers: { Cookie: cookie } });
  assert.equal(dash.status, 200);
  const html = await dash.text();
  assert.match(html, /Claude/);
  assert.match(html, /iPhone/);

  const grants = await new Grants(env).list();
  const targetGrant = grants[0];
  await fetch(`${origin}/account/revoke-grant`, {
    method: "POST",
    redirect: "manual",
    headers: { Cookie: cookie },
    body: new URLSearchParams({ id: targetGrant.id }),
  });
  assert.equal((await ping(grant2.access_token)).status, 401);

  await fetch(`${origin}/account/revoke-session`, {
    method: "POST",
    redirect: "manual",
    headers: { Cookie: cookie },
    body: new URLSearchParams({ id: sessionId }),
  });
  assert.equal(
    (await fetch(`${origin}/v1/vaults/default/manifest.json`, {
      headers: { Authorization: `Bearer ${devToken}` },
    })).status,
    401,
  );
});

test("expired tokens and web sessions stop working and are cleaned up", async () => {
  const { access_token } = await exchange(await approve());
  await env.DB.prepare("UPDATE grant_tokens SET expires_at = 1 WHERE kind = 'access'").run();
  assert.equal((await ping(access_token)).status, 401);
  const count = async (table) => (await env.DB.prepare(`SELECT count(*) AS n FROM ${table}`).first()).n;
  await new Grants(env).collectGarbage();
  assert.ok((await count("grants")) > 0, "a grant with a refresh token stays");
  await new Grants(env).collectGarbage(Math.floor(Date.now() / 1000) + 91 * 86_400);
  assert.deepEqual([await count("grants"), await count("grant_tokens")], [0, 0]);

  await new Sessions(env).collectGarbage(Math.floor(Date.now() / 1000) + 8 * 86_400);
  const remainingWeb = (await env.DB.prepare("SELECT count(*) AS n FROM sessions WHERE kind = 'web'").first()).n;
  assert.equal(remainingWeb, 0);
});
