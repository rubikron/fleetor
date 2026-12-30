// Markdown drawn as a formatted page while the text stays the document (D-502): marks
// are hidden except where the cursor is. The text is an agent's (D-345), so links go
// nowhere, images show their alt text, HTML stays text, and nothing uses innerHTML.

import { syntaxTree } from "@codemirror/language";
import { StateEffect, StateField, type EditorState, type Extension, type Range } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";

type Node = ReturnType<typeof syntaxTree>["topNode"];

// --- where the marks show -----------------------------------------------------

const setFocused = StateEffect.define<boolean>();
const setPressed = StateEffect.define<boolean>();

interface Where {
  focused: boolean;
  /// While the mouse is down nothing moves under it.
  pressed: boolean;
  /// The cursor whose surroundings show their marks, or -1.
  at: number;
}

const where = StateField.define<Where>({
  create: () => ({ focused: false, pressed: false, at: -1 }),
  update(value, tr) {
    let { focused, pressed } = value;
    for (const e of tr.effects) {
      if (e.is(setFocused)) focused = e.value;
      if (e.is(setPressed)) pressed = e.value;
    }
    const at = !focused || tr.state.readOnly ? -1 : pressed ? (value.at < 0 ? -1 : tr.changes.mapPos(value.at)) : tr.state.selection.main.head;
    return focused === value.focused && pressed === value.pressed && at === value.at ? value : { focused, pressed, at };
  },
});

const pointer = EditorView.domEventHandlers({
  mousedown(event, view) {
    if (event.button !== 0) return;
    view.dispatch({ effects: setPressed.of(true) });
    const up = () => {
      window.removeEventListener("mouseup", up, true);
      setTimeout(() => view.dispatch({ effects: setPressed.of(false) }), 0);
    };
    window.addEventListener("mouseup", up, true);
  },
});

// --- widgets ------------------------------------------------------------------

class Text extends WidgetType {
  constructor(readonly text: string, readonly cls: string) {
    super();
  }
  eq(other: Text) {
    return other.text === this.text && other.cls === this.cls;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = this.cls;
    el.textContent = this.text;
    return el;
  }
  ignoreEvent() {
    return false;
  }
}

class Tick extends WidgetType {
  constructor(readonly on: boolean, readonly label: string, readonly locked: boolean) {
    super();
  }
  eq(other: Tick) {
    return other.on === this.on && other.label === this.label && other.locked === this.locked;
  }
  toDOM(view: EditorView) {
    const slot = document.createElement("span");
    slot.className = "md-slot";
    const box = slot.appendChild(document.createElement("input"));
    box.type = "checkbox";
    box.className = "md-tick";
    box.checked = this.on;
    box.disabled = this.locked;
    box.setAttribute("aria-label", this.label);
    // the text decides whether it is ticked
    box.addEventListener("mousedown", (e) => e.preventDefault());
    box.addEventListener("click", (e) => {
      e.preventDefault();
      const from = view.posAtDOM(slot);
      const line = view.state.doc.lineAt(from);
      const open = line.text.indexOf("[", from - line.from);
      if (open < 0) return;
      const at = line.from + open + 1;
      view.dispatch({ changes: { from: at, to: at + 1, insert: this.on ? " " : "x" }, userEvent: "input" });
    });
    return slot;
  }
  ignoreEvent() {
    return true;
  }
}

interface Cell {
  at: number;
  parts: (string | HTMLElement)[];
}

class Table extends WidgetType {
  constructor(readonly source: string, readonly rows: Cell[][], readonly align: string[]) {
    super();
  }
  eq(other: Table) {
    return other.source === this.source;
  }
  get estimatedHeight() {
    return this.rows.length * 22;
  }
  toDOM(view: EditorView) {
    const wrap = document.createElement("div");
    wrap.className = "md-table";
    const table = wrap.appendChild(document.createElement("table"));
    this.rows.forEach((row, r) => {
      const tr = table.appendChild(document.createElement("tr"));
      this.align.forEach((align, c) => {
        const cell = tr.appendChild(document.createElement(r === 0 ? "th" : "td"));
        if (align) cell.style.textAlign = align;
        if (!row[c]) return;
        cell.dataset.at = String(row[c].at);
        for (const part of row[c].parts) cell.append(typeof part === "string" ? part : part.cloneNode(true));
      });
    });
    wrap.addEventListener("mousedown", (e) => {
      if (view.state.readOnly || e.button !== 0) return;
      e.preventDefault();
      const cell = (e.target as Element).closest<HTMLElement>("[data-at]");
      view.focus();
      view.dispatch({ selection: { anchor: view.posAtDOM(wrap) + Number(cell?.dataset.at ?? 0) } });
    });
    return wrap;
  }
  ignoreEvent() {
    return true;
  }
}

const ENTITIES: Record<string, string> = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#39;": "'", "&apos;": "'", "&nbsp;": "\u00a0" };
const BULLETS = ["•", "◦", "▪"];
const hidden = Decoration.replace({});
const space = Decoration.replace({ widget: new Text(" ", "md-space") });

const children = (node: Node) => {
  const out: Node[] = [];
  for (let c = node.firstChild; c; c = c.nextSibling) out.push(c);
  return out;
};

/// The text a code span shows: no backticks, and no padding space around one.
function codeInside(state: EditorState, node: Node): [number, number] {
  const marks = node.getChildren("CodeMark");
  let from = marks[0]?.to ?? node.from;
  let to = marks.length > 1 ? marks[marks.length - 1].from : node.to;
  const text = state.sliceDoc(from, to);
  if (text.length > 2 && /^ .* $/s.test(text) && text.trim()) {
    from++;
    to--;
  }
  return [from, to];
}

const labelKey = (text: string) => text.replace(/^\[|\]$/g, "").trim().toLowerCase();

/// Where a link goes: its own address, or its reference's when the file defines one.
function target(state: EditorState, node: Node, refs: Map<string, string>): string | null {
  const url = node.getChild("URL");
  if (url) return state.sliceDoc(url.from, url.to);
  const label = node.getChild("LinkLabel");
  const text = label && label.to - label.from > 2 ? state.sliceDoc(label.from, label.to) : state.sliceDoc(node.from, label?.from ?? node.to);
  return refs.get(labelKey(text)) ?? null;
}

/// The end of a link's or image's text, where its `]` is.
const textEnd = (node: Node) => node.getChildren("LinkMark")[1] ?? null;

function inlineParts(state: EditorState, node: Node, from: number, to: number, refs: Map<string, string>): (string | HTMLElement)[] {
  const out: (string | HTMLElement)[] = [];
  let at = from;
  const wrap = (tag: string, c: Node, a: number, b: number) => {
    const el = document.createElement(tag);
    el.append(...inlineParts(state, c, a, b, refs));
    out.push(el);
    return el;
  };
  for (const c of children(node)) {
    if (c.to <= from || c.from >= to) continue;
    if (c.from > at) out.push(state.sliceDoc(at, c.from));
    at = c.to;
    const text = state.sliceDoc(c.from, c.to);
    const end = textEnd(c);
    if (c.name === "StrongEmphasis") wrap("strong", c, c.from, c.to);
    else if (c.name === "Emphasis") wrap("em", c, c.from, c.to);
    else if (c.name === "Strikethrough") wrap("del", c, c.from, c.to);
    else if (c.name === "InlineCode") {
      const code = document.createElement("code");
      code.textContent = state.sliceDoc(...codeInside(state, c)).replace(/\\\|/g, "|");
      out.push(code);
    } else if (c.name === "Link" && end && target(state, c, refs) !== null) {
      const link = wrap("span", c, c.from + 1, end.from);
      link.className = "md-link";
      link.title = target(state, c, refs) ?? "";
    } else if (c.name === "Image" && end) out.push(state.sliceDoc(c.from + 2, end.from));
    else if (c.name === "Escape") out.push(text.slice(1));
    else if (c.name === "Entity") out.push(ENTITIES[text] ?? text);
    else if (/Mark$/.test(c.name)) continue;
    else out.push(text);
  }
  if (at < to) out.push(state.sliceDoc(at, to));
  return out;
}

// --- drawing ------------------------------------------------------------------

interface Drawn {
  marks: DecorationSet;
  /// Hidden text the cursor steps over in one move.
  skipped: DecorationSet;
  /// Tables and rules, drawn as one piece.
  solid: { from: number; to: number }[];
}

function draw(state: EditorState, at: number): Drawn {
  const { doc } = state;
  const out: Range<Decoration>[] = [];
  const skip: Range<Decoration>[] = [];
  const solid: Drawn["solid"] = [];
  /// Classes and styles for whole lines, joined when several apply.
  const lines = new Map<number, { cls: Set<string>; style: string }>();
  const refs = new Map<string, string>();
  const tree = syntaxTree(state);
  const near = (from: number, to: number) => at >= from && at <= to;
  const hide = (from: number, to: number) => from < to && out.push(hidden.range(from, to));
  const step = (from: number, to: number, deco = hidden) => {
    if (from >= to) return;
    out.push(deco.range(from, to));
    skip.push(deco.range(from, to));
  };
  const mark = (from: number, to: number, cls: string, title?: string) =>
    from < to && out.push(Decoration.mark({ class: cls, attributes: title ? { title } : undefined }).range(from, to));
  const line = (pos: number, cls: string, style = "") => {
    const start = doc.lineAt(pos).from;
    const has = lines.get(start) ?? { cls: new Set<string>(), style: "" };
    has.cls.add(cls);
    if (style) has.style = style;
    lines.set(start, has);
  };
  const eachLine = (from: number, to: number, f: (l: ReturnType<typeof doc.lineAt>) => void) => {
    for (let l = doc.lineAt(from); ; l = doc.line(l.number + 1)) {
      f(l);
      if (l.to >= to || l.number === doc.lines) return;
    }
  };

  tree.iterate({
    enter: (n) => {
      if (n.name !== "LinkReference") return n.name === "Document" || n.name === "Blockquote";
      const [label, url] = [n.node.getChild("LinkLabel"), n.node.getChild("URL")];
      if (label && url) refs.set(labelKey(state.sliceDoc(label.from, label.to)), state.sliceDoc(url.from, url.to));
      line(n.from, "md-quiet");
      return false;
    },
  });

  /// The lines of a code block: `inside` is without its fences.
  const code = (node: Node, indent: number, depth: number) => {
    const fences = node.name === "FencedCode" ? node.getChildren("CodeMark") : [];
    const first = doc.lineAt(node.from).number;
    const last = doc.lineAt(node.to).number;
    const closed = fences.length > 1;
    eachLine(node.from, node.to, (l) => {
      line(l.from, "md-code", depth ? `--md-depth:${depth}` : "");
      if (l.number === first) line(l.from, "md-code--first");
      if (l.number === last) line(l.from, "md-code--last");
      const lead = l.text.length - l.text.trimStart().length;
      const isFence = fences.length > 0 && (l.number === first || (closed && l.number === last));
      if (isFence && !near(l.from, l.to)) {
        line(l.from, "md-code--fence");
        step(l.from, l.to);
      } else {
        step(l.from, l.from + Math.min(lead, isFence ? lead : node.name === "CodeBlock" ? indent + 4 : indent));
        if (isFence) mark(l.from + lead, l.to, "md-mark");
      }
    });
  };

  /// A paragraph's own line breaks read as spaces, as Markdown means them.
  const flow = (node: Node, quoted: boolean) => {
    const hard = node.getChildren("HardBreak");
    const text = state.sliceDoc(node.from, node.to);
    for (let i = text.indexOf("\n"); i >= 0; i = text.indexOf("\n", i + 1)) {
      const brk = hard.find((h) => h.from <= node.from + i && h.to >= node.from + i);
      const lead = (quoted ? /^[ \t>]*/ : /^[ \t]*/).exec(text.slice(i + 1))![0].length;
      if (brk) {
        if (!near(brk.from, node.from + i)) hide(brk.from, node.from + i);
        step(node.from + i + 1, node.from + i + 1 + lead);
      } else {
        const trail = text[i - 1] === " " ? 1 : 0;
        step(node.from + i - trail, node.from + i + 1 + lead, space);
      }
    }
  };

  const table = (node: Node) => {
    const from = doc.lineAt(node.from).from;
    const to = doc.lineAt(node.to).to;
    if (near(from, to)) return eachLine(from, to, (l) => line(l.from, "md-source"));
    const cells = (row: Node): Cell[] => {
      const found = row.getChildren("TableCell").map((c) => ({ at: c.from - from, parts: inlineParts(state, c, c.from, c.to, refs) }));
      // the parser drops empty cells, so they are counted between the bars
      const bars = row.getChildren("TableDelimiter").map((d) => d.from);
      const start = bars[0] === row.from ? 0 : -1;
      const columns: Cell[] = [];
      for (let b = start; b < bars.length; b++) {
        const left = b < 0 ? row.from : bars[b] + 1;
        const right = bars[b + 1] ?? row.to;
        if (b === bars.length - 1 && !state.sliceDoc(left, right).trim()) break;
        columns.push(found.find((c) => c.at + from >= left && c.at + from <= right) ?? { at: left - from, parts: [] });
      }
      return columns;
    };
    const header = node.getChild("TableHeader");
    const rule = node.getChildren("TableDelimiter").map((d) => state.sliceDoc(d.from, d.to)).find((t) => t.includes("-")) ?? "";
    const align = rule.replace(/^\s*(>\s*)*\|?|\|?\s*$/g, "").split("|").map((c) => {
      const t = c.trim();
      return t.endsWith(":") ? (t.startsWith(":") ? "center" : "right") : t.startsWith(":") ? "left" : "";
    });
    const rows = [header, ...node.getChildren("TableRow")].flatMap((r) => (r ? [cells(r)] : []));
    solid.push({ from, to });
    out.push(Decoration.replace({ widget: new Table(state.sliceDoc(from, to), rows, align), block: true }).range(from, to));
  };

  const item = (node: Node, depth: number, indent: number, number: number | null): number => {
    const bullet = node.getChild("ListMark");
    if (!bullet) return indent;
    const first = doc.lineAt(bullet.from);
    eachLine(node.from, node.to, (l) => line(l.from, "md-item", `--md-depth:${depth}`));
    line(first.from, "md-item--first");
    // in a quote the space before the bullet belongs to the quote's mark
    if (!state.sliceDoc(first.from, bullet.from).trim()) step(first.from, bullet.from);
    const after = Math.min(bullet.to + 1, first.to);
    const task = node.getChild("Task");
    const box = task?.getChild("TaskMarker");
    if (task && box) {
      const end = Math.min(box.to + 1, first.to);
      if (near(bullet.from, box.to)) mark(bullet.from, end, "md-mark");
      else {
        const label = state.sliceDoc(end, Math.min(first.to, end + 80)).trim() || "Task";
        const tick = new Tick(/x/i.test(state.sliceDoc(box.from, box.to)), label, state.readOnly);
        out.push(Decoration.replace({ widget: tick }).range(bullet.from, end));
      }
    } else if (near(bullet.from, bullet.to)) {
      mark(bullet.from, after, "md-slot md-mark");
    } else {
      const text = number === null ? BULLETS[Math.min(depth, BULLETS.length) - 1] : `${number}${state.sliceDoc(bullet.to - 1, bullet.to)}`;
      out.push(Decoration.replace({ widget: new Text(text, number === null ? "md-slot" : "md-slot md-slot--number") }).range(bullet.from, after));
    }
    return bullet.to + 1 - first.from;
  };

  const inline = (node: Node): void => {
    const shown = near(node.from, node.to);
    const marks = (name: string) => {
      if (!shown) node.getChildren(name).forEach((m) => hide(m.from, m.to));
      else node.getChildren(name).forEach((m) => mark(m.from, m.to, "md-mark"));
    };
    switch (node.name) {
      case "StrongEmphasis":
        mark(node.from, node.to, "md-strong");
        marks("EmphasisMark");
        break;
      case "Emphasis":
        mark(node.from, node.to, "md-em");
        marks("EmphasisMark");
        break;
      case "Strikethrough":
        mark(node.from, node.to, "md-del");
        marks("StrikethroughMark");
        break;
      case "InlineCode": {
        const [from, to] = codeInside(state, node);
        if (shown) mark(node.from, node.to, "md-chip");
        else {
          hide(node.from, from);
          mark(from, to, "md-chip");
          hide(to, node.to);
        }
        return;
      }
      case "Link": {
        const url = target(state, node, refs);
        const end = textEnd(node);
        if (url === null || !end || end.from === node.from + 1) break;
        mark(node.from + 1, end.from, "md-link", url);
        if (shown) {
          mark(node.from, node.from + 1, "md-mark");
          mark(end.from, node.to, "md-mark");
        } else {
          hide(node.from, node.from + 1);
          hide(end.from, node.to);
        }
        break;
      }
      case "Image": {
        const end = textEnd(node);
        if (shown || !end || end.from === node.from + 2) return;
        hide(node.from, node.from + 2);
        hide(end.from, node.to);
        return;
      }
      case "Autolink":
        marks("LinkMark");
        return;
      case "Escape":
        if (!shown) hide(node.from, node.from + 1);
        return;
      case "Entity": {
        const text = ENTITIES[state.sliceDoc(node.from, node.to)];
        if (text && !shown) out.push(Decoration.replace({ widget: new Text(text, "md-entity") }).range(node.from, node.to));
        return;
      }
    }
    children(node).forEach(inline);
  };

  /// `indent` is how far in the text of the enclosing item starts.
  const block = (node: Node, depth: number, indent: number, quoted: boolean): void => {
    const first = doc.lineAt(node.from);
    const heading = /^(?:ATX|Setext)Heading(\d)$/.exec(node.name);
    if (heading) {
      eachLine(node.from, node.to, (l) => line(l.from, `md-h${heading[1]}`));
      const [m] = node.getChildren("HeaderMark");
      if (m && node.name.startsWith("ATX")) {
        const end = Math.min(m.to + 1, first.to);
        if (near(first.from, first.to)) mark(m.from, end, "md-mark");
        else hide(m.from, end);
      } else if (m) {
        if (near(node.from, node.to)) mark(m.from, m.to, "md-mark");
        else step(doc.lineAt(m.from).from - 1, m.to);
      }
      children(node).forEach(inline);
      return;
    }
    switch (node.name) {
      case "FencedCode":
      case "CodeBlock":
        return code(node, indent, depth);
      case "Table":
        return table(node);
      case "HorizontalRule":
        if (near(first.from, first.to)) return;
        line(first.from, "md-rule");
        solid.push({ from: first.from, to: first.to });
        return step(node.from, node.to);
      case "Blockquote":
        eachLine(node.from, node.to, (l) => {
          line(l.from, "md-quote");
          const lead = /^[ \t]*(>[ \t]?)+/.exec(l.text)?.[0].length ?? 0;
          if (near(l.from, l.to)) mark(l.from, l.from + lead, "md-mark");
          else if (!lines.get(l.from)?.cls.has("md-quoted")) step(l.from, l.from + lead);
          line(l.from, "md-quoted");
        });
        return children(node).forEach((c) => block(c, depth, indent, true));
      case "BulletList":
      case "OrderedList": {
        const start = node.name === "OrderedList" ? parseInt(state.sliceDoc(node.from, node.from + 9), 10) : null;
        node.getChildren("ListItem").forEach((it, i) => {
          const inner = item(it, depth + 1, indent, start === null ? null : start + i);
          children(it).forEach((c) => block(c, depth + 1, inner, quoted));
        });
        return;
      }
      case "Task":
      case "Paragraph":
        flow(node, quoted);
        return children(node).forEach(inline);
    }
  };

  const top = children(tree.topNode);
  top.forEach((node, i) => {
    block(node, 0, 0, false);
    // blocks with no blank line between them still get the gap Markdown gives them
    const next = top[i + 1];
    const last = doc.lineAt(node.to);
    if (next && doc.lineAt(next.from).number === last.number + 1) line(last.from, "md-close");
  });

  for (let n = 1; n <= doc.lines; n++) {
    const l = doc.line(n);
    if (l.text.trim() === "" && !lines.get(l.from)?.cls.has("md-code") && doc.lines > 1) line(l.from, "md-gap");
  }
  for (const [from, { cls, style }] of lines) {
    out.push(Decoration.line({ class: [...cls].join(" "), attributes: style ? { style } : undefined }).range(from));
  }
  return { marks: Decoration.set(out, true), skipped: Decoration.set(skip, true), solid };
}

const drawing = StateField.define<Drawn>({
  create: (state) => draw(state, -1),
  update(value, tr) {
    const at = tr.state.field(where).at;
    const same =
      !tr.docChanged &&
      at === tr.startState.field(where).at &&
      syntaxTree(tr.state) === syntaxTree(tr.startState) &&
      tr.state.readOnly === tr.startState.readOnly;
    return same ? value : draw(tr.state, at);
  },
  provide: (f) => [
    EditorView.decorations.from(f, (d) => d.marks),
    EditorView.atomicRanges.of((view) => view.state.field(f, false)?.skipped ?? Decoration.none),
  ],
});

/// The first table or rule passed on the way from one place to another.
export function solidBetween(state: EditorState, from: number, to: number) {
  const { solid } = state.field(drawing);
  if (to > from) return solid.find((s) => s.from > from && s.to < to);
  return [...solid].reverse().find((s) => s.to < from && s.from > to);
}

export const rendered: Extension = [
  where,
  drawing,
  pointer,
  EditorView.focusChangeEffect.of((_state, focusing) => setFocused.of(focusing)),
];
