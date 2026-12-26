// Reads dates and tags out of what someone types, and writes dates the way people say them.
import { addDays, daysBetween, isStamp, weekday } from "./days.mjs";
import { isValidTag } from "./tasks.mjs";

const DAYS = "日一二三四五六";
const pad = (n) => String(n).padStart(2, "0");

/**
 * `交作業 明天 #學校` -> `{ body: "交作業", day, tags: ["學校"] }`. A date counts at the start or the end,
 * so that a word in the middle of a sentence stays one.
 */
export function readTask(text, today) {
  const tags = [];
  let body = text.trim().replace(/(^|\s)#(\S+)(?=\s|$)/gu, (all, space, tag) => {
    if (!isValidTag(tag)) return all;
    if (!tags.includes(tag)) tags.push(tag);
    return space;
  }).replace(/\s+/g, " ").trim();
  let day = null;
  const forms = [
    [/大後天/, () => addDays(today, 3)], [/後天/, () => addDays(today, 2)],
    [/明天|明日/, () => addDays(today, 1)], [/今天|今日|今晚/, () => today],
    [/(下)?(?:週|周|星期|禮拜)([一二三四五六日天])/, (m) => {
      const wanted = "一二三四五六日".indexOf(m[2] === "天" ? "日" : m[2]);
      const now = (weekday(today) + 6) % 7;
      return addDays(today, m[1] ? 7 - now + wanted : (wanted - now + 7) % 7);
    }],
    [/@?(\d{4}-\d{2}-\d{2})/, (m) => m[1]],
    [/(\d{1,2})(?:\/|月)(\d{1,2})日?/, (m) => {
      const year = Number(today.slice(0, 4));
      const stamp = `${year}-${pad(m[1])}-${pad(m[2])}`;
      return isStamp(stamp) && stamp < today ? `${year + 1}-${stamp.slice(5)}` : stamp;
    }],
  ];
  for (const [form, of] of forms) {
    const match = body.match(new RegExp(`^(?:${form.source})(?=\\s|[^\\d\\s/])\\s*|\\s+(?:${form.source})$`));
    if (!match) continue;
    const found = of(match[0].match(form));
    const rest = (body.slice(0, match.index) + body.slice(match.index + match[0].length)).trim();
    if (!isStamp(found) || !rest) continue;
    [day, body] = [found, rest];
    break;
  }
  return { body, day, tags };
}

export const dateName = (stamp, today) =>
  `${stamp.slice(0, 4) === today.slice(0, 4) ? "" : `${stamp.slice(0, 4)}年`}${Number(stamp.slice(5, 7))}月${Number(stamp.slice(8))}日`;
export const weekdayName = (stamp) => `星期${DAYS[weekday(stamp)]}`;
export const shortWeekday = (stamp) => DAYS[weekday(stamp)];

/** `今天`, `明天`, `星期三`, or the date. */
export function dayName(stamp, today) {
  const away = daysBetween(today, stamp);
  return { [-1]: "昨天", 0: "今天", 1: "明天", 2: "後天" }[away] ?? (away > 2 && away < 7 ? weekdayName(stamp) : dateName(stamp, today));
}
