// Small helpers for building the page.

/** `h("button.quiet", { onclick, "aria-label": "…" }, "text", child)`; what is false or null is left out. */
export function h(tag, ...children) {
  const [name, ...classes] = tag.split(".");
  const el = document.createElement(name);
  if (classes.length) el.className = classes.join(" ");
  if (children[0]?.constructor === Object) {
    for (const [key, value] of Object.entries(children.shift())) {
      if (value === false || value == null) continue;
      if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
      else if (key === "style" || key === "dataset") {
        for (const [k, v] of Object.entries(value)) key === "style" ? el.style.setProperty(k, v) : (el.dataset[k] = v);
      } else if (key in el && typeof value !== "string") el[key] = value;
      else if (key === "class") el.className = `${el.className} ${value}`.trim();
      else if (key === "value") el.value = value;
      else el.setAttribute(key, value === true ? "" : value);
    }
    if (name === "button" && !el.hasAttribute("type")) el.type = "button";
  } else if (name === "button") el.type = "button";
  el.append(...children.flat(9).filter((child) => child || child === 0));
  return el;
}

const SHAPES = {
  leaf: '<path d="M5 19c0-9 5-14 14-14 0 9-5 14-14 14Zm0 0 7-7"/>',
  calendar: '<path d="M4 9.5h16M8 3.5v3m8-3v3"/><rect x="4" y="5" width="16" height="15" rx="3.5"/>',
  tasks: '<path d="m4 6.8 1.6 1.6L8.4 5M4 15.8l1.6 1.6 2.8-3.4M12.5 7H20m-7.5 9H20"/>',
  notes: '<path d="M6.5 4h11A1.5 1.5 0 0 1 19 5.500v13a1.5 1.5 0 0 1-1.5 1.500h-11A1.5 1.5 0 0 1 5 18.500v-13A1.5 1.5 0 0 1 6.5 4Zm2.5 5h6m-6 4h4"/>',
  folder: '<path d="M3.5 7.500a2 2 0 0 1 2-2h3.600l2 2.300h7.400a2 2 0 0 1 2 2v7.200a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2Z"/>',
  search: '<circle cx="11" cy="11" r="6"/><path d="m15.5 15.5 4 4"/>',
  settings: '<path d="M4 8h9m5 0h2M4 16h2m5 0h9"/><circle cx="15.5" cy="8" r="2.5"/><circle cx="8.5" cy="16" r="2.5"/>',
  plus: '<path d="M12 5.500v13M5.5 12h13"/>',
  more: '<path d="M6 12h.01M12 12h.01M18 12h.01" stroke-width="2.6"/>',
  back: '<path d="m14 6-6 6 6 6"/>',
  forward: '<path d="m10 6 6 6-6 6"/>',
  down: '<path d="m6 10 6 6 6-6"/>',
  close: '<path d="m7 7 10 10M17 7 7 17"/>',
  pen: '<path d="m5 19 .8-3.800L15.9 5.100a1.6 1.6 0 0 1 2.3 0l.7.7a1.6 1.6 0 0 1 0 2.300L8.8 18.200Z"/>',
};

export function icon(name) {
  const box = document.createElement("span");
  box.className = "icon";
  box.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${SHAPES[name]}</svg>`;
  return box;
}

const CHECK = '<svg viewBox="0 0 18 18" aria-hidden="true"><path d="m5 9.4 2.8 2.7L13 6.4"/></svg>';

export function checkbox(done, label, onToggle) {
  const box = h("button.check", { role: "checkbox", "aria-checked": String(done), "aria-label": label });
  box.innerHTML = CHECK;
  box.addEventListener("click", (event) => {
    event.stopPropagation();
    const next = box.getAttribute("aria-checked") !== "true";
    box.setAttribute("aria-checked", String(next));
    onToggle(next);
  });
  return box;
}

/** A line at the bottom that says what happened, and can take it back. */
export function notice(text, undo) {
  document.querySelector(".notice")?.remove();
  const box = h("div.notice", { role: "status" }, h("span", text),
    undo && h("button", { onclick: () => (box.remove(), undo()) }, "復原"));
  document.querySelector("[data-app]").append(box);
  setTimeout(() => {
    box.classList.add("is-leaving");
    setTimeout(() => box.remove(), 200);
  }, undo ? 6000 : 3200);
}

/** Menu below `anchor`. `items`: `{ text, run, danger }`, or `null` for a gap. */
export function menu(anchor, items) {
  const box = h("div.menu", { popover: "auto", role: "menu" },
    items.map((item) => item
      ? h("button", { role: "menuitem", class: item.danger && "is-danger", onclick: () => (box.hidePopover(), item.run()) }, item.text)
      : h("hr")));
  document.querySelector("[data-app]").append(box);
  box.addEventListener("toggle", (event) => event.newState === "closed" && box.remove());
  box.showPopover();
  const at = anchor.getBoundingClientRect();
  const { offsetWidth: w, offsetHeight: tall } = box;
  box.style.left = `${Math.max(8, Math.min(at.right - w, innerWidth - w - 8))}px`;
  const below = at.bottom + 6;
  box.style.top = `${below + tall > innerHeight - 8 ? Math.max(8, at.top - tall - 6) : below}px`;
  box.querySelector("button")?.focus({ preventScroll: true });
  box.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const all = [...box.querySelectorAll("button")];
    all[(all.indexOf(document.activeElement) + step + all.length) % all.length].focus();
  });
}

/** Asks for one line, or only for a yes when `value` is undefined. Resolves to `null` when cancelled. */
export function ask({ title, detail, value, action, danger, options }) {
  return new Promise((resolve) => {
    let answer = null;
    const field = options
      ? h("select", options.map((option) => h("option", { value: option.value, selected: option.value === value }, option.text)))
      : value !== undefined && h("input", { value, "aria-label": title, autocomplete: "off" });
    const form = h("form", { method: "dialog", onsubmit: (event) => {
      event.preventDefault();
      answer = field ? field.value.trim() : true;
      if (answer || options) box.close();
    } },
    h("h2", title), detail && h("p", detail), field,
    h("div.row", h("button.quiet", { onclick: () => box.close() }, "取消"),
      h("button.main", { type: "submit", class: danger && "is-danger" }, action)));
    const box = h("dialog", { onclose: () => (box.remove(), resolve(answer)),
      onclick: (event) => event.target === box && box.close() }, form);
    document.querySelector("[data-app]").append(box);
    box.showModal();
    field?.select?.();
  });
}
