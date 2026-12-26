// The app: where someone is, what stands around the pages, and the keys that work everywhere.
import { h, icon } from "./ui.js";
import * as store from "./store.js";
import { todayIn } from "./days.mjs";
import * as pages from "./pages.js";

const app = document.querySelector("[data-app]");
const PLACES = [
  ["today", "今天", "leaf"],
  ["calendar", "日曆", "calendar"],
  ["tasks", "待辦", "tasks"],
  ["notes", "筆記", "notes"],
];

const parts = () => location.hash.slice(2).split("/").map((part) => {
  try {
    return decodeURIComponent(part);
  } catch {
    return part;
  }
});
const placeOf = ([name]) => ({ day: "today", note: "notes" })[name] ?? name;

const side = h("aside.side");
const sheet = h("main.sheet");
const tabs = h("nav.tabs", { "aria-label": "主要導覽" });
app.append(side, sheet, tabs);

let page = null;
let shown = "";
/** Where each page was scrolled to, so that going back returns to the same place. */
const places = new Map();

function link([name, text, shape], current, count) {
  return h("a", { href: `#/${name}`, "aria-current": current === name && "page" }, icon(shape), h("span.text", text),
    count > 0 && h("span.count.num", String(count)));
}

function drawAround() {
  const route = parts();
  const current = placeOf(route);
  const today = todayIn();
  const due = store.tasks().filter((task) => !task.done && task.day && task.day <= today).length;
  const recent = store.all().filter(({ path }) => pages.isOwnNote(path)).sort((a, b) => b.modified - a.modified).slice(0, 12);
  const status = { offline: "離線，內容已存在這台裝置", saving: "", waiting: "", idle: "" }[store.syncStatus()];
  const list = h("div.scroll", recent.length > 0 && h("h2", "最近的筆記"),
    recent.map(({ path }) => h("a", { href: pages.toNote(path), "aria-current": route[0] === "note" && route.slice(1).join("/") === path && "page" },
      h("span.text", store.nameOf(path)))));
  const at = side.querySelector(".scroll")?.scrollTop ?? 0;
  side.replaceChildren(
    h("a.find", { href: "#/search", "aria-current": current === "search" && "page" }, icon("search"), h("span.text", "搜尋")),
    h("nav", { "aria-label": "主要導覽" }, PLACES.map((place) => link(place, current, place[0] === "tasks" ? due : 0))),
    list,
    h("div.foot", h("span.state", status), h("a.round", { href: "#/settings", "aria-label": "設定", style: { width: "34px", padding: "0" } }, icon("settings"))),
  );
  list.scrollTop = at;
  tabs.replaceChildren(...PLACES.map((place) => link(place, current, 0)));
}

function show() {
  const route = parts();
  if (!route[0]) return location.replace("#/today");
  const key = location.hash;
  if (page && key !== shown) {
    places.set(shown, page.el.querySelector(".scroll")?.scrollTop ?? 0);
    page.leave?.();
  }
  shown = key;
  const make = pages[{ today: "today", day: "today", calendar: "calendar", tasks: "tasks", notes: "library", note: "note", search: "search", settings: "settings" }[route[0]] ?? "today"];
  page = make(route.slice(1));
  sheet.replaceChildren(page.el);
  const scroller = page.el.querySelector(".scroll");
  if (scroller && places.has(key)) scroller.scrollTop = places.get(key);
  page.entered?.();
  document.title = page.title ? `${page.title} · Dayleaf` : "Dayleaf";
  drawAround();
}

addEventListener("hashchange", show);
store.onChange((paths) => {
  drawAround();
  if (paths) page?.update?.(paths);
});

app.addEventListener("focusin", (event) => app.classList.toggle("is-typing", event.target.matches("input:not([type=date]), textarea, [contenteditable=true]")));
app.addEventListener("focusout", () => app.classList.remove("is-typing"));

addEventListener("keydown", (event) => {
  const mod = event.ctrlKey || event.metaKey;
  if (mod && !event.shiftKey && !event.altKey) {
    const key = event.key.toLowerCase();
    if (key === "k" || key === "p") location.hash = "#/search";
    else if (["1", "2", "3", "4"].includes(key)) location.hash = `#/${PLACES[key - 1][0]}`;
    else if (key === "s") store.flush();
    else return;
    event.preventDefault();
    return;
  }
  if (event.target.closest("input, textarea, select, [contenteditable=true], dialog, [popover]")) return;
  page?.key?.(event);
});

// The day changes while the app stays open.
let day = todayIn();
setInterval(() => {
  if (todayIn() === day) return;
  day = todayIn();
  if (parts()[0] === "today" && !document.activeElement?.closest(".editor, .entry")) show();
}, 20_000);

await store.start();
show();
