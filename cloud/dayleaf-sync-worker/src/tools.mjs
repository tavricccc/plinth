import {
  appendBlocks,
  diaryPath,
  isStamp,
  parseThoughts,
  thoughtsPath,
  thoughtSource,
  timeIn,
  todayIn,
} from "../public/js/days.mjs";
import {
  INBOX,
  appendTask,
  parseTasks,
  replaceTask,
  setDone,
  taskSource,
} from "../public/js/tasks.mjs";
import { VersionConflict } from "./store.mjs";
import { editable, excerpts, foldCase, nameOf, notePath } from "./text.mjs";
import { trashPath } from "./web.mjs";

const ATTEMPTS = 5;
/** Characters returned by one read_note call. */
const PAGE = 50_000;
const DEFAULT_TZ = "Asia/Taipei";

const path = { type: "string", description: "Note path such as 日記/2026-12-20.md" };
const folder = { type: "string", description: "Only notes in this folder, subfolders included" };
const content = { type: "string", description: "Markdown" };

/** Normalizes a relative POSIX path (resolves `.` and `..`). */
function normalizePosix(p) {
  const out = [];
  for (const seg of p.replaceAll("\\", "/").split("/")) {
    if (!seg || seg === ".") continue;
    if (seg === "..") out.pop();
    else out.push(seg);
  }
  return out.join("/");
}

function dirnamePosix(p) {
  const idx = p.lastIndexOf("/");
  return idx < 0 ? "" : p.slice(0, idx);
}

function relativePosix(fromDir, toPath) {
  const a = fromDir ? fromDir.split("/") : [];
  const b = toPath.split("/");
  let common = 0;
  while (common < a.length && common < b.length && a[common] === b[common]) common++;
  return [...a.slice(common).map(() => ".."), ...b.slice(common)].join("/");
}

function stripMdExt(p) {
  return p.replace(/\.(md|markdown|txt)$/i, "");
}

/**
 * Rewrites `[[wiki links]]` and relative Markdown links inside `text` (at `sourcePath`)
 * that pointed to `oldPath` so they point to `newPath`. Preserves fenced code and inline code.
 */
function rewriteLinksInText(text, sourcePath, oldPath, newPath) {
  const oldNoExt = stripMdExt(oldPath);
  const newNoExt = stripMdExt(newPath);
  const oldName = nameOf(oldPath);
  const newName = nameOf(newPath);
  const srcDir = dirnamePosix(sourcePath);

  let count = 0;
  let fence = null;
  const lines = text.split(/(\r?\n)/);

  const rewriteSegment = (seg) => {
    // 1. Wiki links: [[target#heading|alias]] or ![[target]]
    seg = seg.replace(/(!?\[\[)([^\]|#]+)((?:#[^\]|]*)?)((?:\|[^\]]*)?)(\]\])/g, (full, open, rawTarget, anchor, alias, close) => {
      const target = rawTarget.trim();
      const targetNorm = normalizePosix(target.includes("/") ? target : target);
      const isExactPath =
        targetNorm.toLowerCase() === oldNoExt.toLowerCase() ||
        targetNorm.toLowerCase() === oldPath.toLowerCase();
      const isShortName = !target.includes("/") && target.toLowerCase() === oldName.toLowerCase();
      if (!isExactPath && !isShortName) return full;

      let replacement;
      if (isExactPath && target.includes("/")) {
        replacement = newNoExt;
      } else {
        replacement = newName;
      }
      if (replacement === target) return full;
      count++;
      return `${open}${replacement}${anchor}${alias}${close}`;
    });

    // 2. Relative Markdown links: [label](url) or [label](<url> "title")
    seg = seg.replace(/(\[[^\]]*\]\()(<[^>]+>|[^)\s#]+)([^)]*\))/g, (full, open, rawDest, tail) => {
      const angle = rawDest.startsWith("<") && rawDest.endsWith(">");
      const inner = angle ? rawDest.slice(1, -1) : rawDest;
      if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(inner) || inner.startsWith("#")) return full;
      const hashIdx = inner.indexOf("#");
      const pathPart = hashIdx >= 0 ? inner.slice(0, hashIdx) : inner;
      const frag = hashIdx >= 0 ? inner.slice(hashIdx) : "";
      let decoded;
      try {
        decoded = decodeURIComponent(pathPart);
      } catch {
        decoded = pathPart;
      }
      const resolved = normalizePosix(srcDir ? `${srcDir}/${decoded}` : decoded);
      if (resolved.toLowerCase() !== oldPath.toLowerCase() && resolved.toLowerCase() !== oldNoExt.toLowerCase()) {
        return full;
      }
      const rel = relativePosix(srcDir, newPath);
      const encoded = angle ? `<${rel}${frag}>` : `${rel.replace(/ /g, "%20")}${frag}`;
      if (encoded === rawDest) return full;
      count++;
      return `${open}${encoded}${tail}`;
    });

    return seg;
  };

  for (let i = 0; i < lines.length; i += 2) {
    const line = lines[i];
    const fenceMatch = line.match(/^ {0,3}(`{3,}|~{3,})/);
    if (fenceMatch) {
      const mark = fenceMatch[1];
      if (fence === null) fence = mark;
      else if (mark[0] === fence[0] && mark.length >= fence.length) fence = null;
      continue;
    }
    if (fence !== null) continue;
    // Split by inline code spans so we don't rewrite links inside `...`.
    const parts = line.split(/(`[^`]*`)/g);
    for (let j = 0; j < parts.length; j += 2) {
      parts[j] = rewriteSegment(parts[j]);
    }
    lines[i] = parts.join("");
  }

  return { text: lines.join(""), count };
}

/** Definitions by name: what agents are told, and what the tool does. */
const definitions = {
  list_notes: {
    title: "List Notes",
    description: "List notes, most recently changed first.",
    properties: {
      folder,
      limit: { type: "integer", minimum: 1, maximum: 500, default: 100 },
      offset: { type: "integer", minimum: 0, default: 0 },
    },
    readOnly: true,
    async run({ store, vault }, { folder, limit = 100, offset = 0 }) {
      const notes = await store.notes(vault, {
        folder: prefix(folder),
        limit: limit + 1,
        offset,
      });
      const more = notes.length > limit;
      return {
        notes: notes.slice(0, limit).map(summary),
        ...(more && { next_offset: offset + limit }),
      };
    },
  },

  list_folders: {
    title: "List Folders",
    description: "List all folders that contain notes, with note counts.",
    properties: {},
    readOnly: true,
    async run({ store, vault }) {
      const notes = await store.allNotes(vault);
      const counts = new Map();
      for (const note of notes) {
        const dir = dirnamePosix(note.path);
        if (!dir) continue;
        counts.set(dir, (counts.get(dir) ?? 0) + 1);
      }
      const folders = [...counts.entries()]
        .sort(([a], [b]) => a.localeCompare(b))
        .map(([path, count]) => ({ path, count }));
      return { folders };
    },
  },

  search_notes: {
    title: "Search Notes",
    description:
      "Find notes whose text or path contains every word of the query. Matches are literal, so " +
      "short Chinese words work; separate several words with spaces.",
    properties: {
      query: { type: "string" },
      folder,
      limit: { type: "integer", minimum: 1, maximum: 50, default: 20 },
    },
    required: ["query"],
    readOnly: true,
    async run({ store, vault }, { query, folder, limit = 20 }) {
      const terms = query.normalize("NFC").split(/\s+/).filter(Boolean).slice(0, 8);
      if (!terms.length) throw new Error("The query is empty");
      const notes = await store.search(vault, terms, { folder: prefix(folder), limit });
      return {
        notes: notes.map((note) => ({
          ...summary(note),
          matches: excerpts(note.body, terms.map(foldCase)),
        })),
      };
    },
  },

  read_note: {
    title: "Read Note",
    description:
      "Read a note. Long notes come in parts: continue with the returned next_offset. Pass a " +
      "version from note_history to read an earlier state.",
    properties: {
      path,
      offset: { type: "integer", minimum: 0, default: 0, description: "First character" },
      version: { type: "integer" },
    },
    required: ["path"],
    readOnly: true,
    async run({ store, vault }, { path, offset = 0, version }) {
      let body;
      let about;
      if (version === undefined) {
        const note = await find(store, vault, path);
        body = note.body;
        about = { ...summary(note), sha256: note.sha256 };
      } else {
        body = await store.textAt(vault, path, version);
        if (body === null) throw new Error(`${path} has no version ${version}`);
        about = { path, version };
      }
      const { text } = editable(body);
      const end = offset + PAGE;
      return {
        about: { ...about, ...(end < text.length && { next_offset: end, length: text.length }) },
        text: text.slice(offset, end),
      };
    },
  },

  create_note: {
    title: "Create Note",
    description: "Create a note. Fails if the path is taken.",
    properties: { path, content },
    required: ["path", "content"],
    run: (context, { path, content }) =>
      change(context, async () => {
        const target = notePath(path);
        await ensureFree(context, target);
        return { path: target, text: content };
      }),
  },

  edit_note: {
    title: "Edit Note",
    description:
      "Replace one passage of a note. old_text must match exactly, line breaks included, and " +
      "occur once; add surrounding text if it does not.",
    properties: {
      path,
      old_text: { type: "string", minLength: 1 },
      new_text: { type: "string" },
    },
    required: ["path", "old_text", "new_text"],
    run: (context, { path, old_text: from, new_text: to }) =>
      change(context, async () => {
        const note = await find(context.store, context.vault, path);
        const { text, restore } = editable(note.body);
        const wanted = from.replaceAll("\r\n", "\n");
        const at = wanted ? text.indexOf(wanted) : -1;
        if (at < 0) throw new Error("old_text was not found; read the note again");
        if (text.indexOf(wanted, at + 1) >= 0) {
          throw new Error("old_text occurs more than once; include more surrounding text");
        }
        const next = text.slice(0, at) + to + text.slice(at + wanted.length);
        return { path: note.path, text: restore(next) };
      }),
  },

  append_note: {
    title: "Append Note",
    description: "Add text at the end of a note, starting on a new line.",
    properties: { path, content },
    required: ["path", "content"],
    run: (context, { path, content }) =>
      change(context, async () => {
        const note = await find(context.store, context.vault, path);
        const { text, restore } = editable(note.body);
        const gap = text === "" || text.endsWith("\n") ? "" : "\n";
        const end = content.endsWith("\n") ? "" : "\n";
        return { path: note.path, text: restore(text + gap + content + end) };
      }),
  },

  update_note: {
    title: "Update Note",
    description:
      "Replace the whole text of a note. Needs the sha256 from read_note, so that changes made " +
      "since then are not overwritten.",
    properties: { path, content, sha256: { type: "string" } },
    required: ["path", "content", "sha256"],
    run: (context, { path, content, sha256 }) =>
      change(context, async () => {
        const note = await find(context.store, context.vault, path);
        if (note.sha256 !== sha256) {
          throw new Error("The note has changed since it was read; read it again");
        }
        return { path: note.path, text: editable(note.body).restore(content) };
      }),
  },

  move_note: {
    title: "Move Note",
    description:
      "Rename a note or move it to another folder. Rewrites [[wiki links]] and relative " +
      "Markdown links in other notes that pointed to it, in the same commit.",
    properties: { path, new_path: { type: "string" } },
    required: ["path", "new_path"],
    run: async (context, { path, new_path: to }) => {
      const { store, vault } = context;
      for (let attempt = 1; ; attempt++) {
        const base = await store.version(vault);
        const note = await find(store, vault, path);
        const target = notePath(to);
        await ensureFree(context, target, note.path);

        const nowSec = Math.floor(Date.now() / 1000);
        const changes = [{ path: target, sha256: note.sha256, modified: nowSec }];
        if (target !== note.path) changes.push({ path: note.path, sha256: null });

        let updatedNotes = 0;
        if (target !== note.path) {
          const all = await store.allNotes(vault);
          for (const other of all) {
            if (other.path === note.path) continue;
            const rewritten = rewriteLinksInText(other.body, other.path, note.path, target);
            if (rewritten.count > 0) {
              const sha256 = await store.putBlob(Buffer.from(rewritten.text, "utf8"));
              changes.push({ path: other.path, sha256, modified: nowSec });
              updatedNotes++;
            }
          }
        }

        try {
          const version = await store.commit(vault, base, "agent", changes);
          return { path: target, sha256: note.sha256, version, updated_notes: updatedNotes };
        } catch (error) {
          if (!(error instanceof VersionConflict) || attempt === ATTEMPTS) throw error;
        }
      }
    },
  },

  delete_note: {
    title: "Delete Note",
    description: "Move a note into the recycle bin (.dayleaf/trash/...). Recoverable from the apps.",
    properties: { path },
    required: ["path"],
    destructive: true,
    run: async (context, { path }) => {
      const { store, vault } = context;
      for (let attempt = 1; ; attempt++) {
        const base = await store.version(vault);
        const note = await find(store, vault, path);
        const nowSec = Math.floor(Date.now() / 1000);
        const trash = trashPath(note.path, nowSec);
        try {
          const version = await store.commit(vault, base, "agent", [
            { path: trash, sha256: note.sha256, modified: nowSec },
            { path: note.path, sha256: null },
          ]);
          return { path: note.path, trashed_to: trash, version };
        } catch (error) {
          if (!(error instanceof VersionConflict) || attempt === ATTEMPTS) throw error;
        }
      }
    },
  },

  day_overview: {
    title: "Day Overview",
    description:
      "Get the diary text, quick thoughts, tasks due on a day (default today), and overdue open tasks.",
    properties: {
      day: { type: "string", description: "YYYY-MM-DD (defaults to today)" },
    },
    readOnly: true,
    async run({ store, vault, timeZone }, { day }) {
      const stamp = day ?? todayIn(timeZone);
      if (!isStamp(stamp)) throw new Error(`Invalid day: ${stamp}`);
      const dPath = diaryPath(stamp);
      const tPath = thoughtsPath(stamp);
      const [diary, thoughtsNote, all] = await Promise.all([
        store.note(vault, dPath),
        store.note(vault, tPath),
        store.allNotes(vault),
      ]);
      const tasksDue = [];
      const overdue = [];
      for (const note of all) {
        for (const task of parseTasks(note.body, note.path)) {
          if (task.day === stamp) tasksDue.push(task);
          else if (task.day && task.day < stamp && !task.done) overdue.push(task);
        }
      }
      return {
        day: stamp,
        diary: diary
          ? { path: diary.path, sha256: diary.sha256, text: editable(diary.body).text }
          : null,
        thoughts: thoughtsNote
          ? parseThoughts(editable(thoughtsNote.body).text).map(({ time, text }) => ({ time, text }))
          : [],
        tasks_due: tasksDue,
        overdue,
      };
    },
  },

  list_tasks: {
    title: "List Tasks",
    description: "List tasks across notes with optional status, date range, tag, and folder filters.",
    properties: {
      status: { type: "string", enum: ["open", "done", "all"], default: "open" },
      from: { type: "string", description: "Start date YYYY-MM-DD inclusive" },
      to: { type: "string", description: "End date YYYY-MM-DD inclusive" },
      tag: { type: "string", description: "Tag name without leading #" },
      folder,
      limit: { type: "integer", minimum: 1, maximum: 500, default: 100 },
    },
    readOnly: true,
    async run({ store, vault }, { status = "open", from, to, tag, folder, limit = 100 }) {
      const notes = await store.allNotes(vault, prefix(folder));
      const tasks = [];
      for (const note of notes) {
        for (const task of parseTasks(note.body, note.path)) {
          if (status === "open" && task.done) continue;
          if (status === "done" && !task.done) continue;
          if (from && (!task.day || task.day < from)) continue;
          if (to && (!task.day || task.day > to)) continue;
          if (tag && !task.tags.includes(tag)) continue;
          tasks.push(task);
          if (tasks.length >= limit) break;
        }
        if (tasks.length >= limit) break;
      }
      return { tasks };
    },
  },

  add_task: {
    title: "Add Task",
    description: "Append a task to 待辦.md (created if missing) or a specified note.",
    properties: {
      text: { type: "string", minLength: 1 },
      day: { type: "string", description: "Optional due date YYYY-MM-DD" },
      tags: { type: "array", items: { type: "string" } },
      path: { type: "string", description: "Target note (defaults to 待辦.md)" },
    },
    required: ["text"],
    run: (context, { text, day, tags = [], path }) =>
      change(context, async () => {
        if (day !== undefined && !isStamp(day)) throw new Error(`Invalid day: ${day}`);
        const target = path ? notePath(path) : INBOX;
        const existing = await context.store.note(context.vault, target);
        const source = taskSource({ body: text, tags, day: day ?? null });
        if (!source) throw new Error("Task text is empty");
        const nextText = existing
          ? appendTask(existing.body, source)
          : appendTask("", source);
        return { path: existing?.path ?? target, text: nextText };
      }),
  },

  update_task: {
    title: "Update Task",
    description:
      "Toggle done or edit a task identified by path and source. Pass day: 'none' to clear the due date.",
    properties: {
      path,
      source: { type: "string", minLength: 1, description: "Exact task text after - [ ] " },
      done: { type: "boolean" },
      text: { type: "string" },
      day: { type: "string", description: "YYYY-MM-DD or 'none' to clear" },
      tags: { type: "array", items: { type: "string" } },
    },
    required: ["path", "source"],
    run: (context, { path, source, done, text, day, tags }) =>
      change(context, async () => {
        const note = await find(context.store, context.vault, path);
        const tasks = parseTasks(note.body, note.path);
        const matched = tasks.find((t) => t.source === source);
        if (!matched) throw new Error("Task not found; read the note or list_tasks again");

        let next = note.body;
        let currentSource = source;
        if (text !== undefined || day !== undefined || tags !== undefined) {
          let nextDay = matched.day;
          if (day === "none") nextDay = null;
          else if (day !== undefined) {
            if (!isStamp(day)) throw new Error(`Invalid day: ${day}`);
            nextDay = day;
          }
          const newSource = taskSource(
            {
              body: text !== undefined ? text : matched.body,
              tags: tags !== undefined ? tags : matched.tags,
              day: nextDay,
            },
            matched.source,
          );
          const replaced = replaceTask(next, matched.line, matched.source, newSource);
          if (replaced === null) throw new Error("Task could not be updated; it may have changed");
          next = replaced;
          currentSource = newSource;
        }
        if (done !== undefined) {
          const toggled = setDone(next, matched.line, currentSource, done);
          if (toggled === null) throw new Error("Task could not be toggled; it may have changed");
          next = toggled;
        }
        return { path: note.path, text: next };
      }),
  },

  write_diary: {
    title: "Write Diary",
    description:
      "Append to or replace a day's diary (日記/YYYY-MM-DD.md). Replace requires sha256 from day_overview or read_note.",
    properties: {
      day: { type: "string", description: "YYYY-MM-DD (defaults to today)" },
      content,
      mode: { type: "string", enum: ["append", "replace"], default: "append" },
      sha256: { type: "string", description: "Required when mode is replace" },
    },
    required: ["content"],
    run: (context, { day, content, mode = "append", sha256 }) =>
      change(context, async () => {
        const stamp = day ?? todayIn(context.timeZone);
        if (!isStamp(stamp)) throw new Error(`Invalid day: ${stamp}`);
        const target = diaryPath(stamp);
        const existing = await context.store.note(context.vault, target);
        if (mode === "replace") {
          if (!sha256) throw new Error("sha256 is required for replace mode");
          if (existing && existing.sha256 !== sha256) {
            throw new Error("The diary has changed since it was read; read it again");
          }
          if (!existing && sha256 !== null) {
            throw new Error("The diary does not exist yet");
          }
          return { path: existing?.path ?? target, text: existing ? editable(existing.body).restore(content) : content };
        }
        if (!existing) return { path: target, text: appendBlocks("", content) };
        const { text, restore } = editable(existing.body);
        return { path: existing.path, text: restore(appendBlocks(text, content)) };
      }),
  },

  add_thought: {
    title: "Add Thought",
    description: "Append a timestamped quick thought to 日記/隨手記/YYYY-MM-DD.md.",
    properties: {
      text: { type: "string", minLength: 1 },
      day: { type: "string", description: "YYYY-MM-DD (defaults to today)" },
      time: { type: "string", description: "HH:MM (defaults to current time in TIME_ZONE)" },
    },
    required: ["text"],
    run: (context, { text, day, time }) =>
      change(context, async () => {
        const stamp = day ?? todayIn(context.timeZone);
        if (!isStamp(stamp)) throw new Error(`Invalid day: ${stamp}`);
        const clock = time ?? timeIn(context.timeZone);
        const block = thoughtSource(text, clock);
        const target = thoughtsPath(stamp);
        const existing = await context.store.note(context.vault, target);
        if (!existing) return { path: target, text: appendBlocks("", block) };
        const { text: cur, restore } = editable(existing.body);
        return { path: existing.path, text: restore(appendBlocks(cur, block)) };
      }),
  },

  note_history: {
    title: "Note History",
    description: "List the changes of a note in the last 90 days, newest first.",
    properties: { path, limit: { type: "integer", minimum: 1, maximum: 200, default: 30 } },
    required: ["path"],
    readOnly: true,
    async run({ store, vault }, { path, limit = 30 }) {
      const versions = await store.history(vault, path, limit);
      return {
        versions: versions.map(({ version, author, at, size, sha256 }) => ({
          version,
          by: author === "agent" ? "agent" : author === "web" ? "web" : "device",
          at: iso(at),
          ...(sha256 === null ? { deleted: true } : { bytes: size }),
        })),
      };
    },
  },
};

/** Tool list as defined by MCP. */
export const TOOLS = Object.entries(definitions).map(
  ([name, { title, description, properties, required = [], readOnly = false, destructive = false }]) => ({
    name,
    title,
    description,
    inputSchema: { type: "object", properties, required, additionalProperties: false },
    annotations: { readOnlyHint: readOnly, destructiveHint: destructive, openWorldHint: false },
  }),
);

/** Runs a tool; `null` if there is none with this name. */
export async function callTool(store, vault, name, args, { timeZone = DEFAULT_TZ, structured = false } = {}) {
  if (!Object.hasOwn(definitions, name)) return null;
  const tool = definitions[name];
  try {
    check(tool, args);
    const result = await tool.run({ store, vault, timeZone }, args);
    const texts =
      typeof result.text === "string"
        ? [JSON.stringify(result.about), result.text]
        : [JSON.stringify(result)];
    return {
      content: texts.map((text) => ({ type: "text", text })),
      ...(structured && { structuredContent: result }),
    };
  } catch (error) {
    return { content: [{ type: "text", text: error.message }], isError: true };
  }
}

function check({ properties, required = [] }, args) {
  for (const name of required) {
    if (args[name] === undefined) throw new Error(`${name} is required`);
  }
  for (const [name, value] of Object.entries(args)) {
    const schema = properties[name];
    if (!schema) throw new Error(`Unknown argument: ${name}`);
    const { type, enum: allowed, minimum = -Infinity, maximum = Infinity } = schema;
    let valid;
    if (type === "integer") {
      valid = Number.isInteger(value) && value >= minimum && value <= maximum;
    } else if (type === "array") {
      valid = Array.isArray(value);
    } else {
      valid = typeof value === type;
    }
    if (valid && allowed && !allowed.includes(value)) valid = false;
    if (!valid) throw new Error(`Invalid ${name}`);
  }
}

/**
 * Writes what `plan` returns: `{ path, text }`, or `{ path, sha256, from }` for a move. If a device
 * writes at the same time, `plan` runs again on the new state.
 */
async function change({ store, vault }, plan) {
  for (let attempt = 1; ; attempt++) {
    const base = await store.version(vault);
    const { path, text, from, sha256 = await store.putBlob(Buffer.from(text)) } = await plan();
    const changes = [{ path, sha256, modified: Math.floor(Date.now() / 1000) }];
    if (from !== undefined && from !== path) changes.push({ path: from, sha256: null });
    try {
      return { path, sha256, version: await store.commit(vault, base, "agent", changes) };
    } catch (error) {
      if (!(error instanceof VersionConflict) || attempt === ATTEMPTS) throw error;
    }
  }
}

async function find(store, vault, path) {
  const note = await store.note(vault, path.normalize("NFC"));
  if (note === null) throw new Error(`There is no note at ${path}`);
  return note;
}

async function ensureFree({ store, vault }, path, except) {
  const taken = await store.blocking(vault, path, except);
  if (taken !== null) throw new Error(`${taken} already exists`);
}

const prefix = (folder = "") => {
  const clean = folder.normalize("NFC").replace(/^\/+|\/+$/g, "");
  return clean && `${clean}/`;
};

const iso = (seconds) => new Date(seconds * 1000).toISOString();

const summary = ({ path, title, modified, size }) => ({
  path,
  title: title ?? nameOf(path),
  modified: iso(modified),
  bytes: size,
});
