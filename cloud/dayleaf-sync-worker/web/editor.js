// The Markdown editor of the web app. `npm run build:web` bundles it into public/js/editor.js.
// The text stays plain Markdown; the marks of a line only show while the caret is on it.
import { defaultKeymap, history, historyKeymap, indentLess, indentMore } from "@codemirror/commands";
import { markdown, markdownKeymap, markdownLanguage } from "@codemirror/lang-markdown";
import { HighlightStyle, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { search, searchKeymap } from "@codemirror/search";
import { Annotation, EditorState, RangeSetBuilder, StateField } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, WidgetType, drawSelection, keymap, placeholder } from "@codemirror/view";
import { tags } from "@lezer/highlight";

const fromOutside = Annotation.define();

const colors = HighlightStyle.define([
  { tag: tags.strong, class: "md-strong" },
  { tag: tags.emphasis, class: "md-em" },
  { tag: tags.strikethrough, class: "md-strike" },
  { tag: tags.monospace, class: "md-code" },
  { tag: [tags.link, tags.url], class: "md-link" },
  { tag: tags.processingInstruction, class: "md-mark" },
  { tag: tags.contentSeparator, class: "md-mark" },
]);

class Box extends WidgetType {
  constructor(done) {
    super();
    this.done = done;
  }
  eq(other) {
    return other.done === this.done;
  }
  toDOM(view) {
    const box = document.createElement("button");
    box.className = "check";
    box.type = "button";
    box.setAttribute("role", "checkbox");
    box.setAttribute("aria-checked", this.done);
    box.setAttribute("aria-label", "完成");
    box.innerHTML = '<svg viewBox="0 0 18 18"><path d="m5 9.4 2.8 2.7L13 6.4"/></svg>';
    box.addEventListener("mousedown", (event) => event.preventDefault());
    box.addEventListener("click", () => {
      const at = view.posAtDOM(box);
      const line = view.state.doc.lineAt(at);
      const mark = line.text.match(/\[([ xX])\]/);
      if (!mark) return;
      const from = line.from + mark.index + 1;
      view.dispatch({ changes: { from, to: from + 1, insert: mark[1] === " " ? "x" : " " } });
    });
    return box;
  }
  ignoreEvent() {
    return true;
  }
}

class Dot extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const dot = document.createElement("span");
    dot.className = "md-dot";
    return dot;
  }
}

class Rule extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const rule = document.createElement("span");
    rule.className = "md-rule";
    return rule;
  }
}

class Picture extends WidgetType {
  constructor(source, alt) {
    super();
    Object.assign(this, { source, alt });
  }
  eq(other) {
    return other.source === this.source;
  }
  toDOM(view) {
    // The editor reads changes to its own elements as typing, so only what is inside `box` may change.
    const box = document.createElement("span");
    box.contentEditable = "false";
    const picture = document.createElement("img");
    Object.assign(picture, { className: "md-picture", src: this.source, alt: this.alt, draggable: false });
    picture.addEventListener("load", () => view.requestMeasure());
    picture.addEventListener("error", () => {
      box.className = "md-missing";
      box.textContent = "找不到圖片";
      view.requestMeasure();
    });
    box.append(picture);
    return box;
  }
  ignoreEvent() {
    return false;
  }
}

const IMAGE = /!\[([^\]]*)\]\(\s*<?([^)>\s]+(?: [^)>"\s]+)*)>?(?:\s+"[^"]*")?\s*\)|!\[\[([^\]|]+?\.(?:png|jpe?g|webp|gif|svg|avif))(?:\|[^\]]*)?\]\]/gi;
const WIKI = /(^|[^!])\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g;
const MARKED = /==([^=\n]+)==/g;
const TOKEN = /(^|\s)(#[\p{L}\p{N}_\-/]*\p{L}[\p{L}\p{N}_\-/]*|(?:@|📅\uFE0F? ?)\d{4}-\d{2}-\d{2})(?=\s|$)/gu;

const hide = Decoration.replace({});
const lineOf = (name) => Decoration.line({ class: name });

/** Which decorations the visible text needs. Marks stay on lines that the selection touches. */
function decorate(view, options) {
  const { state } = view;
  const active = new Set();
  if (view.hasFocus) {
    for (const { from, to } of state.selection.ranges) {
      for (let n = state.doc.lineAt(from).number; n <= state.doc.lineAt(to).number; n++) active.add(n);
    }
  }
  const isActive = (at) => active.has(state.doc.lineAt(at).number);
  const found = [];
  const add = (from, to, decoration) => found.push([from, to, decoration]);
  const code = [];

  for (const { from, to } of view.visibleRanges) {
    for (let line = state.doc.lineAt(from); ; line = state.doc.line(line.number + 1)) {
      if (!line.length) add(line.from, null, lineOf("md-blank"));
      if (line.to >= to || line.number === state.doc.lines) break;
    }
    syntaxTree(state).iterate({
      from,
      to,
      enter(node) {
        const { name } = node;
        const heading = name.match(/^(?:ATX|Setext)Heading(\d)$/);
        if (heading) {
          add(state.doc.lineAt(node.from).from, null, lineOf(`md-h md-h${heading[1]}`));
        } else if (name === "HeaderMark" && !isActive(node.from)) {
          const line = state.doc.lineAt(node.from);
          const end = node.from === line.from || /^\s*$/.test(line.text.slice(0, node.from - line.from))
            ? Math.min(node.to + 1, line.to) : node.to;
          add(node.from, end, hide);
        } else if (["EmphasisMark", "StrikethroughMark"].includes(name) && !isActive(node.from)) {
          add(node.from, node.to, hide);
        } else if (name === "CodeMark" && node.node.parent?.name === "InlineCode" && !isActive(node.from)) {
          add(node.from, node.to, hide);
        } else if (name === "InlineCode") {
          code.push([node.from, node.to]);
        } else if (name === "FencedCode" || name === "CodeBlock") {
          code.push([node.from, node.to]);
          const [first, last] = [state.doc.lineAt(node.from).number, state.doc.lineAt(node.to).number];
          for (let n = first; n <= last; n++) {
            add(state.doc.line(n).from, null,
              lineOf(`md-block${n === first ? " is-first" : ""}${n === last ? " is-last" : ""}`));
          }
          return false;
        } else if (name === "Blockquote") {
          for (let n = state.doc.lineAt(node.from).number; n <= state.doc.lineAt(node.to).number; n++) {
            add(state.doc.line(n).from, null, lineOf("md-quote"));
          }
        } else if (name === "QuoteMark" && !isActive(node.from)) {
          add(node.from, Math.min(node.to + 1, state.doc.lineAt(node.from).to), hide);
        } else if (name === "HorizontalRule" && !isActive(node.from)) {
          add(node.from, node.to, Decoration.replace({ widget: new Rule() }));
        } else if (name === "ListMark") {
          const line = state.doc.lineAt(node.from);
          const task = line.text.slice(node.from - line.from).match(/^(?:[-*+]|\d+[.)])[ \t]+\[([ xX])\](?=\s|$)/);
          const depth = Math.min(6, Math.floor(state.sliceDoc(line.from, node.from).replaceAll("\t", "  ").length / 2));
          add(line.from, null, Decoration.line({
            class: task && task[1] !== " " ? "md-item is-done" : "md-item", attributes: { style: `--in:${depth}` },
          }));
          if (task) {
            add(node.from, node.from + task[0].length, Decoration.replace({ widget: new Box(task[1] !== " ") }));
          } else if (/[-*+]/.test(state.sliceDoc(node.from, node.to)) && !isActive(node.from)) {
            add(node.from, node.to, Decoration.replace({ widget: new Dot() }));
          }
        } else if (name === "Link" && !isActive(node.from)) {
          const text = state.sliceDoc(node.from, node.to);
          const parts = text.match(/^\[([\s\S]*)\]\((.*)\)$/);
          if (parts?.[1]) {
            add(node.from, node.from + 1, hide);
            add(node.from + 1, node.from + 1 + parts[1].length,
              Decoration.mark({ class: "md-go", attributes: { "data-go": parts[2].trim().replace(/^<|>$|\s+"[^"]*"$/g, "") } }));
            add(node.from + 1 + parts[1].length, node.to, hide);
          }
        } else if (name === "Table") {
          for (let n = state.doc.lineAt(node.from).number; n <= state.doc.lineAt(node.to).number; n++) {
            add(state.doc.line(n).from, null, lineOf("md-table"));
          }
        }
      },
    });

    const text = state.sliceDoc(from, to);
    const isCode = (at) => code.some(([start, end]) => at >= start && at < end);
    for (const match of text.matchAll(IMAGE)) {
      const start = from + match.index;
      if (isCode(start)) continue;
      const source = options.picture(decode(match[2] ?? match[3]));
      if (!source) continue;
      const widget = new Picture(source, match[1] ?? "");
      if (isActive(start)) add(start + match[0].length, start + match[0].length, Decoration.widget({ widget, side: 1 }));
      else add(start, start + match[0].length, Decoration.replace({ widget }));
    }
    for (const match of text.matchAll(WIKI)) {
      const start = from + match.index + match[1].length;
      const end = from + match.index + match[0].length;
      if (isCode(start)) continue;
      const go = Decoration.mark({ class: "md-go md-wiki", attributes: { "data-note": match[2].trim() } });
      if (isActive(start)) {
        add(start, end, Decoration.mark({ class: "md-link" }));
        continue;
      }
      const shown = match[3] ? start + 2 + match[2].length + 1 : start + 2;
      add(start, shown, hide);
      add(shown, end - 2, go);
      add(end - 2, end, hide);
    }
    for (const match of text.matchAll(MARKED)) {
      const start = from + match.index;
      const end = start + match[0].length;
      if (isCode(start)) continue;
      if (!isActive(start)) {
        add(start, start + 2, hide);
        add(end - 2, end, hide);
      }
      add(start, end, Decoration.mark({ class: "md-lit" }));
    }
    for (const match of text.matchAll(TOKEN)) {
      const start = from + match.index + match[1].length;
      if (!isCode(start)) add(start, start + match[2].length, Decoration.mark({ class: "md-token" }));
    }
  }

  // Line decorations first, then the outer ones; what lies in something hidden is left out.
  const seen = new Set();
  const lines = found.filter(([from, to, d]) => {
    if (to !== null) return false;
    const key = `${from}${d.spec.class}`;
    return !seen.has(key) && seen.add(key);
  });
  const inline = found.filter(([, to]) => to !== null);
  const replaced = inline.filter(([, , d]) => d.point && d !== hide || d === hide).sort((a, b) => a[0] - b[0] || b[1] - a[1]);
  const kept = [];
  let last = -1;
  for (const item of replaced) {
    if (item[0] < last) continue;
    kept.push(item);
    last = Math.max(last, item[1]);
  }
  const marks = inline.filter(([from, to, d]) => !d.point && d !== hide && from < to);
  return Decoration.set(
    [...lines.map(([from, , d]) => d.range(from)), ...kept.map(([a, b, d]) => (a === b ? d.range(a) : d.range(a, b))),
      ...marks.map(([a, b, d]) => d.range(a, b))],
    true,
  );
}

const decode = (path) => {
  try {
    return decodeURIComponent(path);
  } catch {
    return path;
  }
};

function preview(options) {
  return ViewPlugin.fromClass(
    class {
      constructor(view) {
        this.decorations = decorate(view, options);
      }
      update(update) {
        const parsed = syntaxTree(update.startState) !== syntaxTree(update.state);
        if (update.docChanged || update.viewportChanged || update.selectionSet || update.focusChanged || parsed) {
          this.decorations = decorate(update.view, options);
        }
      }
    },
    { decorations: (plugin) => plugin.decorations },
  );
}

/** The properties at the top of a note, which start and end with `---`, stay quiet. */
const properties = StateField.define({
  create: (state) => frontMatter(state),
  update: (value, tr) => (tr.docChanged ? frontMatter(tr.state) : value),
  provide: (field) => EditorView.decorations.from(field),
});

function frontMatter({ doc }) {
  const builder = new RangeSetBuilder();
  if (doc.line(1).text !== "---") return builder.finish();
  for (let n = 2; n <= Math.min(doc.lines, 60); n++) {
    if (doc.line(n).text !== "---") continue;
    for (let i = 1; i <= n; i++) builder.add(doc.line(i).from, doc.line(i).from, lineOf("md-property"));
    break;
  }
  return builder.finish();
}

function wrap(mark) {
  return (view) => {
    const { from, to } = view.state.selection.main;
    const text = view.state.sliceDoc(from, to);
    const around = view.state.sliceDoc(from - mark.length, from) === mark && view.state.sliceDoc(to, to + mark.length) === mark;
    view.dispatch(around
      ? { changes: [{ from: from - mark.length, to: from }, { from: to, to: to + mark.length }] }
      : { changes: { from, to, insert: mark + text + mark }, selection: { anchor: from + mark.length, head: to + mark.length } });
    return true;
  };
}

function toggleTask(view) {
  const line = view.state.doc.lineAt(view.state.selection.main.head);
  const task = line.text.match(/^(\s*)(?:[-*+]|\d+[.)])\s+\[([ xX])\]/);
  if (task) {
    const at = line.from + task[0].length - 2;
    view.dispatch({ changes: { from: at, to: at + 1, insert: task[2] === " " ? "x" : " " } });
  } else {
    const [, indent, item] = line.text.match(/^(\s*)([-*+]\s+)?/);
    view.dispatch({ changes: { from: line.from + indent.length, to: line.from + indent.length + (item?.length ?? 0), insert: "- [ ] " } });
  }
  return true;
}

/**
 * Creates an editor in `parent`. `onChange(text)` follows what the user writes, `onOpen({ note, link })`
 * what is clicked, `picture(path)` gives the address of a picture, and `onFiles(files)` returns the
 * Markdown to insert for pasted ones.
 */
export function createEditor(parent, text, { onChange, onOpen, picture, onFiles, hint = "", focus = false }) {
  const take = (event, view, files, at) => {
    const pictures = [...(files ?? [])].filter((file) => file.type.startsWith("image/"));
    if (!pictures.length) return false;
    event.preventDefault();
    onFiles(pictures).then((insert) => {
      if (insert) view.dispatch({ changes: { from: Math.min(at, view.state.doc.length), insert } });
    });
    return true;
  };
  const crlf = text.includes("\r\n");
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc: text,
      extensions: [
        history(),
        drawSelection(),
        EditorView.lineWrapping,
        markdown({ base: markdownLanguage }),
        syntaxHighlighting(colors),
        properties,
        preview({ picture }),
        search({ top: true }),
        placeholder(hint),
        EditorState.phrases.of({ Find: "尋找", Replace: "取代", next: "下一個", previous: "上一個", all: "全選", "match case": "區分大小寫", regexp: "正規表示式", "by word": "整個字", replace: "取代", "replace all": "全部取代", close: "關閉" }),
        EditorView.contentAttributes.of({ "aria-label": "內容", autocapitalize: "sentences", autocorrect: "on", spellcheck: "false" }),
        keymap.of([
          { key: "Mod-b", run: wrap("**") },
          { key: "Mod-i", run: wrap("*") },
          { key: "Mod-e", run: wrap("`") },
          { key: "Mod-Shift-h", run: wrap("==") },
          { key: "Mod-Enter", run: toggleTask },
          { key: "Tab", run: indentMore, shift: indentLess },
          ...markdownKeymap,
          ...historyKeymap,
          ...searchKeymap,
          ...defaultKeymap,
        ]),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !update.transactions.some((tr) => tr.annotation(fromOutside))) onChange(read());
        }),
        EditorView.domEventHandlers({
          mousedown(event, view) {
            const target = event.target.closest?.("[data-go], [data-note]");
            if (!target || event.button !== 0 || event.shiftKey) return false;
            event.preventDefault();
            onOpen({ note: target.dataset.note, link: target.dataset.go });
            return true;
          },
          paste: (event, view) => take(event, view, event.clipboardData?.files, view.state.selection.main.head),
          drop: (event, view) => take(event, view, event.dataTransfer?.files, view.posAtCoords({ x: event.clientX, y: event.clientY }) ?? view.state.doc.length),
        }),
      ],
    }),
  });
  const read = () => (crlf ? view.state.doc.toString().replaceAll("\n", "\r\n") : view.state.doc.toString());
  if (focus) view.focus();

  return {
    view,
    get text() {
      return read();
    },
    get hasFocus() {
      return view.hasFocus;
    },
    focus: () => view.focus(),
    focusEnd: () => view.dispatch({ selection: { anchor: view.state.doc.length }, scrollIntoView: true }) ?? view.focus(),
    /** Takes a text from elsewhere and only touches what differs, so that the caret stays. */
    replace(next) {
      const [old, text] = [view.state.doc.toString(), next.replaceAll("\r\n", "\n")];
      if (old === text) return;
      let start = 0;
      while (start < old.length && start < text.length && old[start] === text[start]) start++;
      let [a, b] = [old.length, text.length];
      while (a > start && b > start && old[a - 1] === text[b - 1]) [a, b] = [a - 1, b - 1];
      view.dispatch({ changes: { from: start, to: a, insert: text.slice(start, b) }, annotations: fromOutside.of(true) });
    },
    goTo(line) {
      const { from } = view.state.doc.line(Math.min(line + 1, view.state.doc.lines));
      view.dispatch({ selection: { anchor: from }, effects: EditorView.scrollIntoView(from, { y: "start", yMargin: 24 }) });
    },
    destroy: () => view.destroy(),
  };
}
