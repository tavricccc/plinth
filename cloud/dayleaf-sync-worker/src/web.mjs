import { randomBytes } from "node:crypto";

import { MissingBlob, TooLarge, VersionConflict } from "./store.mjs";
import { isSafePath } from "./text.mjs";

const ATTEMPTS = 5;
const MAX_EDIT_BODY = 5_000_000;
const WEB_TEXT_FILE = /\.(md|markdown|txt|typ)$/i;

const MIME_BY_EXT = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
  svg: "image/svg+xml",
  ico: "image/x-icon",
  bmp: "image/bmp",
  avif: "image/avif",
  pdf: "application/pdf",
  json: "application/json; charset=utf-8",
  txt: "text/plain; charset=utf-8",
  md: "text/markdown; charset=utf-8",
  markdown: "text/markdown; charset=utf-8",
  typ: "text/plain; charset=utf-8",
  css: "text/css; charset=utf-8",
  js: "text/javascript; charset=utf-8",
  mjs: "text/javascript; charset=utf-8",
  html: "text/html; charset=utf-8",
  htm: "text/html; charset=utf-8",
  xml: "application/xml; charset=utf-8",
  csv: "text/csv; charset=utf-8",
  mp3: "audio/mpeg",
  m4a: "audio/mp4",
  wav: "audio/wav",
  ogg: "audio/ogg",
  mp4: "video/mp4",
  webm: "video/webm",
  woff: "font/woff",
  woff2: "font/woff2",
  zip: "application/zip",
};

const contentTypeFor = (path) => {
  const dot = path.lastIndexOf(".");
  const ext = dot >= 0 ? path.slice(dot + 1).toLowerCase() : "";
  return MIME_BY_EXT[ext] ?? "application/octet-stream";
};

const reply = (status, message, headers) => new Response(message, { status, headers });

/** Builds a recycle-bin path matching `crates/dayleaf-config/src/sync/trash.rs`. */
export function trashPath(originalPath, nowSec = Math.floor(Date.now() / 1000)) {
  const id = randomBytes(16).toString("hex");
  return `.dayleaf/trash/${nowSec}-${id}/${originalPath}`;
}

/** Handles web app API endpoints under `/v1/vaults/{vault}/`. Returns `null` if unmatched. */
export async function handleWeb(request, store, vault, key, query) {
  const route = `${request.method} ${key}`;
  try {
    switch (route) {
      case "GET notes":
        return await getNotes(request, store, vault);
      case "POST edit":
        return await postEdit(request, store, vault);
      case "GET file":
        return await getFile(request, store, vault, query);
      case "PUT file":
        return await putFile(request, store, vault, query);
      default:
        return null;
    }
  } catch (error) {
    if (error instanceof VersionConflict) return reply(412, "The vault has changed\n");
    if (error instanceof MissingBlob) return reply(409, "Some contents were not uploaded\n");
    if (error instanceof TooLarge) return reply(413, `${error.message}\n`);
    throw error;
  }
}

async function getNotes(request, store, vault) {
  const currentVersion = await store.version(vault);
  const etag = `"${currentVersion}"`;
  if (request.headers.get("If-None-Match") === etag) {
    return new Response(null, {
      status: 304,
      headers: { ETag: etag, "Cache-Control": "no-store" },
    });
  }
  const { version, files } = await store.snapshot(vault);
  const notes = [];
  const other = [];
  for (const file of files) {
    if (file.path.startsWith(".dayleaf/")) continue;
    if (WEB_TEXT_FILE.test(file.path)) {
      const body = await store.blob(file.sha256);
      if (typeof body === "string") {
        notes.push({ path: file.path, sha256: file.sha256, modified: file.modified, text: body });
      } else {
        other.push({ path: file.path, size: file.size });
      }
    } else {
      other.push({ path: file.path, size: file.size });
    }
  }
  notes.sort((a, b) => b.modified - a.modified || a.path.localeCompare(b.path));
  other.sort((a, b) => a.path.localeCompare(b.path));
  return Response.json(
    { version, notes, files: other },
    { headers: { ETag: `"${version}"`, "Cache-Control": "no-store" } },
  );
}

function validateChangePath(raw) {
  if (typeof raw !== "string") return false;
  const clean = raw.normalize("NFC");
  if (clean !== raw || !isSafePath(clean)) return false;
  if (clean.startsWith(".dayleaf/")) return false;
  return true;
}

async function postEdit(request, store, vault) {
  const rawBody = await request.text();
  if (Buffer.byteLength(rawBody) > MAX_EDIT_BODY) {
    return reply(413, "Edit request body is too large\n");
  }
  let parsed;
  try {
    parsed = JSON.parse(rawBody);
  } catch {
    return reply(400, "Invalid JSON\n");
  }
  const list = parsed?.changes;
  if (!Array.isArray(list) || list.length === 0) {
    return reply(400, "changes must be a non-empty array\n");
  }
  for (const item of list) {
    if (!item || typeof item !== "object" || !validateChangePath(item.path)) {
      return reply(400, "Invalid change path\n");
    }
    if (item.base !== null && typeof item.base !== "string") {
      return reply(400, "base must be a sha256 string or null\n");
    }
    if (item.delete) continue;
    if (item.from !== undefined) {
      if (!validateChangePath(item.from)) return reply(400, "Invalid source path\n");
      continue;
    }
    if (typeof item.text !== "string") {
      return reply(400, "text must be a string\n");
    }
  }

  for (let attempt = 1; ; attempt++) {
    const snapshot = await store.snapshot(vault);
    const byPath = new Map(snapshot.files.map((f) => [f.path, f]));
    const conflicts = [];
    const nowSec = Math.floor(Date.now() / 1000);
    const commitChanges = [];
    const resultFiles = [];

    for (const item of list) {
      if (item.delete) {
        const cur = byPath.get(item.path);
        const curHash = cur?.sha256 ?? null;
        if (curHash !== item.base) {
          const text = cur ? await store.blob(cur.sha256) : null;
          conflicts.push({
            path: item.path,
            sha256: curHash,
            text: typeof text === "string" ? text : null,
          });
          continue;
        }
        if (cur) {
          const dest = trashPath(item.path, nowSec);
          commitChanges.push({ path: dest, sha256: cur.sha256, modified: nowSec });
          commitChanges.push({ path: item.path, sha256: null });
          resultFiles.push({ path: item.path, sha256: null, modified: nowSec });
        }
      } else if (item.from !== undefined) {
        const src = byPath.get(item.from);
        const srcHash = src?.sha256 ?? null;
        if (srcHash !== item.base) {
          const text = src ? await store.blob(src.sha256) : null;
          conflicts.push({
            path: item.from,
            sha256: srcHash,
            text: typeof text === "string" ? text : null,
          });
          continue;
        }
        if (!src) {
          conflicts.push({ path: item.from, sha256: null, text: null });
          continue;
        }
        const existingTarget = byPath.get(item.path);
        if (item.path !== item.from && existingTarget) {
          const text = await store.blob(existingTarget.sha256);
          conflicts.push({
            path: item.path,
            sha256: existingTarget.sha256,
            text: typeof text === "string" ? text : null,
          });
          continue;
        }
        const mod = nowSec;
        commitChanges.push({ path: item.path, sha256: src.sha256, modified: mod });
        if (item.path !== item.from) {
          commitChanges.push({ path: item.from, sha256: null });
        }
        resultFiles.push({ path: item.path, sha256: src.sha256, modified: mod });
      } else {
        const cur = byPath.get(item.path);
        const curHash = cur?.sha256 ?? null;
        if (curHash !== item.base) {
          const text = cur ? await store.blob(cur.sha256) : null;
          conflicts.push({
            path: item.path,
            sha256: curHash,
            text: typeof text === "string" ? text : null,
          });
          continue;
        }
        const sha256 = await store.putBlob(Buffer.from(item.text, "utf8"));
        commitChanges.push({ path: item.path, sha256, modified: nowSec });
        resultFiles.push({ path: item.path, sha256, modified: nowSec });
      }
    }

    if (conflicts.length > 0) {
      return Response.json(
        { conflicts },
        { status: 409, headers: { "Cache-Control": "no-store" } },
      );
    }

    try {
      const version = commitChanges.length
        ? await store.commit(vault, snapshot.version, "web", commitChanges)
        : snapshot.version;
      return Response.json(
        { version, files: resultFiles },
        { headers: { "Cache-Control": "no-store" } },
      );
    } catch (error) {
      if (!(error instanceof VersionConflict) || attempt === ATTEMPTS) throw error;
    }
  }
}

async function getFile(request, store, vault, query) {
  const path = query.get("path") ?? "";
  if (!isSafePath(path)) return reply(400, "Invalid path\n");
  const { files } = await store.snapshot(vault);
  const entry = files.find((f) => f.path === path);
  if (!entry) return reply(404, "File not found\n");
  const etag = `"${entry.sha256}"`;
  const headers = {
    "Content-Type": contentTypeFor(path),
    "Cache-Control": "private, max-age=3600",
    ETag: etag,
    "X-Content-Type-Options": "nosniff",
    "Content-Security-Policy": "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:",
  };
  if (request.headers.get("If-None-Match") === etag) {
    return new Response(null, { status: 304, headers });
  }
  const body = await store.blob(entry.sha256);
  if (body === null) return reply(404, "File not found\n");
  return new Response(body, { status: 200, headers });
}

async function putFile(request, store, vault, query) {
  const path = query.get("path") ?? "";
  if (!validateChangePath(path)) return reply(400, "Invalid path\n");
  const bytes = new Uint8Array(await request.arrayBuffer());
  const sha256 = await store.putBlob(bytes);
  for (let attempt = 1; ; attempt++) {
    const snapshot = await store.snapshot(vault);
    const existing = snapshot.files.find((f) => f.path === path);
    if (existing && existing.sha256 !== sha256) {
      return Response.json(
        { error: "conflict", path, sha256: existing.sha256 },
        { status: 409, headers: { "Cache-Control": "no-store" } },
      );
    }
    if (existing && existing.sha256 === sha256) {
      return Response.json({ path, sha256 }, { headers: { "Cache-Control": "no-store" } });
    }
    try {
      await store.commit(vault, snapshot.version, "web", [
        { path, sha256, modified: Math.floor(Date.now() / 1000) },
      ]);
      return Response.json({ path, sha256 }, { headers: { "Cache-Control": "no-store" } });
    } catch (error) {
      if (!(error instanceof VersionConflict) || attempt === ATTEMPTS) throw error;
    }
  }
}
