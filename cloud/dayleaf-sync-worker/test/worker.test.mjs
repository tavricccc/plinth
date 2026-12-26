import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";

import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { createTestHarness } from "wrangler";

import { Store } from "../src/store.mjs";

const USER = "tavric";
const PASS = "worker-test-password";
const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
const sha = (data) => createHash("sha256").update(data).digest("hex");

/** The worker as it is deployed, and one without the optional bucket. */
const server = createTestHarness({
  workers: [
    {
      configPath: path("../wrangler.jsonc"),
    },
  ],
});
const plain = createTestHarness({
  workers: [
    {
      config: {
        name: "without-bucket",
        main: path("../src/index.mjs"),
        compatibility_date: "2026-12-01",
        compatibility_flags: ["nodejs_compat"],
        d1_databases: [
          { binding: "DB", database_id: "test", migrations_dir: path("../migrations") },
        ],
      },
    },
  ],
});
let url;
let plainUrl;
let deviceToken;
let plainDeviceToken;

async function setupAndLogin(base) {
  await fetch(new URL("/setup", base), {
    method: "POST",
    redirect: "manual",
    body: new URLSearchParams({ username: USER, password: PASS, confirm: PASS }),
  });
  const res = await fetch(new URL("/v1/auth/login", base), {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username: USER, password: PASS, device: "TestDevice" }),
  });
  const { token } = await res.json();
  return token;
}

before(async () => {
  ({ url } = await server.listen());
  ({ url: plainUrl } = await plain.listen());
  await server.getWorker().applyD1Migrations("DB");
  await plain.getWorker().applyD1Migrations("DB");
  deviceToken = await setupAndLogin(url);
  plainDeviceToken = await setupAndLogin(plainUrl);
});
after(() => Promise.all([server.close(), plain.close()]));

const authFor = (base) => ({
  Authorization: `Bearer ${base === plainUrl ? plainDeviceToken : deviceToken}`,
});

const call = (method, key, { base = url, body, headers } = {}) =>
  fetch(new URL(`/v1/vaults/${key}`, base), {
    method,
    body,
    headers: { ...authFor(base), ...headers },
  });

/** Uploads `files` as the next manifest the way the sync engine does. */
async function push(vault, files, { ifMatch, base } = {}) {
  const etag = ifMatch ?? (await call("GET", `${vault}/manifest.json`, { base })).headers.get("etag");
  const manifest = { version: 1, files: {} };
  for (const [name, data] of Object.entries(files)) {
    const put = await call("PUT", `${vault}/objects/${sha(data)}.bin`, { base, body: data });
    if (put.status !== 201) return put;
    manifest.files[name] = { blobHash: sha(data), size: data.length, modifiedUnix: 1_700_000_000 };
  }
  return call("PUT", `${vault}/manifest.json`, {
    base,
    body: JSON.stringify(manifest),
    headers: { "If-Match": etag },
  });
}

const pull = async (vault) => (await call("GET", `${vault}/manifest.json`)).json();

/** Signs an MCP client in via OAuth 2.1 for `vault`. */
async function agent(vault) {
  const redirect = "https://claude.ai/api/mcp/auth_callback";
  const reg = await (
    await fetch(new URL("/oauth/register", url), {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ client_name: "TestAgent", redirect_uris: [redirect] }),
    })
  ).json();
  const verifier = randomBytes(32).toString("base64url");
  const challenge = createHash("sha256").update(verifier).digest("base64url");
  const target = new URL(`/mcp?vault=${vault}`, url).href;
  const authUrl = new URL("/oauth/authorize", url);
  authUrl.search = new URLSearchParams({
    response_type: "code",
    client_id: reg.client_id,
    redirect_uri: redirect,
    code_challenge: challenge,
    code_challenge_method: "S256",
    resource: target,
  }).toString();
  const approved = await fetch(authUrl, {
    method: "POST",
    redirect: "manual",
    body: new URLSearchParams({ username: USER, password: PASS }),
  });
  const code = new URL(approved.headers.get("location")).searchParams.get("code");
  const { access_token } = await (
    await fetch(new URL("/oauth/token", url), {
      method: "POST",
      body: new URLSearchParams({
        grant_type: "authorization_code",
        code,
        client_id: reg.client_id,
        redirect_uri: redirect,
        code_verifier: verifier,
      }),
    })
  ).json();

  const client = new Client({ name: "test", version: "1" });
  await client.connect(
    new StreamableHTTPClientTransport(new URL(target), {
      requestInit: { headers: { Authorization: `Bearer ${access_token}` } },
    }),
  );
  const tool = async (name, args = {}) => {
    const { content, isError } = await client.callTool({ name, arguments: args });
    if (isError) throw new Error(content[0].text);
    const about = JSON.parse(content[0].text);
    return content[1] ? { ...about, text: content[1].text } : about;
  };
  return { client, tool };
}

test("every protected route requires its own session or OAuth token", async () => {
  for (const route of ["/mcp", "/v1/vaults/default/manifest.json", "/elsewhere"]) {
    const statuses = [];
    for (const Authorization of [undefined, "Bearer wrong", "Bearer", "Basic !!", deviceToken]) {
      const headers = Authorization ? { Authorization } : {};
      statuses.push((await fetch(new URL(route, url), { headers })).status);
    }
    assert.deepEqual(statuses, [401, 401, 401, 401, 401]);
  }
  // Device logout immediately invalidates the device token.
  const tempRes = await fetch(new URL("/v1/auth/login", url), {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username: USER, password: PASS, device: "Temp" }),
  });
  const { token: tempToken } = await tempRes.json();
  const manifest = new URL("/v1/vaults/default/manifest.json", url);
  assert.equal((await fetch(manifest, { headers: { Authorization: `Bearer ${tempToken}` } })).status, 200);
  assert.equal(
    (await fetch(new URL("/v1/auth/logout", url), {
      method: "POST",
      headers: { Authorization: `Bearer ${tempToken}` },
    })).status,
    204,
  );
  assert.equal((await fetch(manifest, { headers: { Authorization: `Bearer ${tempToken}` } })).status, 401);
});

test("unchanged vaults send no manifest and edits invalidate the tag", async () => {
  const key = "conditional/manifest.json";
  const check = (tag) => call("GET", key, { headers: { "If-None-Match": tag } });
  assert.equal((await check('"0"')).status, 304);
  await push("conditional", { "a.md": "a" });
  const fresh = await check('"0"');
  assert.equal(fresh.status, 200);
  const tag = fresh.headers.get("etag");
  const cached = await check(tag);
  assert.equal(cached.status, 304);
  assert.equal(await cached.text(), "");
  await push("conditional", { "a.md": "b" });
  assert.equal((await check(tag)).status, 200);
});

test("a mismatched upload leaves no orphan blob", async () => {
  const data = "wrong object";
  assert.equal((await call("PUT", `invalid/objects/${sha("other")}.bin`, { body: data })).status, 400);
  assert.equal((await call("HEAD", `invalid/objects/${sha(data)}.bin`)).status, 404);
});

test("text, images and empty files come back byte for byte", async () => {
  const files = {
    "筆記/貓.md": Buffer.from("\uFEFF# 貓\r\n\r\n🐈\r\n"),
    "assets/cat.png": Buffer.from([0x89, 0x50, 0, 255, 254, 10]),
    "empty.md": Buffer.alloc(0),
  };
  assert.equal((await push("bytes", files)).status, 204);
  const manifest = await pull("bytes");
  assert.deepEqual(Object.keys(manifest.files).sort(), Object.keys(files).sort());
  for (const [name, data] of Object.entries(files)) {
    const { blobHash, size } = manifest.files[name];
    const body = await call("GET", `bytes/objects/${blobHash}.bin`);
    assert.deepEqual(Buffer.from(await body.arrayBuffer()), data, name);
    assert.equal(size, data.length);
    assert.equal((await call("HEAD", `bytes/objects/${blobHash}.bin`)).status, 200);
  }
  assert.equal((await call("HEAD", `bytes/objects/${sha("missing")}.bin`)).status, 404);
});

test("R2 is only needed for large attachments", async () => {
  const base = plainUrl;
  const image = Buffer.from([1, 0, 2]);
  assert.equal((await push("v", { "a.png": image }, { base })).status, 204);
  const stored = await call("GET", `v/objects/${sha(image)}.bin`, { base });
  assert.deepEqual(Buffer.from(await stored.arrayBuffer()), image);
  const large = Buffer.alloc(1_500_000);
  assert.equal((await push("v", { "b.png": large }, { base })).status, 413);
  assert.equal((await push("large", { "b.png": large })).status, 204);
});

test("only one of two simultaneous writers wins and nothing is half written", async () => {
  await push("race", { "a.md": "1" });
  const results = await Promise.all(
    ["2", "3", "4", "5"].map((text) => push("race", { "a.md": text, "b.md": text }, { ifMatch: '"1"' })),
  );
  assert.deepEqual(results.map((r) => r.status).sort(), [204, 412, 412, 412]);
  const { files } = await pull("race");
  assert.equal(files["a.md"].blobHash, files["b.md"].blobHash);
});

test("a manifest is refused unless it is safe, based on a version and fully uploaded", async () => {
  const entry = (hash) => ({ blobHash: hash, size: 1, modifiedUnix: 1 });
  const put = async (files, headers = { "If-Match": '"0"' }) =>
    (await call("PUT", "strict/manifest.json", { body: JSON.stringify({ version: 1, files }), headers })).status;
  assert.equal(await put({ "a.md": entry(sha("never uploaded")) }), 409);
  assert.equal(await put({ "../a.md": entry(sha("x")) }), 400);
  assert.equal(await put({ "a:b.md": entry(sha("x")) }), 400);
  assert.equal(await put({ "a.md": entry("nope") }), 400);
  assert.equal(await put({}, {}), 428);
  const wrong = await call("PUT", `strict/objects/${sha("a")}.bin`, { body: "b" });
  assert.equal(wrong.status, 400);
  assert.deepEqual((await pull("strict")).files, {});
});

test("an unchanged manifest does not create a version", async () => {
  await push("same", { "a.md": "1" });
  const again = await push("same", { "a.md": "1" });
  assert.equal(again.headers.get("etag"), '"1"');
});

test("an agent finds, reads and changes notes that devices then receive", async () => {
  await push("agent", {
    "日記/今天.md": "---\ntitle: 十二月\n---\n今天餵貓。\n",
    "fiction.md": "```\n# not a title\n```\n# Draft\r\n\r\nThe cat sat.\r\n",
    "assets/cat.png": Buffer.from([0, 1]),
  });
  const { client, tool } = await agent("agent");
  assert.equal((await client.listTools()).tools.length, 17);

  const { notes } = await tool("list_notes");
  assert.deepEqual(notes.map((n) => n.title).sort(), ["Draft", "十二月"]);
  assert.deepEqual((await tool("list_notes", { limit: 1 })).next_offset, 1);
  assert.equal((await tool("list_notes", { folder: "日記" })).notes.length, 1);

  const found = await tool("search_notes", { query: "餵貓" });
  assert.deepEqual(found.notes[0].matches, [{ line: 4, text: "今天餵貓。" }]);
  assert.equal((await tool("search_notes", { query: "CAT draft" })).notes[0].path, "fiction.md");
  assert.equal((await tool("search_notes", { query: "100%" })).notes.length, 0);

  await tool("edit_note", { path: "fiction.md", old_text: "Draft\n\nThe cat", new_text: "Draft\n\nMy cat" });
  await tool("append_note", { path: "fiction.md", content: "It slept." });
  const note = await tool("read_note", { path: "fiction.md" });
  assert.match(note.text, /# Draft\n\nMy cat sat\.\nIt slept\.\n$/);
  const { files } = await pull("agent");
  const raw = await (await call("GET", `agent/objects/${files["fiction.md"].blobHash}.bin`)).text();
  assert.match(raw, /My cat sat\.\r\nIt slept\.\r\n$/);

  await assert.rejects(tool("edit_note", { path: "fiction.md", old_text: "dog", new_text: "" }), /not found/);
  await assert.rejects(tool("edit_note", { path: "fiction.md", old_text: "t", new_text: "" }), /more than once/);
  await assert.rejects(
    tool("update_note", { path: "fiction.md", content: "x", sha256: sha("old") }),
    /changed since/,
  );
  await assert.rejects(tool("read_note", { path: "missing.md" }), /no note/);

  await tool("create_note", { path: "收件匣/點子", content: "# 點子\n" });
  await assert.rejects(tool("create_note", { path: "FICTION.md", content: "" }), /already exists/);
  for (const bad of ["../x", "a:b", "x.sync-conflict-1", ".git/x", "con", " "]) {
    await assert.rejects(tool("create_note", { path: bad, content: "" }), /not a usable/, bad);
  }
  await tool("move_note", { path: "收件匣/點子.md", new_path: "專案/點子.md" });
  await tool("move_note", { path: "fiction.md", new_path: "Fiction.md" });
  assert.deepEqual(Object.keys((await pull("agent")).files).sort(), [
    "Fiction.md",
    "assets/cat.png",
    "專案/點子.md",
    "日記/今天.md",
  ].sort());

  const { versions } = await tool("note_history", { path: "fiction.md" });
  assert.deepEqual(versions.map((v) => v.by), ["agent", "agent", "agent", "device"]);
  assert.equal(versions[0].deleted, true);
  const first = await tool("read_note", { path: "fiction.md", version: versions.at(-1).version });
  assert.match(first.text, /The cat sat\.\n$/);
  await client.close();
});

test("a device reads the versions of a note and their text", async () => {
  const note = "日記/貓 & 狗.md";
  const history = (vault, query) => call("GET", `${vault}/history?${new URLSearchParams(query)}`);
  await push("history", { [note]: "\uFEFF一\r\n", "other.md": "other" });
  await push("history", { [note]: "二\n", "other.md": "other" });
  await push("history", { "other.md": "other", "p.png": Buffer.from([0, 1]) });

  const list = await history("history", { path: note });
  assert.equal(list.status, 200);
  assert.equal(list.headers.get("cache-control"), "no-store");
  const { versions } = await list.json();
  assert.deepEqual(versions.map((v) => [v.version, v.sha256]), [
    [3, null],
    [2, sha("二\n")],
    [1, sha("\uFEFF一\r\n")],
  ]);
  assert.equal(versions[1].author, "sync");
  assert.equal(versions[1].size, 4);
  assert.ok(Math.abs(versions[1].at - Date.now() / 1000) < 60);

  const first = await history("history", { path: note, version: 1 });
  assert.deepEqual(Buffer.from(await first.arrayBuffer()), Buffer.from("\uFEFF一\r\n"));
  for (const version of [3, 9]) {
    assert.equal((await history("history", { path: note, version })).status, 404);
  }
  assert.equal((await history("history", { path: "p.png", version: 3 })).status, 404);
  assert.deepEqual(await (await history("history", { path: "none.md" })).json(), { versions: [] });
  assert.deepEqual(await (await history("elsewhere", { path: note })).json(), { versions: [] });
  for (const query of [{}, { path: "../x" }, { path: note, version: "1 OR 1" }, { path: note, version: "0" }]) {
    assert.equal((await history("history", query)).status, 400, JSON.stringify(query));
  }
  const target = new URL(`/v1/vaults/history/history?path=other.md`, url);
  assert.equal((await fetch(target)).status, 401);
  assert.equal((await fetch(target, { method: "PUT", headers: authFor(url), body: "" })).status, 405);
});

test("agents that write at the same time both succeed", async () => {
  await push("busy", { "log.md": "start\n" });
  const { client, tool } = await agent("busy");
  await Promise.all(["a", "b", "c"].map((content) => tool("append_note", { path: "log.md", content })));
  const { text } = await tool("read_note", { path: "log.md" });
  assert.deepEqual(text.trim().split("\n").sort(), ["a", "b", "c", "start"]);
  await client.close();
});

test("long notes are read in parts", async () => {
  const body = "字".repeat(60_000);
  await push("long", { "novel.md": body });
  const { client, tool } = await agent("long");
  const first = await tool("read_note", { path: "novel.md" });
  const second = await tool("read_note", { path: "novel.md", offset: first.next_offset });
  assert.equal(first.text + second.text, body);
  assert.equal(second.next_offset, undefined);
  await client.close();
});

test("cleanup removes old history but never current notes", async () => {
  await push("gc", { "a.md": "gc old", "img.bin": Buffer.from([0, 7]) });
  await push("gc", { "a.md": "gc new" });
  const env = await server.getWorker().getEnv();
  const store = new Store(env);
  const days = (n) => Math.floor(Date.now() / 1000) + n * 86_400;
  const exists = async (data) => (await store.blob(sha(data))) !== null;

  await store.collectGarbage(days(30));
  assert.ok(await exists("gc old"), "history is kept for 90 days");
  await store.collectGarbage(days(91));
  assert.equal(await exists("gc old"), false);
  assert.equal(await exists(Buffer.from([0, 7])), false);
  assert.deepEqual((await env.BLOBS.list({ prefix: sha(Buffer.from([0, 7])) })).objects, []);
  assert.ok(await exists("gc new"));
  assert.equal(await store.version("gc"), 2);
  assert.equal((await push("gc", { "a.md": "gc newer" })).headers.get("etag"), '"3"');
});

test("purging a deleted note clears its history, restoring it does not", async () => {
  const env = await server.getWorker().getEnv();
  const store = new Store(env);
  const exists = async (data) => (await store.blob(sha(data))) !== null;
  const versions = async (path) => (await store.history("purge", path, 50)).length;
  const picture = Buffer.from([9, 0, 9]);
  const trash = ".dayleaf/trash/1-a";
  const keep = { "keep.md": "purge keep" };

  await push("purge", { ...keep, "draft.md": "purge first" });
  await push("purge", { ...keep, "draft.md": "purge second" });
  await push("purge", { ...keep, "note.md": "purge second", "p.png": picture });
  await push("purge", { ...keep, "note.md": "purge third", "p.png": picture });
  const { client, tool } = await agent("purge");
  // Edited and deleted between two syncs.
  await push("purge", { ...keep, [`${trash}/note.md`]: "purge last", [`${trash}/p.png`]: picture });
  assert.equal((await tool("search_notes", { query: "purge last" })).notes.length, 0);
  assert.equal((await tool("list_notes")).notes.length, 1);
  await client.close();

  // Restored under another name because the old one is taken.
  await push("purge", { ...keep, "note.md": "purge new", "note 2.md": "purge last", "p.png": picture });
  assert.ok(await exists("purge third"));
  assert.ok((await versions("draft.md")) > 0);

  await push("purge", { ...keep, "note.md": "purge new", ".dayleaf/trash/2-b/note 2.md": "purge last" });
  await push("purge", { ...keep, "note.md": "purge new" });
  assert.equal(await exists("purge last"), false);
  assert.ok(await exists("purge new"));

  await push("purge", { ...keep, ".dayleaf/trash/3-c/note.md": "purge new", ".dayleaf/trash/3-c/p.png": picture });
  await push("purge", { ...keep, "note.md": "purge again", ".dayleaf/trash/3-c/note.md": "purge new", ".dayleaf/trash/3-c/p.png": picture });
  await push("purge", { ...keep, "note.md": "purge again" });
  for (const text of ["purge first", "purge second", "purge third", "purge new", picture]) {
    assert.equal(await exists(text), false, String(text));
  }
  assert.deepEqual((await env.BLOBS.list({ prefix: sha(picture) })).objects, []);
  assert.equal(await versions("draft.md"), 0);
  assert.equal(await versions("note.md"), 1, "the newer note keeps its history");
  assert.equal(await versions("keep.md"), 1);
  assert.ok(await exists("purge again"));
});

test("a manifest that is not complete never deletes anything", async () => {
  await push("whole", { "a.md": "whole" });
  const whole = JSON.stringify(await pull("whole"));
  const bad = ["", "{}", "null", "[]", '{"version":1}', '{"version":1,"files":[]}', whole.slice(0, -2)];
  for (const body of bad) {
    const put = await call("PUT", "whole/manifest.json", { body, headers: { "If-Match": '"1"' } });
    assert.equal(put.status, 400, body);
  }
  assert.equal(JSON.stringify(await pull("whole")), whole);
  assert.equal((await push("whole", {})).status, 204);
  assert.deepEqual((await pull("whole")).files, {});
});

test("a path is never both a file and a folder", async () => {
  await push("paths", { "日記.md": "a", "Folder.md/b.md": "b" });
  const { client, tool } = await agent("paths");
  for (const path of ["日記.md/今天.md", "folder.md"]) {
    await assert.rejects(tool("create_note", { path, content: "" }), /already exists/, path);
  }
  await tool("move_note", { path: "日記.md", new_path: "日記.md/今天.md" });
  assert.equal((await push("paths", { "x.md": "1", "x.md/y.md": "2" })).status, 400);
  await client.close();
});

test("uploading a file again survives the cleanup of its old copy", async () => {
  const env = await server.getWorker().getEnv();
  const data = new Uint8Array([0, 1, 2]);
  const key = await new Store(env).putBlob(data);
  await new Store(env).putBlob(data);
  assert.equal((await env.BLOBS.list({ prefix: key })).objects.length, 1, "no second copy is kept");
  // The other device uploads after the cleanup has removed the row, but before it empties the bucket.
  let again;
  const BLOBS = {
    delete: async (keys) => {
      again = await new Store(env).putBlob(data);
      await env.BLOBS.delete(keys);
    },
  };
  await new Store({ DB: env.DB, BLOBS }).collectGarbage(Math.floor(Date.now() / 1000) + 8 * 86_400);
  assert.equal(again, key);
  assert.notEqual(await new Store(env).blob(key), null);
});
