// CodeMirror keeps every line break as \n. This keeps what each one was in the file,
// so an edit leaves every other byte alone (D-502).

import { invertedEffects } from "@codemirror/commands";
import { StateEffect, StateField, type EditorState, type Extension } from "@codemirror/state";

interface Breaks {
  bom: boolean;
  /// One break for the whole file, or, when they differ, one per line but the last.
  all: string | string[];
  /// Goes up with each text taken from outside; older undo steps no longer fit it.
  load: number;
}

export function readText(raw: string): { text: string; bom: boolean; all: string | string[] } {
  const bom = raw.startsWith("\ufeff");
  const body = bom ? raw.slice(1) : raw;
  const found = body.match(/\r\n?|\n/g) ?? [];
  const mixed = found.some((b) => b !== found[0]);
  return { text: body.replace(/\r\n?/g, "\n"), bom, all: mixed ? found : (found[0] ?? "\n") };
}

export const setBreaks = StateEffect.define<Breaks>();

const breaks = StateField.define<Breaks>({
  create: () => ({ bom: false, all: "\n", load: 0 }),
  update(value, tr) {
    for (const e of [...tr.effects].reverse()) if (e.is(setBreaks) && e.value.load >= value.load) return e.value;
    if (!tr.docChanged || typeof value.all === "string") return value;
    const old = value.all;
    const next: string[] = [];
    let kept = 0;
    tr.changes.iterChanges((fromA, toA, _fromB, _toB, inserted) => {
      const first = tr.startState.doc.lineAt(fromA).number - 1;
      const last = tr.startState.doc.lineAt(toA).number - 1;
      for (; kept < first; kept++) next.push(old[kept]);
      const own = old[first] ?? old[first - 1] ?? "\n";
      for (let i = 1; i < inserted.lines; i++) next.push(own);
      kept = Math.max(kept, last);
    });
    for (; kept < old.length; kept++) next.push(old[kept]);
    return { ...value, all: next };
  },
});

/// The file's own text, byte for byte where nothing was typed.
export function rawText(state: EditorState): string {
  const { bom, all } = state.field(breaks);
  const start = bom ? "\ufeff" : "";
  if (typeof all === "string") return start + state.doc.sliceString(0, state.doc.length, all);
  const lines = state.doc.toString().split("\n");
  return start + lines.map((line, i) => line + (i < lines.length - 1 ? (all[i] ?? "\n") : "")).join("");
}

export const lineBreaks: Extension = [
  breaks,
  // undoing a removed line brings back the break it had
  invertedEffects.of((tr) => {
    const was = tr.startState.field(breaks);
    return tr.docChanged && typeof was.all !== "string" ? [setBreaks.of(was)] : [];
  }),
];
