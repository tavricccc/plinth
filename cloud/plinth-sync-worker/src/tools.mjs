import { VersionConflict } from "./store.mjs";
import { editable, excerpts, foldCase, nameOf, notePath } from "./text.mjs";

const ATTEMPTS = 5;
/** Characters returned by one read_note call. */
const PAGE = 50_000;

const path = { type: "string", description: "Note path such as 日記/2026-12-20.md" };
const folder = { type: "string", description: "Only notes in this folder, subfolders included" };
const content = { type: "string", description: "Markdown" };

/** Definitions by name: what agents are told, and what the tool does. */
const definitions = {
  list_notes: {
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

  search_notes: {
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
    description:
      "Rename a note or move it to another folder. Links are not rewritten, neither those " +
      "pointing to the note nor relative image paths in it.",
    properties: { path, new_path: { type: "string" } },
    required: ["path", "new_path"],
    run: (context, { path, new_path: to }) =>
      change(context, async () => {
        const note = await find(context.store, context.vault, path);
        const target = notePath(to);
        await ensureFree(context, target, note.path);
        return { path: target, from: note.path, sha256: note.sha256 };
      }),
  },

  note_history: {
    description: "List the changes of a note in the last 90 days, newest first.",
    properties: { path, limit: { type: "integer", minimum: 1, maximum: 200, default: 30 } },
    required: ["path"],
    readOnly: true,
    async run({ store, vault }, { path, limit = 30 }) {
      const versions = await store.history(vault, path, limit);
      return {
        versions: versions.map(({ version, author, at, size, sha256 }) => ({
          version,
          by: author === "agent" ? "agent" : "device",
          at: iso(at),
          ...(sha256 === null ? { deleted: true } : { bytes: size }),
        })),
      };
    },
  },
};

/** Tool list as defined by MCP. */
export const TOOLS = Object.entries(definitions).map(
  ([name, { description, properties, required = [], readOnly = false }]) => ({
    name,
    description,
    inputSchema: { type: "object", properties, required, additionalProperties: false },
    annotations: { readOnlyHint: readOnly, destructiveHint: false, openWorldHint: false },
  }),
);

/** Runs a tool; `null` if there is none with this name. */
export async function callTool(store, vault, name, args) {
  if (!Object.hasOwn(definitions, name)) return null;
  const tool = definitions[name];
  try {
    check(tool, args);
    const result = await tool.run({ store, vault }, args);
    const texts =
      typeof result.text === "string"
        ? [JSON.stringify(result.about), result.text]
        : [JSON.stringify(result)];
    return { content: texts.map((text) => ({ type: "text", text })) };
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
    const { type, minimum = -Infinity, maximum = Infinity } = schema;
    const valid =
      type === "integer"
        ? Number.isInteger(value) && value >= minimum && value <= maximum
        : typeof value === type;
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
  const taken = await store.fileAt(vault, path);
  if (taken !== null && taken !== except) throw new Error(`${taken} already exists`);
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
