import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";

import { createTestHarness } from "wrangler";

import { Store } from "../src/store.mjs";
import { callTool, TOOLS } from "../src/tools.mjs";

const USER = "tavric";
const PASS = "web-test-password";
const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
const sha = (data) => createHash("sha256").update(data).digest("hex");

const server = createTestHarness({
  workers: [{ configPath: path("../wrangler.jsonc") }],
});

let url;
let cookie;

before(async () => {
  ({ url } = await server.listen());
  await server.getWorker().applyD1Migrations("DB");
  const setupRes = await fetch(new URL("/setup", url), {
    method: "POST",
    redirect: "manual",
    body: new URLSearchParams({ username: USER, password: PASS, confirm: PASS }),
  });
  assert.equal(setupRes.status, 303);
  assert.equal(setupRes.headers.get("location"), "/");
  cookie = setupRes.headers.get("set-cookie").split(";")[0];
});

after(() => server.close());

test("GET / serves app with strict CSP when signed in, redirects when signed out", async () => {
  const unauth = await fetch(new URL("/", url), { redirect: "manual" });
  assert.equal(unauth.status, 303);
  assert.equal(unauth.headers.get("location"), "/login?next=/");

  const authed = await fetch(new URL("/", url), {
    headers: { Cookie: cookie },
    redirect: "manual",
  });
  assert.equal(authed.status, 200);
  const csp = authed.headers.get("content-security-policy") ?? "";
  assert.ok(csp.includes("default-src 'none'"));
  assert.ok(csp.includes("script-src 'self'"));
});

test("web API supports notes, conflicts, rename, delete to trash, and safe file headers", async () => {
  // Reject cross-origin cookie POST
  const cross = await fetch(new URL("/v1/vaults/default/edit", url), {
    method: "POST",
    headers: {
      Cookie: cookie,
      "Content-Type": "application/json",
      "Sec-Fetch-Site": "cross-site",
    },
    body: JSON.stringify({ changes: [{ path: "a.md", text: "hi", base: null }] }),
  });
  assert.equal(cross.status, 403);

  // Create note
  const created = await fetch(new URL("/v1/vaults/default/edit", url), {
    method: "POST",
    headers: { Cookie: cookie, "Content-Type": "application/json" },
    body: JSON.stringify({ changes: [{ path: "a.md", text: "hello", base: null }] }),
  });
  assert.equal(created.status, 200);
  const createdJson = await created.json();
  assert.equal(createdJson.files[0].path, "a.md");
  const aHash = createdJson.files[0].sha256;

  // Conflict when base does not match
  const conflict = await fetch(new URL("/v1/vaults/default/edit", url), {
    method: "POST",
    headers: { Cookie: cookie, "Content-Type": "application/json" },
    body: JSON.stringify({ changes: [{ path: "a.md", text: "stale", base: "0".repeat(64) }] }),
  });
  assert.equal(conflict.status, 409);
  const conflictJson = await conflict.json();
  assert.equal(conflictJson.conflicts[0].sha256, aHash);
  assert.equal(conflictJson.conflicts[0].text, "hello");

  // Rename note
  const renamed = await fetch(new URL("/v1/vaults/default/edit", url), {
    method: "POST",
    headers: { Cookie: cookie, "Content-Type": "application/json" },
    body: JSON.stringify({ changes: [{ path: "b.md", from: "a.md", base: aHash }] }),
  });
  assert.equal(renamed.status, 200);

  // GET notes with ETag -> 304
  const notesRes = await fetch(new URL("/v1/vaults/default/notes", url), {
    headers: { Cookie: cookie },
  });
  assert.equal(notesRes.status, 200);
  const etag = notesRes.headers.get("etag");
  const notesJson = await notesRes.json();
  assert.equal(notesJson.notes.length, 1);
  assert.equal(notesJson.notes[0].path, "b.md");

  const notMod = await fetch(new URL("/v1/vaults/default/notes", url), {
    headers: { Cookie: cookie, "If-None-Match": etag },
  });
  assert.equal(notMod.status, 304);

  // History works with cookie
  const hist = await fetch(new URL("/v1/vaults/default/history?path=b.md", url), {
    headers: { Cookie: cookie },
  });
  assert.equal(hist.status, 200);

  // Upload and fetch raw file with sandbox CSP & nosniff
  const svg = "<svg xmlns='http://www.w3.org/2000/svg'></svg>";
  const putRes = await fetch(new URL("/v1/vaults/default/file?path=assets/test.svg", url), {
    method: "PUT",
    headers: { Cookie: cookie },
    body: svg,
  });
  assert.equal(putRes.status, 200);
  const putJson = await putRes.json();
  assert.equal(putJson.sha256, sha(svg));

  const conflictPut = await fetch(new URL("/v1/vaults/default/file?path=assets/test.svg", url), {
    method: "PUT",
    headers: { Cookie: cookie },
    body: "other",
  });
  assert.equal(conflictPut.status, 409);

  const getFile = await fetch(new URL("/v1/vaults/default/file?path=assets/test.svg", url), {
    headers: { Cookie: cookie },
  });
  assert.equal(getFile.status, 200);
  assert.equal(getFile.headers.get("x-content-type-options"), "nosniff");
  assert.ok(getFile.headers.get("content-security-policy")?.startsWith("sandbox;"));

  // Delete moves to .dayleaf/trash/<unix>-<32hex>/b.md
  const delRes = await fetch(new URL("/v1/vaults/default/edit", url), {
    method: "POST",
    headers: { Cookie: cookie, "Content-Type": "application/json" },
    body: JSON.stringify({ changes: [{ path: "b.md", base: aHash, delete: true }] }),
  });
  assert.equal(delRes.status, 200);

  const afterDel = await fetch(new URL("/v1/vaults/default/notes", url), {
    headers: { Cookie: cookie },
  });
  const afterDelJson = await afterDel.json();
  assert.equal(afterDelJson.notes.length, 0);
});

test("MCP tools cover diary, thoughts, tasks, folders, delete_note, and link rewriting", async () => {
  const store = new Store(await server.getWorker().getEnv());
  const vault = "mcp-test";

  assert.ok(TOOLS.every((t) => typeof t.title === "string" && t.title.length > 0));
  const deleteMeta = TOOLS.find((t) => t.name === "delete_note");
  assert.equal(deleteMeta.annotations.destructiveHint, true);

  // Add diary & thought
  let r = await callTool(store, vault, "write_diary", {
    day: "2026-12-21",
    content: "今天寫程式",
    mode: "append",
  });
  assert.equal(r.isError, undefined);

  r = await callTool(store, vault, "add_thought", {
    day: "2026-12-21",
    time: "10:15",
    text: "想到一個好點子",
  });
  assert.equal(r.isError, undefined);

  // Add & update task
  r = await callTool(store, vault, "add_task", {
    text: "買牛奶",
    day: "2026-12-21",
    tags: ["生活"],
  });
  assert.equal(r.isError, undefined);

  r = await callTool(store, vault, "day_overview", { day: "2026-12-21" }, { structured: true });
  assert.equal(r.structuredContent.thoughts.length, 1);
  assert.equal(r.structuredContent.tasks_due.length, 1);
  assert.equal(r.structuredContent.diary.text, "今天寫程式\n");

  r = await callTool(store, vault, "list_tasks", { status: "open", tag: "生活" }, { structured: true });
  assert.equal(r.structuredContent.tasks.length, 1);
  const task = r.structuredContent.tasks[0];

  r = await callTool(store, vault, "update_task", {
    path: task.path,
    source: task.source,
    done: true,
  });
  assert.equal(r.isError, undefined);

  r = await callTool(store, vault, "list_folders", {}, { structured: true });
  assert.ok(r.structuredContent.folders.some((f) => f.path === "日記"));

  // Link rewriting on move_note
  await callTool(store, vault, "create_note", { path: "notes/Old.md", content: "# Old\n" });
  await callTool(store, vault, "create_note", {
    path: "journal/Ref.md",
    content: "See [[Old#Sec|Alias]] and [link](../notes/Old.md#sec).\n",
  });
  r = await callTool(
    store,
    vault,
    "move_note",
    { path: "notes/Old.md", new_path: "notes/New.md" },
    { structured: true },
  );
  assert.equal(r.structuredContent.updated_notes, 1);

  const ref = await store.note(vault, "journal/Ref.md");
  assert.ok(ref.body.includes("[[New#Sec|Alias]]"));
  assert.ok(ref.body.includes("[link](../notes/New.md#sec)"));

  // delete_note moves into .dayleaf/trash/
  r = await callTool(store, vault, "delete_note", { path: "notes/New.md" }, { structured: true });
  assert.match(r.structuredContent.trashed_to, /^\.dayleaf\/trash\/\d+-[0-9a-f]{32}\/notes\/New\.md$/);
});
