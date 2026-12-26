import assert from "node:assert/strict";
import { test } from "node:test";

import {
  addDays,
  appendBlocks,
  dayOf,
  daysBetween,
  diaryPath,
  isStamp,
  parseThoughts,
  removeThought,
  replaceThought,
  thoughtSource,
  thoughtsPath,
  timeIn,
  todayIn,
  weekday,
} from "../public/js/days.mjs";
import {
  INBOX,
  appendTask,
  parseTasks,
  removeTask,
  replaceTask,
  setDone,
  taskSource,
} from "../public/js/tasks.mjs";

test("days.mjs validates stamps, computes dates, and parses paths", () => {
  assert.equal(isStamp("2026-12-21"), true);
  assert.equal(isStamp("2024-02-29"), true);
  assert.equal(isStamp("2026-02-29"), false);
  assert.equal(isStamp("2026-02-30"), false);
  assert.equal(isStamp("2026-13-01"), false);
  assert.equal(isStamp("2026-1-1"), false);

  assert.equal(addDays("2026-12-21", 10), "2026-12-31");
  assert.equal(addDays("2026-12-31", 1), "2027-01-01");
  assert.equal(addDays("2026-03-01", -1), "2026-02-28");
  assert.equal(daysBetween("2026-12-21", "2026-12-25"), 4);
  assert.equal(daysBetween("2026-12-25", "2026-12-21"), -4);
  assert.equal(weekday("2026-12-20"), 0); // Sunday
  assert.equal(weekday("2026-12-21"), 1); // Monday

  assert.match(todayIn("Asia/Taipei"), /^\d{4}-\d{2}-\d{2}$/);
  assert.match(timeIn("Asia/Taipei"), /^\d{2}:\d{2}$/);

  assert.equal(diaryPath("2026-12-21"), "日記/2026-12-21.md");
  assert.equal(thoughtsPath("2026-12-21"), "日記/隨手記/2026-12-21.md");
  assert.deepEqual(dayOf("日記/2026-12-21.md"), { day: "2026-12-21", part: "diary" });
  assert.deepEqual(dayOf("日記/隨手記/2026-12-21.md"), { day: "2026-12-21", part: "thoughts" });
  assert.equal(dayOf("日記/2026-02-30.md"), null);
  assert.equal(dayOf("日記/舊/2026-12-21.md"), null);
});

test("days.mjs parses, appends, edits, and removes thoughts", () => {
  const text = "沒有時間的\n\n09:05 第一則\n10:00 還是第一則\n\n第二段\n\n14:20 第三則\n";
  const list = parseThoughts(text);
  assert.equal(list.length, 3);
  assert.deepEqual(
    list.map((t) => t.time),
    [null, "09:05", "14:20"],
  );
  assert.equal(list[1].text, "第一則\n10:00 還是第一則\n\n第二段");
  assert.equal(thoughtSource("新想法", "18:30"), "18:30 新想法");

  const edited = replaceThought(text, list[2], "改過的");
  assert.ok(edited.endsWith("14:20 改過的\n"));
  const removed = removeThought(edited, list[0]);
  assert.ok(removed.startsWith("09:05 第一則"));

  assert.equal(appendBlocks("- a", "- b"), "- a\n- b\n");
  assert.equal(appendBlocks("first", "second"), "first\n\nsecond\n");
});

test("tasks.mjs parses tasks, ignores fenced code, inherits diary day, and preserves bytes", () => {
  assert.equal(INBOX, "待辦.md");
  const diary = [
    "- [ ] 寫日記 #生活",
    "```md",
    "- [ ] code block task",
    "```",
    "- [x] 完成 @2026-12-25 #工作",
    "  - [ ] 子任務 📅 2026-12-26",
  ].join("\r\n") + "\r\n";

  const tasks = parseTasks(diary, "日記/2026-12-20.md");
  assert.equal(tasks.length, 3);
  assert.equal(tasks[0].day, "2026-12-20");
  assert.deepEqual(tasks[0].tags, ["生活"]);
  assert.equal(tasks[0].done, false);
  assert.equal(tasks[1].day, "2026-12-25");
  assert.equal(tasks[1].done, true);
  assert.equal(tasks[2].indent, "  ");
  assert.equal(tasks[2].day, "2026-12-26");

  // Preserves CRLF on toggle/replace/remove/append
  const toggled = setDone(diary, tasks[0].line, tasks[0].source, true);
  assert.ok(toggled.startsWith("- [x] 寫日記 #生活\r\n"));
  assert.equal(setDone(diary, 0, "不存在", true), null);

  const replaced = replaceTask(diary, tasks[1].line, tasks[1].source, "已完成 #工作 @2026-12-30");
  assert.ok(replaced.includes("- [x] 已完成 #工作 @2026-12-30\r\n"));

  const removed = removeTask(diary, tasks[1].line, tasks[1].source);
  assert.ok(!removed.includes("完成 @2026-12-25"));
  assert.ok(removed.includes("\r\n"));

  const appended = appendTask(diary, "新任務");
  assert.ok(appended.endsWith("- [ ] 新任務\r\n"));

  // Keeps original date format when only date changes
  assert.equal(
    taskSource({ body: "買", tags: ["家務"], day: "2026-12-31" }, "買 📅 2026-12-24 #家務"),
    "買 📅 2026-12-31 #家務",
  );
  assert.equal(
    taskSource({ body: "買", tags: ["家務"], day: "2026-12-31" }, "買 @2026-12-24 #家務"),
    "買 @2026-12-31 #家務",
  );
});
