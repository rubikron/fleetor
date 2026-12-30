// The Fleet view's derivations and markup (D-499), printed as JSON for fleet_view_renders.rs.

import { renderToStaticMarkup } from "react-dom/server";
import { replayBoard } from "../../../ui/src/fleet/board";
import { partsOf } from "../../../ui/src/fleet/view/parts";
import { prepare, stateAt, type RunInput } from "../../../ui/src/fleet/view/model";
import { route, type Box, type End, type Point } from "../../../ui/src/fleet/view/routes";
import { MAP_FIT, TIME_FIT, clampZoom, timeWindow, zoomAt, zoomTime } from "../../../ui/src/fleet/view/zoom";
import { answerDraft, isQuestion, sendAnswer, setAnswerText } from "../../../ui/src/fleet/answers";
import { askItems, promptItems, type NeedsYouItem } from "../../../ui/src/fleet/needsYou";
import { QuestionAnswer } from "../../../ui/src/components/QuestionAnswer";
import { MiniMap, MiniTimeline } from "../../../ui/src/shell/fleet/Mini";
import type { ChainEvent, ChainEntry, FleetEvent } from "../../../ui/src/fleet/types";

let seq = 0;
const at = (t: number) => t * 1000;
const chain: ChainEvent[] = [];
const entry = (t: number, task: number, from: string, e: unknown) =>
  chain.push({ seq: ++seq, type: "chain", task, from, at: at(t), run: "r", lineage: "r", entry: e as ChainEntry } as ChainEvent);
const open = (t: number, task: number, from: string, outcome: string, parent?: number, kind = "task") =>
  entry(t, task, from, { entry: "opened", block: { kind, outcome, technical: [], vision: [], parent } });
const take = (t: number, task: number, from: string, files: string[] = []) => entry(t, task, from, { entry: "taken-up", files });

open(1, 1, "operator", "Guests can buy without an account", undefined, "goal");
open(2, 2, "orch", "Guest cart", 1);
open(2, 3, "orch", "Payment", 1);
open(2, 9, "orch", "Unrelated chore");
take(3, 2, "worker-1", ["cart.ts"]);
take(4, 3, "worker-2", ["cart.ts"]);
open(5, 4, "worker-1", "Cart survives a reload", 1);
open(6, 5, "worker-3", "Something new", 1);
entry(7, 3, "worker-2", { entry: "released", reason: "split" });
open(8, 6, "worker-2", "Posted after letting go", 1);
entry(9, 2, "worker-1", { entry: "receipt", check: "npm test", status: "exit 1", commit: "c1", accepted: false });

const messages: RunInput["messages"] = [];
const times = new Map<number, number>();
const say = (t: number, from: string, to: string, body: string, accepted = true) => {
  const n = ++seq;
  times.set(n, at(t));
  messages.push({ type: "message", seq: n, id: `m${n}`, from, to, body, accepted } as RunInput["messages"][number]);
};
say(4.8, "worker-1", "worker-2", "We both edit cart.ts.");
say(11, "worker-2", "operator", "Keep old orders?", false);
say(12, "operator", "worker-2", "Yes.", false);

const marks: FleetEvent[] = [];
const input: RunInput = { chain, messages, marks, at: (n) => times.get(n) ?? 0, attention: [], boot: ["orch", "worker-1", "worker-2", "worker-3"], harness: {}, git: new Map() };
const prepared = prepare(input);
const live = { attention: {}, statuses: {}, suspended: [] };
const now = stateAt(prepared, at(20), live, 1000);
const early = stateAt(prepared, at(4.5), null, 1000);
const empty = stateAt(prepare({ ...input, chain: [], messages: [] }), at(1), live, 1000);

// Three parts in a row and one below: no segment may run through a card or a part's text.
const region = (i: number, row: number): Box => ({ x: i * 214, y: 100 + row * 214, w: 200, h: 200 });
const cardIn = (r: Box, n: number): Box => ({ x: r.x + 10, y: r.y + 40 + n * 50, w: 180, h: 44 });
const end = (i: number, row: number, n = 0): End => ({ kind: "part", region: region(i, row), card: cardIn(region(i, row), n) });
const you: End = { kind: "head", card: { x: 0, y: 0, w: 100, h: 60 } };
const orch: End = { kind: "head", card: { x: 140, y: 0, w: 180, h: 60 } };
const layout = { gap: 7, headBottom: 80, width: 628 };
const cards: End[] = [end(0, 0), end(0, 0, 1), end(1, 0), end(2, 0), end(0, 1), end(2, 1), you, orch];
const inside = (b: Box, [x1, y1]: Point, [x2, y2]: Point) =>
  Math.max(x1, x2) > b.x + 1 && Math.min(x1, x2) < b.x + b.w - 1 && Math.max(y1, y2) > b.y + 1 && Math.min(y1, y2) < b.y + b.h - 1;
const crossings: string[] = [];
let slanted = 0;
for (const a of cards)
  for (const b of cards) {
    if (a === b) continue;
    const points = route(a, b, layout);
    for (let i = 1; i < points.length; i++) {
      if (points[i][0] !== points[i - 1][0] && points[i][1] !== points[i - 1][1]) slanted++;
      for (const c of cards) if (inside(c.card, points[i - 1], points[i])) crossings.push(`${JSON.stringify(a.card)} to ${JSON.stringify(b.card)}`);
      for (const r of [region(1, 0), region(1, 1)])
        if (a.region?.x !== r.x && b.region?.x !== r.x && inside(r, points[i - 1], points[i])) crossings.push("through a part");
    }
  }

const zoomed = zoomAt(MAP_FIT, 2, 100, 50, 400, 300);
const win = timeWindow(TIME_FIT, 0, 100_000, 36_000, true);
const held = zoomTime(TIME_FIT, win, 2, 0.5);
const after = timeWindow(held, 0, 100_000, 36_000, true);

const question: NeedsYouItem = { key: "prompt:worker-2:2", kind: "prompt", seat: "worker-2", text: "Keep old orders?", ask: null, choices: [], link: null, raised_ms: null };
const logged: NeedsYouItem = { ...question, key: "assumption:1", kind: "trigger", choices: [{ id: "allow", label: "Allow" }] };
const limit: NeedsYouItem = { ...question, key: "limit:spend", kind: "limit", seat: null };

const asked: FleetEvent[] = [{ seq: 1, type: "ask-opened", n: 12, at: 1, question: "Keep them?", order: "every invoice exports" }];

const calls: [string, unknown][] = [];
let outcome = "undelivered";
(globalThis as any).window = {
  __TAURI_INTERNALS__: {
    invoke: async (cmd: string, args: unknown) => {
      calls.push([cmd, args]);
      return cmd === "fleet_send" ? { outcome, id: "x", detail: "not running" } : null;
    },
  },
};

const prompt = (body: string): FleetEvent[] => [
  { type: "message", seq: 1, id: "a", from: "worker-2", to: "operator", body: "Keep?", accepted: false } as FleetEvent,
  { type: "message", seq: 2, id: "b", from: "operator", to: "worker-2", body, accepted: body === "yes" } as FleetEvent,
];

const reply = (body: string): FleetEvent[] => [
  ...prompt("yes"),
  { type: "message", seq: 3, id: "c", from: "worker-2", to: "operator", body, accepted: false } as FleetEvent,
];

async function main() {
  setAnswerText("seat:worker-2", "  Only after they confirm.\nThe address. ");
  const failed = await sendAnswer(question);
  const kept = answerDraft("seat:worker-2");
  outcome = "accepted";
  const sent = await sendAnswer(question);
  const emptied = answerDraft("seat:worker-2").text;
  setAnswerText("seat:worker-2", "   ");
  const blank = await sendAnswer(question);
  const before = calls.length;
  setAnswerText("assumption:1", "Use the vendored one.");
  await sendAnswer(logged);
  const beforeAsk = calls.length;
  setAnswerText("ask:12", "Leave them out");
  const askSent = await sendAnswer(askItems(asked)[0]);

  console.log(
    JSON.stringify({
      parts: Object.fromEntries(partsOf(replayBoard(chain), 1)),
      partNames: now.parts.map((p) => p.name),
      workerWords: now.workers.map((w) => `${w}:${now.seats[w].word}`),
      earlyTasks: early.tasks.size,
      earlyMoments: early.moments.map((m) => m.name),
      moments: now.moments.map((m) => m.name),
      says: now.moments.map((m) => m.say),
      asking: [...now.asking],
      refused: now.msgs.filter((m) => m.refused).map((m) => m.from),
      emptyTasks: empty.anyTask,
      crossings,
      slanted,
      zoomed: [zoomed.k, zoomed.x, zoomed.y],
      clamped: [clampZoom(9), clampZoom(0.2)],
      heldBefore: win.from + win.span * 0.5,
      heldAfter: after.from + after.span * 0.5,
      questions: [question, logged, limit, { ...question, seat: "orch" }, askItems(asked)[0]].map(isQuestion),
      failed,
      keptText: kept.text,
      keptError: kept.error,
      sent,
      emptied,
      blank,
      calls: calls.slice(0, before),
      loggedCalls: calls.slice(before, beforeAsk),
      askSent,
      askCalls: calls.slice(beforeAsk),
      refusedAnswers: [promptItems(prompt("no")).length, promptItems(prompt("yes")).length],
      replies: ["Done, adding that.", "Which address?"].map((body) => promptItems(reply(body)).length),
      open: renderToStaticMarkup(<QuestionAnswer item={{ ...question, seat: "worker-7", key: "prompt:worker-7:1" }} />),
      choosing: renderToStaticMarkup(<QuestionAnswer item={logged} />),
      miniMap: renderToStaticMarkup(<MiniMap st={now} />),
      miniTimeline: renderToStaticMarkup(<MiniTimeline st={now} />),
    }),
  );
}
main();
