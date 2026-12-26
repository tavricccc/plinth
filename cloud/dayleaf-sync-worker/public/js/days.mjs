const DIARY_FOLDER = "日記";
const THOUGHTS_FOLDER = "日記/隨手記";

/** Number of days in Gregorian `(year, month 1..12)`. */
function daysInMonth(year, month) {
  if (month === 2) {
    return (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0 ? 29 : 28;
  }
  if (month === 4 || month === 6 || month === 9 || month === 11) return 30;
  return 31;
}

/** Parses `YYYY-MM-DD` into `{ year, month, day }`, or `null` for invalid dates. */
function parseStamp(stamp) {
  if (typeof stamp !== "string" || stamp.length !== 10 || stamp[4] !== "-" || stamp[7] !== "-") {
    return null;
  }
  const year = Number(stamp.slice(0, 4));
  const month = Number(stamp.slice(5, 7));
  const day = Number(stamp.slice(8, 10));
  if (
    !Number.isInteger(year) ||
    !Number.isInteger(month) ||
    !Number.isInteger(day) ||
    !/^\d{4}-\d{2}-\d{2}$/.test(stamp)
  ) {
    return null;
  }
  if (month < 1 || month > 12 || day < 1 || day > daysInMonth(year, month)) {
    return null;
  }
  return { year, month, day };
}

/** Civil days since 1970-01-01 (Howard Hinnant's algorithm). */
function toEpochDays({ year, month, day }) {
  const y = year - (month <= 2 ? 1 : 0);
  const era = Math.floor(y / 400);
  const yoe = y - era * 400;
  const doy = Math.floor((153 * (month > 2 ? month - 3 : month + 9) + 2) / 5) + day - 1;
  const doe = yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy;
  return era * 146_097 + doe - 719_468;
}

/** Converts civil days since 1970-01-01 back to `YYYY-MM-DD`. */
function fromEpochDays(days) {
  const z = days + 719_468;
  const era = Math.floor(z / 146_097);
  const doe = z - era * 146_097;
  const yoe = Math.floor((doe - Math.floor(doe / 1460) + Math.floor(doe / 36524) - Math.floor(doe / 146_096)) / 365);
  const y = yoe + era * 400;
  const doy = doe - (365 * yoe + Math.floor(yoe / 4) - Math.floor(yoe / 100));
  const mp = Math.floor((5 * doy + 2) / 153);
  const day = doy - Math.floor((153 * mp + 2) / 5) + 1;
  const month = mp < 10 ? mp + 3 : mp - 9;
  const year = y + (month <= 2 ? 1 : 0);
  return `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

function formatParts(timeZone, date = new Date()) {
  const options = {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
    ...(timeZone ? { timeZone } : {}),
  };
  const map = {};
  for (const part of new Intl.DateTimeFormat("en-CA", options).formatToParts(date)) {
    map[part.type] = part.value;
  }
  return map;
}

/** Returns whether `s` is a valid `YYYY-MM-DD` calendar date. */
export function isStamp(s) {
  return parseStamp(s) !== null;
}

/** Today's `YYYY-MM-DD` in `timeZone` (defaults to local time zone). */
export function todayIn(timeZone) {
  const p = formatParts(timeZone);
  return `${p.year}-${p.month}-${p.day}`;
}

/** Current `HH:MM` in `timeZone` (defaults to local time zone). */
export function timeIn(timeZone) {
  const p = formatParts(timeZone);
  return `${p.hour}:${p.minute}`;
}

/** Shifts `stamp` by `n` calendar days. */
export function addDays(stamp, n) {
  const parsed = parseStamp(stamp);
  if (!parsed) throw new Error(`Invalid date stamp: ${stamp}`);
  return fromEpochDays(toEpochDays(parsed) + n);
}

/** Signed difference in whole calendar days: `b - a`. */
export function daysBetween(a, b) {
  const pa = parseStamp(a);
  const pb = parseStamp(b);
  if (!pa || !pb) throw new Error(`Invalid date stamp: ${!pa ? a : b}`);
  return toEpochDays(pb) - toEpochDays(pa);
}

/** Day of week where `0 = Sunday .. 6 = Saturday`. */
export function weekday(stamp) {
  const parsed = parseStamp(stamp);
  if (!parsed) throw new Error(`Invalid date stamp: ${stamp}`);
  return (((toEpochDays(parsed) + 4) % 7) + 7) % 7;
}

/** Workspace path for a day's diary note. */
export function diaryPath(stamp) {
  return `${DIARY_FOLDER}/${stamp}.md`;
}

/** Workspace path for a day's quick thoughts note. */
export function thoughtsPath(stamp) {
  return `${THOUGHTS_FOLDER}/${stamp}.md`;
}

/** Identifies whether `path` is a diary or quick-thoughts note. */
export function dayOf(path) {
  if (typeof path !== "string") return null;
  const normalized = path.replaceAll("\\", "/").replace(/^\/+/, "");
  const slash = normalized.lastIndexOf("/");
  if (slash < 0) return null;
  const folder = normalized.slice(0, slash);
  const file = normalized.slice(slash + 1);
  if (!file.endsWith(".md")) return null;
  const stem = file.slice(0, -3);
  const part = folder === DIARY_FOLDER ? "diary" : folder === THOUGHTS_FOLDER ? "thoughts" : null;
  if (!part || !isStamp(stem)) return null;
  return { day: stem, part };
}

/** Matches a leading `HH:MM` followed by whitespace or end-of-line. */
function leadingTime(line) {
  if (line.length < 5 || !/^\d{2}:\d{2}/.test(line)) return null;
  const rest = line.slice(5);
  if (rest.length === 0) return { time: line.slice(0, 5), len: 5 };
  const match = rest.match(/^\s+/);
  return match ? { time: line.slice(0, 5), len: 5 + match[0].length } : null;
}

/**
 * Parses quick thoughts from `text`.
 * Each item has `{ start, end, time, text }` with UTF-16 indices in `text`.
 */
export function parseThoughts(text) {
  const thoughts = [];
  let start = 0;

  const finish = (startIdx, endIdx) => {
    const source = text.slice(startIdx, endIdx).trimEnd();
    const parsedTime = leadingTime(source);
    const skip = parsedTime ? parsedTime.len : 0;
    const body = source.slice(skip).trim();
    if (!body) return;
    thoughts.push({
      start: startIdx,
      end: startIdx + source.length,
      time: parsedTime ? parsedTime.time : null,
      text: body,
    });
  };

  let followsBlank = true;
  let idx = 0;
  while (idx < text.length) {
    const nl = text.indexOf("\n", idx);
    const nextNl = nl === -1 ? text.length : nl + 1;
    const line = text.slice(idx, nextNl);
    if (followsBlank && idx > start && leadingTime(line) !== null) {
      finish(start, idx);
      start = idx;
    }
    followsBlank = /^\s*$/.test(line);
    idx = nextNl;
  }
  finish(start, text.length);
  return thoughts;
}

function isListItemLine(line) {
  const trimmed = line.replace(/^[ \t]+/, "");
  if (trimmed.startsWith("- ") || trimmed.startsWith("* ") || trimmed.startsWith("+ ")) {
    return true;
  }
  return /^\d+[.)] /.test(trimmed);
}

/** Appends Markdown `blocks` to `text`. Consecutive list items join with `\n`; otherwise `\n\n`. */
export function appendBlocks(text, blocks) {
  const old = text.trimEnd();
  const next = blocks.replace(/^[\r\n]+|[\r\n]+$/g, "");
  if (!old) return `${next}\n`;
  const lastLine = old.slice(old.lastIndexOf("\n") + 1);
  const firstLine = next.includes("\n") ? next.slice(0, next.indexOf("\n")) : next;
  const joiner = isListItemLine(lastLine) && isListItemLine(firstLine) ? "\n" : "\n\n";
  return `${old}${joiner}${next}\n`;
}

/** Formats a thought entry (`HH:MM body`). */
export function thoughtSource(body, time) {
  const clean = String(body).trim();
  return time ? `${time} ${clean}` : clean;
}

/** Replaces `[start, end)` in `text` with `replacement`. */
export function replaceRange(text, start, end, replacement) {
  return text.slice(0, start) + replacement + text.slice(end);
}

/** Replaces the thought at `range` with `newBody`, keeping its `HH:MM` prefix if present. */
export function replaceThought(text, thought, newBody) {
  if (
    !thought ||
    thought.start < 0 ||
    thought.end > text.length ||
    thought.start > thought.end
  ) {
    return null;
  }
  const source = text.slice(thought.start, thought.end);
  const parsedTime = leadingTime(source);
  const replacement = thoughtSource(newBody, parsedTime ? parsedTime.time : thought.time);
  return replaceRange(text, thought.start, thought.end, replacement);
}

/** Removes the thought at `range` and tidies surrounding blank lines. */
export function removeThought(text, thought) {
  if (
    !thought ||
    thought.start < 0 ||
    thought.end > text.length ||
    thought.start > thought.end
  ) {
    return null;
  }
  const before = text.slice(0, thought.start).trimEnd();
  const after = text.slice(thought.end).trimStart();
  if (!before && !after) return "";
  if (!before) return `${after.replace(/\n+$/, "")}\n`;
  if (!after) return `${before}\n`;
  return `${before}\n\n${after.replace(/\n+$/, "")}\n`;
}
