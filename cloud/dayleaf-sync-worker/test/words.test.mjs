import assert from "node:assert/strict";
import { test } from "node:test";
import { dayName, readTask } from "../public/js/words.mjs";

const today = "2026-12-27"; // a Sunday
test("reads dates and tags at either end", () => {
  const read = (text) => readTask(text, today);
  assert.deepEqual(read("交作業 明天 #學校"), { body: "交作業", day: "2026-12-28", tags: ["學校"] });
  assert.deepEqual(read("明天交作業"), { body: "交作業", day: "2026-12-28", tags: [] });
  assert.equal(read("週三 開會").day, "2026-12-30");
  assert.equal(read("開會 下週三").day, "2026-12-30");
  assert.equal(read("繳費 1/5").day, "2027-01-05");
  assert.equal(read("買票 12月30日").day, "2026-12-30");
  assert.equal(read("買票 @2027-02-01").day, "2027-02-01");
  assert.deepEqual(read("準備明天的報告"), { body: "準備明天的報告", day: null, tags: [] });
  assert.deepEqual(read("明天"), { body: "明天", day: null, tags: [] });
  assert.deepEqual(read("讀 C#"), { body: "讀 C#", day: null, tags: [] });
});
test("names days", () => {
  assert.equal(dayName("2026-12-30", today), "星期三");
  assert.equal(dayName("2027-02-01", today), "2027年2月1日");
});
