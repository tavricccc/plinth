/** Decodes UTF-8 exactly (the byte order mark included); `null` for anything that is not text. */
export function decodeText(bytes) {
  try {
    const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
    return text.includes("\0") ? null : text;
  } catch {
    return null;
  }
}

/** Title from the front matter or the first heading, or `null`. */
export function titleOf(text) {
  const body = text.replace(/^\uFEFF/, "");
  const front = body.match(/^---\r?\n([\s\S]*?)\r?\n---(?:\r?\n|$)/);
  const named = front?.[1].match(/^title:[ \t]*(.+?)[ \t]*$/im)?.[1].replace(/^(["'])(.*)\1$/, "$2");
  if (named) return named;
  let fence = null;
  for (const line of body.slice(front?.[0].length ?? 0).split(/\r?\n/)) {
    const mark = line.match(/^ {0,3}(`{3,}|~{3,})/)?.[1];
    if (mark && (fence === null || mark.startsWith(fence))) {
      fence = fence === null ? mark : null;
    } else if (fence === null) {
      const heading = line.match(/^ {0,3}#{1,6}[ \t]+(.+?)[ \t]*#*[ \t]*$/)?.[1];
      if (heading) return heading;
    }
  }
  return null;
}

/** File name without folder and Markdown extension. */
export const nameOf = (path) => path.slice(path.lastIndexOf("/") + 1).replace(NOTE_FILE, "");

/** Files that are notes rather than attachments. */
export const NOTE_FILE = /\.(md|markdown|txt)$/i;

/**
 * Whether every client accepts `path`. Same rule as `is_safe_sync_rel` in the sync engine: one
 * rejected path would stop the sync of a whole vault.
 */
export function isSafePath(path) {
  if (path.includes("\\") || path.includes("\0") || path !== path.normalize("NFC")) return false;
  const parts = path.split("/");
  const valid = parts.every(
    (part) =>
      part && part !== "." && part !== ".." && !part.includes(":") && part.toLowerCase() !== ".git",
  );
  return valid && !/^\.dayleaf\/(cache|locks)(\/|$)/i.test(path);
}

/**
 * Cleans a note path given by an agent; throws when some device could not store or sync it. Names
 * the sync engine ignores are refused too: it would take them for deleted notes.
 */
export function notePath(raw) {
  let path = raw.trim().normalize("NFC").replace(/^\/+/, "");
  if (!NOTE_FILE.test(path)) path += ".md";
  const portable = path
    .split("/")
    .every(
      (part) =>
        !/[<>:"|?*\\\u0000-\u001f]/.test(part) &&
        !/^\s|[. ]$/.test(part) &&
        !/^(con|prn|aux|nul|com\d|lpt\d)(\.|$)/i.test(part),
    );
  if (!isSafePath(path) || !portable || path.includes(".sync-conflict-") || nameOf(path) === "") {
    throw new Error(`"${raw}" is not a usable note path`);
  }
  return path;
}

/** Lowercases like SQLite's `lower()`, which only knows ASCII. */
export const foldCase = (text) => text.replace(/[A-Z]/g, (c) => c.toLowerCase());

/** Up to `limit` matching lines as `{ line, text }`, shortened around the match. */
export function excerpts(text, terms, limit = 3) {
  const found = [];
  for (const [i, line] of text.split(/\r?\n/).entries()) {
    const folded = foldCase(line);
    const at = Math.min(...terms.map((t) => folded.indexOf(t)).filter((n) => n >= 0));
    if (at === Infinity) continue;
    const start = Math.max(0, at - 60);
    const end = Math.min(line.length, at + 140);
    found.push({
      line: i + 1,
      text: `${start > 0 ? "…" : ""}${line.slice(start, end)}${end < line.length ? "…" : ""}`,
    });
    if (found.length === limit) break;
  }
  return found;
}

/**
 * Text as agents see it, without byte order mark and with `\n` line ends, plus `restore`, which
 * puts both back so that an edit does not rewrite every line.
 */
export function editable(body) {
  const mark = body.startsWith("\uFEFF") ? "\uFEFF" : "";
  const crlf = body.includes("\r\n");
  return {
    text: body.slice(mark.length).replaceAll("\r\n", "\n"),
    restore: (text) => mark + (crlf ? text.replace(/\r?\n/g, "\r\n") : text),
  };
}
