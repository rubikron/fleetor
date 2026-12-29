// The probe behind `tests/editor.rs` (D-502): what an edit leaves alone, and what a save
// does when the other side changed.

import { history, undo } from "@codemirror/commands";
import { EditorState } from "@codemirror/state";
import { lineBreaks, rawText, readText, setBreaks } from "../../../ui/src/editor/eol";
import { changesBetween } from "../../../ui/src/editor/lineDiff";
import { LiveDoc, type Saved, type SaveResult } from "../../../ui/src/editor/liveDoc";

let seed = 7;
const roll = (n: number) => {
  seed = (seed * 1103515245 + 12345) % 2147483648;
  return Math.floor((seed / 2147483648) * n);
};
const words = (bits: string[], n: number) => Array.from({ length: roll(n) }, () => bits[roll(bits.length)]).join("");
const BITS = ["a", "b ", "# ", "- x", "  ", "é"];
/// A lone \r is an old Mac file's only break: beside a \n the two would read as one.
const BREAKS = [["\n"], ["\r\n"], ["\n", "\r\n"], ["\r"]];

function open(raw: string): EditorState {
  const { text, bom, all } = readText(raw);
  const state = EditorState.create({ doc: text, extensions: [lineBreaks, history()] });
  return state.update({ effects: setBreaks.of({ bom, all, load: 0 }) }).state;
}

/// Where a place in the editor's text is in the file's.
const inFile = (raw: string, at: number) => {
  let i = raw.startsWith("\ufeff") ? 1 : 0;
  for (let n = 0; n < at; n++) i += raw.startsWith("\r\n", i) ? 2 : 1;
  return i;
};

const bytes: string[] = [];
for (let i = 0; i < 4000 && bytes.length < 3; i++) {
  const raw = (roll(5) === 0 ? "\ufeff" : "") + words([...BITS, ...BREAKS[i % 4], ...BREAKS[i % 4], ...BREAKS[i % 4]], 24);
  let state = open(raw);
  if (rawText(state) !== raw) bytes.push(`opened ${JSON.stringify(raw)}`);
  for (let step = 0; step < 3; step++) {
    const was = rawText(state);
    const from = roll(state.doc.length + 1);
    const to = Math.min(state.doc.length, from + roll(6));
    state = state.update({ changes: { from, to, insert: words(["c", " ", "\n"], 5) } }).state;
    const now = rawText(state);
    if (!now.startsWith(was.slice(0, inFile(was, from))) || !now.endsWith(was.slice(inFile(was, to)))) bytes.push(JSON.stringify({ was, now, from, to }));
  }
  for (let n = 0; n < 5; n++) undo({ state, dispatch: (tr) => (state = tr.state) });
  if (rawText(state) !== raw) bytes.push(`undone ${JSON.stringify([raw, rawText(state)])}`);
}

const diffs: string[] = [];
for (let i = 0; i < 4000 && diffs.length < 3; i++) {
  const before = words(["a\n", "b\n", "c\n", "d", "\n", "e\n"], 30);
  const after = roll(4) === 0 ? words(["a\n", "b\n", "x"], 30) : before.split("\n").flatMap((l) => (roll(6) === 0 ? [] : roll(6) === 0 ? [l, "new"] : [l])).join("\n");
  const state = EditorState.create({ doc: before });
  if (state.update({ changes: changesBetween(before, after) }).state.doc.toString() !== after) diffs.push(JSON.stringify([before, after]));
}
const twoEdits = changesBetween("top\n\nkeep this\n\nend", "Top!\n\nkeep this\n\nthe end").length;

/// A file on a disk that answers when told to.
async function live() {
  const disk = { text: "base", version: 1, writes: 0, fail: "" };
  let release: (() => void) | null = null;
  const gate = { hold: false };
  const save = async (from: Saved, text: string): Promise<SaveResult> => {
    if (gate.hold) await new Promise<void>((r) => (release = r));
    if (disk.fail) throw new Error(disk.fail);
    disk.version++;
    if (disk.text !== from.text) return { changed: { text: disk.text, version: disk.version } };
    disk.writes++;
    disk.text = text;
    return { saved: { text, version: disk.version } };
  };
  const doc = new LiveDoc({ name: "a.md", start: { text: "base", version: 1 }, save });
  const agent = (text: string) => ({ text: (disk.text = text), version: ++disk.version });
  const said: Record<string, unknown> = {};

  await doc.flush();
  doc.edit("base+");
  doc.edit("base");
  await doc.flush();
  said.untouched = disk.writes;

  gate.hold = true;
  doc.edit("one");
  const saving = doc.flush();
  await Promise.resolve();
  doc.edit("one two");
  // heard late: the text from before this save
  doc.offer({ text: "base", version: 1 });
  gate.hold = false;
  release!();
  said.typedWhileSaving = [await saving, disk.text, doc.state.text, doc.state.dirty];

  doc.offer(agent("theirs"));
  said.idle = [doc.state.text, doc.state.load, doc.state.dirty];

  doc.edit("mine");
  agent("theirs 2");
  said.conflict = [await doc.flush(), disk.text, doc.state.text, doc.state.theirs];
  doc.edit("mine, more");
  said.stillTyping = [await doc.flush(), disk.text];
  doc.keepMine();
  await doc.flush();
  said.keptMine = [disk.text, doc.state.dirty, doc.state.theirs];

  doc.edit("again");
  doc.offer(agent("theirs 3"));
  doc.useTheirs();
  said.tookTheirs = [disk.text, doc.state.text, doc.state.dirty];

  disk.fail = "disk full";
  doc.edit("kept");
  said.failed = [await doc.flush(), doc.state.text, doc.state.error];
  disk.fail = "";
  said.recovered = [await doc.flush(), disk.text, doc.state.error];

  doc.auto = false;
  doc.edit("by hand");
  said.byHand = [await doc.flush(), disk.text, await doc.save(), disk.text];
  return said;
}

void live().then((said) => console.log(JSON.stringify({ bytes, diffs, twoEdits, ...said })));
