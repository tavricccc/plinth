import { dayOf, isStamp } from "./days.mjs";

/** Default inbox note for tasks that do not belong to a specific note. */
export const INBOX = "待辦.md";

/** Checks whether `name` (without `#`) is a valid task tag. */
export function isValidTag(name) {
  if (!name) return false;
  return /\p{L}/u.test(name) && /^[\p{L}\p{N}_\-/]+$/u.test(name);
}

function afterCalendar(word) {
  if (!word.startsWith("📅")) return null;
  const rest = word.slice("📅".length);
  return rest.startsWith("\uFE0F") ? rest.slice(1) : rest;
}

/** Splits a task source into `{ body, tags, day, date }` where `date` is `{ sign, start, end }`. */
function parseParts(source) {
  const words = [];
  const tags = [];
  let day = null;
  let date = null;

  const tokens = [];
  let at = 0;
  for (const word of source.split(" ")) {
    if (word.length > 0) tokens.push({ start: at, word });
    at += word.length + 1;
  }

  for (let i = 0; i < tokens.length; i++) {
    const { start, word } = tokens[i];
    if (word.startsWith("#")) {
      const tag = word.slice(1);
      if (isValidTag(tag)) {
        if (!tags.includes(tag)) tags.push(tag);
        continue;
      }
    }
    const joined = word.startsWith("@") ? word.slice(1) : afterCalendar(word);
    const apart = joined === "" && !word.startsWith("@");
    let stamp = null;
    let stampStart = start;
    if (apart && i + 1 < tokens.length) {
      stamp = tokens[i + 1].word;
      stampStart = tokens[i + 1].start;
    } else if (joined !== null) {
      stamp = joined;
      stampStart = start + word.length - joined.length;
    }
    if (stamp !== null && isStamp(stamp)) {
      day = stamp;
      date = {
        sign: source.slice(start, stampStart),
        start: stampStart,
        end: stampStart + stamp.length,
      };
      if (apart) i++;
      continue;
    }
    words.push(word);
  }

  return { body: words.join(" "), tags, day, date };
}

/** Splits `text` into lines while preserving exact line endings (`\r\n`, `\n`, or none). */
function splitLines(text) {
  const lines = [];
  let pos = 0;
  while (pos < text.length) {
    const nl = text.indexOf("\n", pos);
    if (nl === -1) {
      lines.push({ start: pos, end: text.length, content: text.slice(pos), eol: "" });
      break;
    }
    const hasCr = nl > pos && text[nl - 1] === "\r";
    const end = hasCr ? nl - 1 : nl;
    lines.push({
      start: pos,
      end,
      content: text.slice(pos, end),
      eol: hasCr ? "\r\n" : "\n",
    });
    pos = nl + 1;
  }
  return lines;
}

const TASK_LINE = /^([ \t]*)(?:[-*+]|\d+[.)])[ \t]+\[([ xX])\](?:[ \t]+(.*)|)$/;

/**
 * Parses all tasks from `text`, ignoring fenced code blocks.
 * Each task has `{ path, line (0-based), indent, source, body, tags, day, done }`.
 */
export function parseTasks(text, path = "") {
  if (!text.includes("[ ]") && !text.includes("[x]") && !text.includes("[X]")) {
    return [];
  }
  const place = dayOf(path);
  const noteDay = place?.part === "diary" ? place.day : null;
  const lines = splitLines(text);
  const tasks = [];
  let fence = null;

  for (let i = 0; i < lines.length; i++) {
    const raw = lines[i].content;
    const fenceMatch = raw.match(/^ {0,3}(`{3,}|~{3,})/);
    if (fenceMatch) {
      const mark = fenceMatch[1];
      if (fence === null) {
        fence = mark;
      } else if (mark[0] === fence[0] && mark.length >= fence.length) {
        fence = null;
      }
      continue;
    }
    if (fence !== null) continue;

    const match = raw.match(TASK_LINE);
    if (!match) continue;
    const indent = match[1];
    const done = match[2] !== " ";
    const source = (match[3] ?? "").trim();
    const parts = parseParts(source);
    if (!parts.body) continue;
    tasks.push({
      path,
      line: i,
      indent,
      source,
      body: parts.body,
      tags: parts.tags,
      day: parts.day ?? noteDay,
      done,
    });
  }
  return tasks;
}

/**
 * Formats the text after `- [ ] `. If `oldSource` is given, preserves how its date was written
 * (`@`, `📅 `, `📅`) and only replaces the date when body and tags are unchanged.
 */
export function taskSource({ body = "", tags = [], day = null }, oldSource = "") {
  const parts = parseParts(body);
  const last = parseParts(oldSource);
  const allTags = [...parts.tags];
  for (const tag of tags) {
    if (isValidTag(tag) && !allTags.includes(tag)) allTags.push(tag);
  }
  const effectiveDay = day ?? parts.day;

  if (
    effectiveDay &&
    last.date &&
    parts.body === last.body &&
    allTags.length === last.tags.length &&
    allTags.every((t, idx) => t === last.tags[idx])
  ) {
    return oldSource.slice(0, last.date.start) + effectiveDay + oldSource.slice(last.date.end);
  }

  const chunks = [];
  if (parts.body) chunks.push(parts.body);
  for (const tag of allTags) chunks.push(`#${tag}`);
  if (effectiveDay) {
    const sign = parts.date?.sign ?? last.date?.sign ?? "@";
    chunks.push(`${sign}${effectiveDay}`);
  }
  return chunks.join(" ");
}

/** Finds the target line index matching `source`, or `null` if stale or ambiguous. */
function findTaskLine(text, line, source) {
  const lines = splitLines(text);
  const matchesSource = (entry) => {
    const m = entry.content.match(TASK_LINE);
    return m !== null && (m[3] ?? "").trim() === source;
  };
  if (line >= 0 && line < lines.length && matchesSource(lines[line])) {
    return { lines, index: line };
  }
  const found = [];
  for (let i = 0; i < lines.length; i++) {
    if (matchesSource(lines[i])) found.push(i);
  }
  return found.length === 1 ? { lines, index: found[0] } : null;
}

/** Toggles `[ ]` / `[x]` on the task at `line` with `source`. Preserves every other byte. */
export function setDone(text, line, source, done) {
  const located = findTaskLine(text, line, source);
  if (!located) return null;
  const entry = located.lines[located.index];
  const m = entry.content.match(/^([ \t]*(?:[-*+]|\d+[.)])[ \t]+\[)([ xX])(\].*)$/);
  if (!m) return null;
  const nextLine = `${m[1]}${done ? "x" : " "}${m[3]}`;
  return text.slice(0, entry.start) + nextLine + text.slice(entry.end);
}

/** Replaces the task text after `[ ] ` at `line` matching `source`. Preserves every other byte. */
export function replaceTask(text, line, source, newSource) {
  const located = findTaskLine(text, line, source);
  if (!located) return null;
  const entry = located.lines[located.index];
  const m = entry.content.match(/^([ \t]*(?:[-*+]|\d+[.)])[ \t]+\[[ xX]\])[ \t]*(.*)$/);
  if (!m) return null;
  const nextLine = `${m[1]} ${newSource}`;
  return text.slice(0, entry.start) + nextLine + text.slice(entry.end);
}

/** Removes the task line at `line` matching `source`. Preserves every other byte. */
export function removeTask(text, line, source) {
  const located = findTaskLine(text, line, source);
  if (!located) return null;
  const entry = located.lines[located.index];
  const removeEnd = entry.end + entry.eol.length;
  return text.slice(0, entry.start) + text.slice(removeEnd);
}

/** Appends `- [ ] ${source}` to `text`, preserving CRLF if the file uses it. */
export function appendTask(text, source) {
  const clean = source.trim();
  if (!clean) return text;
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  const line = `- [ ] ${clean}${eol}`;
  if (!text) return line;
  const gap = text.endsWith("\n") ? "" : eol;
  return `${text}${gap}${line}`;
}
