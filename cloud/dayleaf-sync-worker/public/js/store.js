// The notes in the browser: loaded once, written back soon after each change, never lost in between.
import { dayOf } from "./days.mjs";
import { parseTasks } from "./tasks.mjs";

const VAULT = "/v1/vaults/default";
const PENDING = "dayleaf.pending";
const PAUSE = 700;
const EVERY = 30_000;

/** path -> { path, sha256, modified, text } */
export const notes = new Map();
export let files = [];
/** What is not on the server yet: path -> { text, base, original }. Survives closing the page. */
const pending = new Map(Object.entries(JSON.parse(localStorage.getItem(PENDING) ?? "{}")));

let version = "";
let timer = 0;
let sending = null;
let status = "idle";
const listeners = new Set();
const parsed = new Map();

export const onChange = (listener) => listeners.add(listener);
const tell = (paths) => listeners.forEach((listener) => listener(paths));

export const syncStatus = () => status;
function setStatus(next) {
  if (next === status) return;
  status = next;
  tell(null);
}

export const textOf = (path) => pending.get(path)?.text ?? notes.get(path)?.text ?? null;
export const exists = (path) => pending.has(path) || notes.has(path);
export const all = () => [...new Set([...notes.keys(), ...pending.keys()])].map((path) => ({
  path, text: textOf(path), modified: pending.has(path) ? Date.now() / 1000 : notes.get(path).modified,
}));
export const fileURL = (path) => `${VAULT}/file?path=${encodeURIComponent(path)}`;

/** Tasks of all notes. Only notes that changed are read again. */
export function tasks() {
  return all().flatMap(({ path, text }) => {
    if (!/\.(md|markdown)$/i.test(path)) return [];
    const old = parsed.get(path);
    if (old?.text === text) return old.tasks;
    const tasks = parseTasks(text, path);
    parsed.set(path, { text, tasks });
    return tasks;
  });
}

async function call(path, options = {}) {
  const response = await fetch(VAULT + path, { credentials: "same-origin", ...options });
  if (response.status === 401) {
    location.href = "/login?next=/";
    throw new Error("signed out");
  }
  return response;
}

/** Gets what changed elsewhere. */
export async function refresh() {
  try {
    const response = await call("/notes", { headers: version ? { "If-None-Match": version } : {} });
    if (response.status === 304) return setStatus(pending.size ? "waiting" : "idle");
    if (!response.ok) throw new Error(response.status);
    const fresh = await response.json();
    version = response.headers.get("ETag") ?? "";
    const changed = new Set();
    const names = new Set(fresh.notes.map((note) => note.path));
    for (const path of notes.keys()) {
      if (!names.has(path)) changed.add(path), notes.delete(path);
    }
    for (const note of fresh.notes) {
      if (notes.get(note.path)?.sha256 !== note.sha256) changed.add(note.path);
      notes.set(note.path, note);
    }
    files = fresh.files;
    setStatus(pending.size ? "waiting" : "idle");
    if (changed.size) tell(changed);
  } catch (error) {
    if (error.message !== "signed out") setStatus("offline");
  }
}

function remember() {
  localStorage.setItem(PENDING, JSON.stringify(Object.fromEntries(pending)));
}

/** Writes a note. The page shows it at once and the server gets it after a short pause. */
export function write(path, text, { now = false } = {}) {
  if (textOf(path) === text) return;
  const old = pending.get(path);
  const known = notes.get(path);
  pending.set(path, { text, base: old ? old.base : (known?.sha256 ?? null), original: old ? old.original : (known?.text ?? "") });
  remember();
  clearTimeout(timer);
  timer = setTimeout(flush, now ? 0 : PAUSE);
  tell(new Set([path]));
}

export async function flush() {
  clearTimeout(timer);
  if (sending) return sending;
  if (!pending.size) return;
  sending = send().finally(() => (sending = null));
  await sending;
  if (pending.size && status !== "offline") timer = setTimeout(flush, PAUSE);
}

async function edit(changes) {
  return call("/edit", {
    method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ changes }), keepalive: JSON.stringify(changes).length < 60_000,
  });
}

async function send() {
  setStatus("saving");
  for (const [path, item] of [...pending]) {
    try {
      const response = await edit([{ path, text: item.text, base: item.base }]);
      if (response.status === 409) {
        settle(path, (await response.json()).conflicts.find((conflict) => conflict.path === path));
        continue;
      }
      if (!response.ok) throw new Error(response.status);
      const { files: written } = await response.json();
      const saved = written.find((file) => file.path === path);
      notes.set(path, { ...saved, text: item.text });
      if (pending.get(path) === item) pending.delete(path);
      else if (pending.has(path)) Object.assign(pending.get(path), { base: saved.sha256, original: item.text });
      remember();
    } catch (error) {
      if (error.message !== "signed out") setStatus("offline");
      return;
    }
  }
  setStatus(pending.size ? "waiting" : "idle");
}

/** Someone else wrote the note too: both changes are kept, in one text if they are apart. */
function settle(path, theirs) {
  const mine = pending.get(path);
  if (!theirs || theirs.sha256 === null) {
    Object.assign(mine, { base: null, original: "" });
  } else {
    const merged = merge(mine.original, mine.text, theirs.text);
    if (merged === null) {
      const dot = path.lastIndexOf(".");
      const stamp = new Date().toLocaleString("sv").slice(0, 16).replace(":", "");
      pending.set(`${path.slice(0, dot)} (衝突 ${stamp})${path.slice(dot)}`, { text: mine.text, base: null, original: "" });
      pending.delete(path);
    } else Object.assign(mine, { text: merged, base: theirs.sha256, original: theirs.text });
    notes.set(path, { path, sha256: theirs.sha256, text: theirs.text, modified: Math.floor(Date.now() / 1000) });
  }
  remember();
  tell(new Set([path]));
}

/** `null` if both changed the same lines. */
export function merge(base, mine, theirs) {
  if (mine === theirs || theirs === base) return mine;
  if (mine === base) return theirs;
  const lines = (text) => text.split(/(?<=\n)/);
  const old = lines(base);
  const part = (text) => {
    const now = lines(text);
    let start = 0;
    while (start < old.length && start < now.length && old[start] === now[start]) start++;
    let end = 0;
    while (end < old.length - start && end < now.length - start && old[old.length - 1 - end] === now[now.length - 1 - end]) end++;
    return { from: start, to: old.length - end, lines: now.slice(start, now.length - end) };
  };
  const [a, b] = [part(mine), part(theirs)].sort((x, y) => x.from - y.from || x.to - y.to);
  if (b.from < a.to || (a.from === b.from && a.to === b.to)) return null;
  return [...old.slice(0, a.from), ...a.lines, ...old.slice(a.to, b.from), ...b.lines, ...old.slice(b.to)].join("");
}

/** Renames and deletes wait for what is being saved. Resolves to whether it worked. */
async function change(path, more) {
  await flush();
  const note = notes.get(path);
  if (!note || pending.has(path)) return false;
  const response = await edit([{ base: note.sha256, ...more }]).catch(() => null);
  if (!response?.ok) return refresh().then(() => false);
  notes.delete(path);
  await refresh();
  tell(new Set([path]));
  return true;
}
export const remove = (path) => change(path, { path, delete: true });
export const move = (path, to) => change(path, { path: to, from: path });

/** Stores a picture like the apps do and returns the Markdown for it. */
export async function addPicture(file) {
  const type = { "image/jpeg": "jpg", "image/svg+xml": "svg" }[file.type] ?? file.type.split("/")[1];
  const name = file.name.replace(/\.[^.]*$/, "").replace(/[\\/:*?"<>|#[\]]/g, "-").slice(0, 60) || "圖片";
  const day = new Date().toLocaleDateString("sv");
  for (let n = 1; n < 100; n++) {
    const path = `assets/${day} ${name}${n > 1 ? ` ${n}` : ""}.${type}`;
    const response = await call(`/file?path=${encodeURIComponent(path)}`, { method: "PUT", body: file });
    if (response.ok) return path;
    if (response.status !== 409) throw new Error((await response.text()) || "上傳失敗");
  }
  throw new Error("上傳失敗");
}

export const history = async (path) => (await call(`/history?path=${encodeURIComponent(path)}`)).json();
export const versionText = async (path, version) =>
  (await call(`/history?path=${encodeURIComponent(path)}&version=${version}`)).text();

export const nameOf = (path) => {
  const day = dayOf(path);
  const name = path.slice(path.lastIndexOf("/") + 1).replace(/\.(md|markdown)$/i, "");
  return day ? `${Number(name.slice(5, 7))}月${Number(name.slice(8))}日` : name;
};
export const folderOf = (path) => path.slice(0, Math.max(0, path.lastIndexOf("/")));

export function start() {
  setInterval(() => document.visibilityState === "visible" && flush().then(refresh), EVERY);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") flush();
    else flush().then(refresh);
  });
  addEventListener("online", () => flush().then(refresh));
  return refresh().then(() => flush());
}
