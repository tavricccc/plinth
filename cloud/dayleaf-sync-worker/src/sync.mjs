import { MissingBlob, TooLarge, VersionConflict } from "./store.mjs";
import { isSafePath } from "./text.mjs";

const reply = (status, message, headers) => new Response(message, { status, headers });

/**
 * The object store that Dayleaf's sync engine expects: `manifest.json` lists the files of a vault
 * and `objects/<sha256>.bin` holds their contents. The manifest is not a stored object but a view
 * of the database, so notes written by agents and by devices share one history.
 */
export async function handleSync(request, store, vault, key, query) {
  const object = key.match(/^objects\/([0-9a-f]{64})\.bin$/);
  const route = `${request.method} ${object ? "object" : key}`;
  try {
    switch (route) {
      case "GET manifest.json":
      case "HEAD manifest.json":
        return await getManifest(request, store, vault);
      case "PUT manifest.json":
        return await putManifest(request, store, vault);
      case "GET history":
        return await getHistory(store, vault, query);
      case "HEAD object":
        return reply((await store.hasBlob(object[1])) ? 200 : 404);
      case "GET object": {
        const body = await store.blob(object[1]);
        if (body === null) return reply(404, "No such object\n");
        return reply(200, body, {
          "Content-Type": "application/octet-stream",
          "Cache-Control": "private, max-age=31536000, immutable",
        });
      }
      case "PUT object": {
        const sha256 = await store.putBlob(new Uint8Array(await request.arrayBuffer()), object[1]);
        return sha256 === object[1]
          ? reply(201, null, { ETag: `"${sha256}"` })
          : reply(400, "The content does not match its SHA-256; encrypted sync is not supported\n");
      }
      default:
        // Includes MKCOL, which WebDAV clients send before every upload and which needs no answer.
        return request.method === "GET" || request.method === "HEAD"
          ? reply(404, "No such object\n")
          : reply(405, "Not supported\n");
    }
  } catch (error) {
    if (error instanceof VersionConflict) return reply(412, "The vault has changed\n");
    if (error instanceof MissingBlob) return reply(409, "Some contents were not uploaded\n");
    if (error instanceof TooLarge) return reply(413, `${error.message}\n`);
    throw error;
  }
}

async function getManifest(request, store, vault) {
  const tag = request.headers.get("If-None-Match")?.match(/^"(0|[1-9][0-9]*)"$/);
  const validator = tag && Number.isSafeInteger(Number(tag[1])) ? Number(tag[1]) : -1;
  const { version, body } = await store.manifest(vault, validator);
  return reply(body === null ? 304 : 200, request.method === "HEAD" ? null : body, {
    "Content-Type": "application/json",
    ETag: `"${version}"`,
    "Cache-Control": "no-store",
  });
}

const HISTORY_LIMIT = 200;

/**
 * Versions of the note at `path`, newest first, or the text of the one that `version` names. An
 * unknown note has an empty list, so 404 for the list only means that a server is too old for it.
 */
async function getHistory(store, vault, query) {
  const headers = { "Cache-Control": "no-store" };
  const path = query.get("path") ?? "";
  if (!isSafePath(path)) return reply(400, "A path is required\n", headers);
  const version = query.get("version");
  if (version === null) {
    const versions = await store.history(vault, path, HISTORY_LIMIT);
    return Response.json({ versions }, { headers });
  }
  if (!/^[1-9][0-9]{0,14}$/.test(version)) return reply(400, "Not a version\n", headers);
  const text = await store.textAt(vault, path, Number(version));
  return text === null
    ? reply(404, "No such version\n", headers)
    : reply(200, text, { ...headers, "Content-Type": "text/plain; charset=utf-8" });
}

/** The files of a manifest as a map. Throws unless it is complete: what it lacks gets deleted. */
function parseManifest(text) {
  const { version, files } = JSON.parse(text) ?? {};
  if (version !== 1 || typeof files !== "object" || files === null || Array.isArray(files)) {
    throw new Error("not a manifest");
  }
  for (const [path, entry] of Object.entries(files)) {
    if (!isSafePath(path) || !/^[0-9a-f]{64}$/.test(entry?.blobHash)) throw new Error(path);
    for (let end = path.indexOf("/"); end >= 0; end = path.indexOf("/", end + 1)) {
      if (Object.hasOwn(files, path.slice(0, end))) throw new Error(`${path} lies in a file`);
    }
  }
  return new Map(Object.entries(files));
}

const TRASHED = /^(\.dayleaf\/trash\/[^/]+)\/(.+)$/;
/** Restored items get a number when their old name is taken. */
const unnumbered = (path) => path.replace(/ \d+(?=(\.[^./]*)?(\/|$))/g, "");

/**
 * Items that `changes` remove from Recently Deleted without putting them back. If any file of an
 * item returns, by content or by name, the item was restored and its history stays.
 */
function purgedItems(changes) {
  const added = changes.filter(({ path, sha256 }) => sha256 !== null && !TRASHED.test(path));
  const hashes = new Set(added.map(({ sha256 }) => sha256));
  const paths = new Set(added.map(({ path }) => unnumbered(path)));
  const buckets = new Map();
  const restored = new Set();
  for (const { path, sha256, size, previous } of changes) {
    const [, bucket, original] = path.match(TRASHED) ?? [];
    if (!bucket || sha256 !== null) continue;
    buckets.set(bucket, [...(buckets.get(bucket) ?? []), { path, original }]);
    if ((size > 0 && hashes.has(previous)) || paths.has(unnumbered(original))) restored.add(bucket);
  }
  return [...buckets].flatMap(([bucket, items]) => (restored.has(bucket) ? [] : items));
}

async function putManifest(request, store, vault) {
  // Proxies may turn the tag into a weak one, and not every client takes that apart.
  const base = request.headers.get("If-Match")?.match(/(\d+)"*$/)?.[1];
  if (base === undefined) return reply(428, "If-Match is required\n");
  let files;
  try {
    files = parseManifest(await request.text());
  } catch (error) {
    return reply(400, `Invalid manifest: ${error.message}\n`);
  }
  const current = await store.snapshot(vault);
  if (current.version !== Number(base)) throw new VersionConflict();

  const changes = [];
  for (const { path, sha256, size } of current.files) {
    const next = files.get(path);
    if (next === undefined) {
      changes.push({ path, sha256: null, previous: sha256, size });
    } else if (next.blobHash === sha256) {
      files.delete(path);
    }
  }
  for (const [path, { blobHash, modifiedUnix }] of files) {
    changes.push({ path, sha256: blobHash, modified: Math.floor(Number(modifiedUnix)) || 0 });
  }
  const version = changes.length
    ? await store.commit(vault, current.version, "sync", changes, purgedItems(changes))
    : current.version;
  return reply(204, null, { ETag: `"${version}"` });
}
