// What an empty part of the order's page is for, shown where it would be typed (D-503).

import { StateField, type EditorState, type Extension, type Range } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";

const TITLE = "What is this for?";
const SECTIONS: Record<string, string> = {
  "done when": "What is true when it is finished",
  check: "A command, or how to tell",
  situation: "What is known so far",
  assumptions: "Something taken as true",
  approach: "How it will be done. A line starting - [ ] is an option",
  blocks: "An outcome to deliver",
  workers: "What one worker runs, like codex/gpt-5",
  "predicted result": "What you will see if the approach is right",
  "what needs you": "When to stop and ask you",
};
const LIMIT = "no limit set";

class Hint extends WidgetType {
  constructor(readonly text: string) {
    super();
  }
  eq(other: Hint) {
    return other.text === this.text;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = "order__hint";
    el.textContent = this.text;
    el.setAttribute("aria-hidden", "true");
    return el;
  }
  ignoreEvent() {
    return false;
  }
}

/// Nothing but a list marker, a box, or the backticks of a deleted check.
const EMPTY = /^\s*(?:[-*+]|\d+[.)])?(?:\s+\[[ xX]\])?\s*`*\s*$/;

function draw(state: EditorState): DecorationSet {
  // nothing can be filled in on a page that is closed
  if (state.readOnly) return Decoration.none;
  const out: Range<Decoration>[] = [];
  const { doc } = state;
  const hint = (n: number, text: string) => {
    const line = doc.line(n);
    out.push(Decoration.line({ class: "order__hinted" }).range(line.from));
    out.push(Decoration.widget({ widget: new Hint(text), side: 1 }).range(line.to));
  };
  const heads: { n: number; name: string }[] = [];
  for (let n = 1; n <= doc.lines; n++) {
    const name = /^##(?: (.*))?$/.exec(doc.line(n).text);
    if (name) heads.push({ n, name: (name[1] ?? "").trim().toLowerCase() });
  }
  if (/^#\s*$/.test(doc.line(1).text)) hint(1, TITLE);
  heads.forEach(({ n, name }, i) => {
    const end = heads[i + 1]?.n ?? doc.lines + 1;
    const lines = Array.from({ length: end - n - 1 }, (_, k) => n + 1 + k);
    if (name === "limits") {
      for (const l of lines) if (/^\s*[-*+]?\s*\w+:\s*$/.test(doc.line(l).text)) hint(l, LIMIT);
      return;
    }
    if (!SECTIONS[name] || lines.length === 0 || !lines.every((l) => EMPTY.test(doc.line(l).text))) return;
    hint(lines.find((l) => doc.line(l).text.trim()) ?? lines[Math.min(1, lines.length - 1)], SECTIONS[name]);
  });
  return Decoration.set(out, true);
}

export const hints: Extension = StateField.define<DecorationSet>({
  create: draw,
  update: (value, tr) => (tr.docChanged || tr.reconfigured ? draw(tr.state) : value),
  provide: (f) => EditorView.decorations.from(f),
});
