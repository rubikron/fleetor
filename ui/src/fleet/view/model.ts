// The Fleet view's state at any moment of the run, derived from recorded events (D-499).
// Pure: the run's events go in once (`prepare`), `stateAt` reads one instant.

import { replayBoard, type TaskRecord } from "../board";
import { openAsks } from "../needsYou";
import { declaredFiles, overlaps } from "../overlap";
import { stageSteps, type StageGit } from "../stages";
import { paneWord } from "../../lib/attention";
import { harnessName } from "../../lib/names";
import {
  OPERATOR,
  ORCH,
  type AttentionMap,
  type AttentionState,
  type ChainEvent,
  type FleetEvent,
  type MessageEvent,
  type PaneId,
  type PaneStatus,
} from "../types";
import { OTHER_PART, partId, partsOf } from "./parts";

export type TaskState = "open" | "doing" | "failed" | "passed" | "merged" | "dropped";

export interface ViewTask {
  number: number;
  title: string;
  full: string;
  end: string;
  state: TaskState;
  owner: PaneId | null;
  files: string[];
  part: string;
}

export interface ViewPart {
  id: string;
  name: string;
  full: string;
  end: string;
  tasks: ViewTask[];
}

export interface ViewMsg {
  id: string;
  seq: number;
  t: number;
  from: PaneId;
  /// `all` for a broadcast's legs, collapsed into one.
  to: PaneId;
  body: string;
  part: string | null;
  thread: string;
  /// The addressee's pane did not take it.
  refused: boolean;
}

export interface Span {
  from: number;
  to: number | null;
  task: number;
  state: "doing" | "failed" | "passed";
}

export interface Seat {
  name: PaneId;
  harness: string;
  word: string;
  urgent: boolean;
  suspended: boolean;
  task: ViewTask | null;
  history: Span[];
}

export interface Receipt {
  t: number;
  who: PaneId;
  task: number;
  part: string;
  check: string;
  status: string;
  commit: string | null;
}

export interface Change {
  t: number;
  task: number;
  dropped: boolean;
}

export const MOMENT_NAMES = [
  "Goal",
  "Claims",
  "Better split",
  "Same file",
  "Question",
  "Teammates",
  "Failed check",
  "Your call",
  "Handoff",
] as const;

export interface Moment {
  t: number;
  name: (typeof MOMENT_NAMES)[number];
  say: string;
}

export interface Stamped {
  t: number;
  event: FleetEvent;
}

export interface RunInput {
  /// This lineage's task entries.
  chain: ChainEvent[];
  messages: MessageEvent[];
  /// Seat, order and handoff events.
  marks: FleetEvent[];
  /// When each run-log entry was written, by `seq`.
  at: (seq: number) => number;
  /// The run's first recorded instant.
  first: number | null;
  attention: { ts: number; pane: string; word: string | null }[];
  /// orch and the seats placed at launch.
  boot: PaneId[];
  harness: Partial<Record<PaneId, string>>;
  git: StageGit;
}

export interface Prepared {
  input: RunInput;
  chain: ChainEvent[];
  msgs: ViewMsg[];
  marks: Stamped[];
  moments: Moment[];
  start: number;
  /// The last recorded instant.
  last: number;
}

export interface LiveRead {
  attention: AttentionMap;
  statuses: Partial<Record<PaneId, PaneStatus>>;
  suspended: PaneId[];
}

export interface ViewState {
  t: number;
  start: number;
  goal: { number: number; title: string; full: string } | null;
  anyTask: boolean;
  parts: ViewPart[];
  tasks: Map<number, ViewTask>;
  seats: Record<PaneId, Seat>;
  workers: PaneId[];
  msgs: ViewMsg[];
  receipts: Receipt[];
  changes: Change[];
  moments: Moment[];
  merged: number;
  total: number;
  handoffAt: number | null;
  /// orch's two stretches on the timeline.
  drafting: { from: number; to: number | null } | null;
  merging: { from: number; to: number | null } | null;
  /// Workers whose question has no answer yet.
  asking: Set<PaneId>;
}

export function shorten(text: string, max = 34): string {
  const line = text.split("\n").find((l) => l.trim())?.trim() ?? "";
  if (line.length <= max) return line;
  const cut = line.slice(0, max - 1);
  const space = cut.lastIndexOf(" ");
  return `${(space > max / 2 ? cut.slice(0, space) : cut).replace(/[\s,.;:]+$/, "")}…`;
}

export const who = (pane: PaneId) => (pane === OPERATOR ? "you" : pane === "all" ? "everyone" : pane);
export const isWorker = (pane: PaneId) => pane.startsWith("worker-");
const slot = (pane: PaneId) => Number(pane.slice("worker-".length)) || 0;

const URGENT: AttentionState[] = ["rate-limited", "permission", "dialog", "errored", "exited"];

/// Events at or before `t`, in a list sorted by time.
export function upTo<T>(list: T[], t: number, time: (item: T) => number): number {
  let lo = 0;
  let hi = list.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (time(list[mid]) <= t) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

const currentGoal = (board: TaskRecord[]) =>
  board.filter((r) => r.block.kind === "goal" && r.status !== "removed" && r.status !== "dropped").pop() ?? null;

/// The task each pane holds now: the latest it took up and has not let go.
export function holding(board: TaskRecord[]): Map<PaneId, number> {
  const held = new Map<PaneId, { task: number; seq: number }>();
  for (const r of board) {
    if (r.block.kind !== "task" || !r.owner || r.status === "removed" || r.status === "dropped" || r.status === "planned") continue;
    const owner = r.owner.pane;
    let seq = r.chain[0].seq;
    for (const e of r.chain) if (e.entry.entry === "taken-up" && e.from === owner) seq = e.seq;
    const have = held.get(owner);
    if (!have || seq > have.seq) held.set(owner, { task: r.number, seq });
  }
  return new Map([...held].map(([pane, h]) => [pane, h.task]));
}

function collapse(input: RunInput): ViewMsg[] {
  const rows: ViewMsg[] = [];
  const groups = new Set<string>();
  for (const m of [...input.messages].sort((a, b) => a.seq - b.seq)) {
    if (m.group) {
      if (groups.has(m.group)) continue;
      groups.add(m.group);
    }
    const to = m.group ? "all" : m.to;
    rows.push({
      id: m.id,
      seq: m.seq,
      t: input.at(m.seq),
      from: m.from,
      to,
      body: m.body,
      part: null,
      refused: to !== OPERATOR && !m.accepted,
      thread: m.group ? `g:${m.group}` : `p:${[m.from, m.to].sort().join("|")}`,
    });
  }
  return rows.sort((a, b) => a.t - b.t || a.seq - b.seq);
}

export function prepare(input: RunInput): Prepared {
  const chain = [...input.chain].sort((a, b) => a.at - b.at || a.seq - b.seq);
  const msgs = collapse(input);
  const marks = input.marks.map((event) => ({ t: input.at(event.seq), event })).sort((a, b) => a.t - b.t || a.event.seq - b.event.seq);
  const firsts = [input.first, chain[0]?.at, msgs[0]?.t, marks[0]?.t].filter((t): t is number => typeof t === "number");
  const start = firsts.length > 0 ? Math.min(...firsts) : 0;
  const last = Math.max(start, chain[chain.length - 1]?.at ?? 0, msgs[msgs.length - 1]?.t ?? 0, marks[marks.length - 1]?.t ?? 0);

  // The board after the first `n` chain entries, replayed once per n.
  const boards = new Map<number, { board: TaskRecord[]; held: Map<PaneId, number>; parts: Map<number, string> }>();
  const boardAt = (t: number) => {
    const n = upTo(chain, t, (e) => e.at);
    let b = boards.get(n);
    if (!b) {
      const board = replayBoard(chain.slice(0, n));
      b = { board, held: holding(board), parts: partsOf(board, currentGoal(board)?.number ?? null) };
      boards.set(n, b);
    }
    return b;
  };
  for (const m of msgs) {
    const side = m.from === OPERATOR || m.from === ORCH ? m.to : m.from;
    if (side === "all" || side === ORCH || side === OPERATOR) continue;
    const { held, parts } = boardAt(m.t);
    const task = held.get(side);
    m.part = task === undefined ? null : (parts.get(task) ?? null);
  }
  const prepared = { input, chain, msgs, marks, moments: [] as Moment[], start, last };
  prepared.moments = momentsOf(prepared, boardAt);
  return prepared;
}

function momentsOf(p: Omit<Prepared, "moments">, boardAt: (t: number) => { board: TaskRecord[] }): Moment[] {
  const found = new Map<Moment["name"], Moment>();
  const note = (name: Moment["name"], t: number, say: string) => {
    const have = found.get(name);
    if (!have || t < have.t) found.set(name, { name, t, say });
  };
  // A sentence's end: no second stop after a cut or a question.
  const end = (text: string) => (/[.?!…]$/.test(text) ? text : `${text}.`);
  const lineOf = (text: string) => shorten(text, 90);
  const titles = new Map<number, string>();
  const goals = new Set<number>();
  const under = new Set<number>();
  let claimed = false;
  for (const e of p.chain) {
    const { entry } = e;
    if (entry.entry === "opened") {
      titles.set(e.task, shorten(entry.block.outcome, 60).replace(/\.$/, ""));
      if (entry.block.kind === "goal") {
        goals.add(e.task);
        note("Goal", e.at, end(`The goal is set: ${titles.get(e.task)}`));
      } else if (entry.block.parent != null && goals.has(entry.block.parent)) {
        under.add(e.task);
        if (claimed && isWorker(e.from)) note("Better split", e.at, end(`${e.from} added a task: ${titles.get(e.task)}`));
      }
      continue;
    }
    const title = titles.get(e.task) ?? `task ${e.task}`;
    if (entry.entry === "taken-up" && under.has(e.task)) {
      claimed = true;
      note("Claims", e.at, end(`${e.from} claimed ${title}`));
    }
    const dropped = entry.entry === "removed" || (entry.entry === "status" && entry.status === "dropped");
    if (dropped && claimed && under.has(e.task) && isWorker(e.from)) note("Better split", e.at, end(`${e.from} dropped ${title}`));
    if (entry.entry === "receipt" && entry.status !== "exit 0") note("Failed check", e.at, end(`${shorten(entry.check, 60)} failed for ${e.from} on ${title}`));
    if (entry.entry === "released" && entry.killed) note("Your call", e.at, `${e.from} stopped ${title} and asks you what next.`);
  }
  for (const m of p.msgs) {
    if (m.from === OPERATOR) note("Goal", m.t, end(`You state the goal: ${lineOf(m.body)}`));
    if (m.to === OPERATOR && isWorker(m.from)) note("Your call", m.t, end(`${m.from} asks you: ${lineOf(m.body)}`));
    if (!isWorker(m.from) || !isWorker(m.to)) continue;
    if (found.has("Same file") && found.has("Question")) continue;
    const { board } = boardAt(m.t);
    const lineage = p.chain[p.chain.length - 1]?.lineage;
    const shared = found.has("Same file")
      ? undefined
      : overlaps(board, lineage).find((o) => [o.a.owner, o.b.owner].includes(m.from) && [o.a.owner, o.b.owner].includes(m.to));
    if (shared) note("Same file", m.t, `${m.from} and ${m.to} both work on ${shared.paths[0]}. ${m.from} wrote to ${m.to}.`);
    else if (m.body.includes("?")) note("Question", m.t, end(`${m.from} wrote to ${m.to}: ${lineOf(m.body)}`));
  }
  for (const { t, event } of p.marks) {
    if (event.type === "seat-added") note("Teammates", t, end(`${event.requested_by} added ${event.pane}: ${lineOf(event.reason)}`));
    if (event.type === "seat-moved") note("Teammates", t, end(`${event.by} moved ${event.pane} from ${event.from} to ${event.to}: ${lineOf(event.reason)}`));
    if (event.type === "ask-opened") note("Your call", t, end(`orch asks you #${event.n}: ${lineOf(event.question)}`));
    if (event.type === "handoff") note("Handoff", t, end(`${event.from} handed off: ${lineOf(event.built)}`));
    if ((event.type as string) === "order-amended" && (event as unknown as { from: PaneId }).from === ORCH)
      note("Your call", t, "orch asks you to accept a change to the order.");
  }
  return [...found.values()].sort((a, b) => a.t - b.t || MOMENT_NAMES.indexOf(a.name) - MOMENT_NAMES.indexOf(b.name));
}

function taskState(r: TaskRecord, git: StageGit): TaskState {
  const step = new Map(stageSteps(r, git).map((s) => [s.key, s.state]));
  if (step.get("integration") !== "off" || step.get("trunk") !== "off") return "merged";
  if (r.status === "removed" || r.status === "dropped") return "dropped";
  if (step.get("receipt") === "failed") return "failed";
  if (step.get("receipt") === "reached") return "passed";
  return step.get("claimed") === "reached" || r.status === "in-progress" ? "doing" : "open";
}

/// The stage facts as they stood at `t`: a merge made later is not there yet.
function gitAt(git: StageGit, t: number): StageGit {
  return new Map(
    [...git].map(([commit, f]) => [
      commit,
      { ...f, in_integration: f.in_integration && (f.integration_at ?? t) <= t, in_trunk: f.in_trunk && (f.trunk_at ?? t) <= t },
    ]),
  );
}

/// The fleet at `t`. `live` reads the seats as they are now instead of from the record;
/// `passedFor` is how long a passed span draws on the timeline.
export function stateAt(p: Prepared, t: number, live: LiveRead | null, passedFor: number): ViewState {
  const { input } = p;
  const chain = p.chain.slice(0, upTo(p.chain, t, (e) => e.at));
  const msgs = p.msgs.slice(0, upTo(p.msgs, t, (m) => m.t));
  const marks = p.marks.slice(0, upTo(p.marks, t, (m) => m.t));
  const git = live ? input.git : gitAt(input.git, t);
  const board = replayBoard(chain);
  const goalRecord = currentGoal(board);
  const partOfTask = partsOf(board, goalRecord?.number ?? null);

  const tasks = new Map<number, ViewTask>();
  for (const r of board) {
    if (r.block.kind !== "task") continue;
    tasks.set(r.number, {
      number: r.number,
      title: shorten(r.block.outcome),
      full: r.block.outcome,
      end: r.block.vision?.[0] ?? r.block.outcome,
      state: taskState(r, git),
      owner: r.owner?.pane ?? null,
      files: declaredFiles(r),
      part: partOfTask.get(r.number) ?? OTHER_PART,
    });
  }

  const byPart = new Map<string, ViewTask[]>();
  for (const task of tasks.values()) byPart.set(task.part, [...(byPart.get(task.part) ?? []), task]);
  const parts: ViewPart[] = [...byPart]
    .map(([id, list]) => {
      const root = list.find((k) => partId(k.number) === id);
      return {
        id,
        name: id === OTHER_PART ? "Other work" : root!.title,
        full: id === OTHER_PART ? "Tasks outside the current goal" : root!.full,
        end: id === OTHER_PART ? "Tasks outside the current goal" : root!.end,
        tasks: list,
      };
    })
    .sort((a, b) => Number(a.id === OTHER_PART) - Number(b.id === OTHER_PART) || a.tasks[0].number - b.tasks[0].number);

  const panes = new Set<PaneId>([ORCH, ...input.boot]);
  const suspended = new Set<PaneId>();
  let handoffAt: number | null = null;
  let approvedAt: number | null = null;
  let draftedAt: number | null = null;
  for (const { t: at, event } of marks) {
    if (event.type === "seat-added") panes.add(event.pane);
    else if (event.type === "seat-suspended") suspended.add(event.pane);
    else if (event.type === "seat-resumed") suspended.delete(event.pane);
    else if (event.type === "handoff") handoffAt = at;
    else if ((event.type as string) === "order-approved") approvedAt ??= at;
    else if ((event.type as string) === "order-drafted") draftedAt ??= at;
  }
  // A later addition never shows before its time, even when the launch list names it.
  for (const { t: at, event } of p.marks) if (at > t && event.type === "seat-added") panes.delete(event.pane);

  const asking = new Set([...openAsks(msgs, (m) => m.refused).keys()].filter(isWorker));

  const word = new Map<PaneId, string>();
  if (!live) for (const c of input.attention) if (c.ts <= t && c.word) word.set(c.pane, c.word);

  const held = holding(board);
  const history = new Map<PaneId, Span[]>();
  const receipts: Receipt[] = [];
  const changes: Change[] = [];
  const spans = (pane: PaneId) => {
    let list = history.get(pane);
    if (!list) history.set(pane, (list = []));
    return list;
  };
  const close = (pane: PaneId, at: number, task?: number) => {
    const list = spans(pane);
    const h = list[list.length - 1];
    if (h && h.to === null && (task === undefined || h.task === task)) h.to = at;
  };
  const opened = new Set<number>();
  for (const e of chain) {
    const { entry } = e;
    if (entry.entry === "opened") {
      if (opened.size > 0 && goalRecord && entry.block.parent === goalRecord.number && isWorker(e.from)) changes.push({ t: e.at, task: e.task, dropped: false });
      continue;
    }
    if (entry.entry === "taken-up") {
      opened.add(e.task);
      close(e.from, e.at);
      spans(e.from).push({ from: e.at, to: null, task: e.task, state: "doing" });
    } else if (entry.entry === "receipt") {
      receipts.push({ t: e.at, who: e.from, task: e.task, part: partOfTask.get(e.task) ?? OTHER_PART, check: entry.check, status: entry.status, commit: entry.commit ?? null });
      const h = spans(e.from)[spans(e.from).length - 1];
      if (!h || h.task !== e.task) continue;
      close(e.from, e.at);
      if (entry.status === "exit 0") spans(e.from).push({ from: e.at, to: e.at + passedFor, task: e.task, state: "passed" });
      else spans(e.from).push({ from: e.at, to: null, task: e.task, state: "failed" });
    } else if (entry.entry === "released" || entry.entry === "removed" || (entry.entry === "status" && entry.status === "dropped")) {
      if (entry.entry !== "released") changes.push({ t: e.at, task: e.task, dropped: true });
      for (const pane of history.keys()) close(pane, e.at, e.task);
    }
  }

  const workers = [...panes].filter(isWorker).sort((a, b) => slot(a) - slot(b));
  const seats: Record<PaneId, Seat> = {};
  for (const name of [ORCH, ...workers]) {
    const off = live ? live.suspended.includes(name) : suspended.has(name);
    const attention = live ? live.attention[name] : undefined;
    const state = (attention?.state ?? word.get(name)) as AttentionState | undefined;
    const urgent = !off && ((!!state && URGENT.includes(state)) || asking.has(name));
    const harness = input.harness[name];
    const number = held.get(name);
    const failed = !off && number !== undefined && tasks.get(number)?.state === "failed";
    seats[name] = {
      name,
      harness: harness ? harnessName(harness) : "",
      word: off ? "suspended" : asking.has(name) ? "needs you" : failed ? "check failed" : live ? paneWord(live.statuses[name] ?? "idle", attention) : (state ?? "standby"),
      urgent: urgent || failed,
      suspended: off,
      task: number === undefined ? null : (tasks.get(number) ?? null),
      history: history.get(name) ?? [],
    };
  }

  const counted = [...tasks.values()].filter((k) => k.state !== "dropped");
  const goalAt = p.moments.find((m) => m.name === "Goal" && m.t <= t)?.t ?? null;
  const mergedAt = receipts
    .map((r) => (r.commit ? git.get(r.commit) : undefined))
    .flatMap((f) => (f?.in_integration && f.integration_at != null ? [f.integration_at] : []));
  return {
    t,
    start: p.start,
    goal: goalRecord ? { number: goalRecord.number, title: shorten(goalRecord.block.outcome, 60), full: goalRecord.block.outcome } : null,
    anyTask: tasks.size > 0,
    parts,
    tasks,
    seats,
    workers,
    msgs,
    receipts,
    changes,
    moments: p.moments.filter((m) => m.t <= t),
    merged: counted.filter((k) => k.state === "merged").length,
    total: counted.length,
    handoffAt,
    drafting: goalAt !== null && (draftedAt !== null || approvedAt !== null) ? { from: goalAt, to: approvedAt } : null,
    merging: mergedAt.length > 0 ? { from: Math.min(...mergedAt), to: handoffAt } : null,
    asking,
  };
}

// --- the selection ---------------------------------------------------------------

export type Select = { type: "seat" | "part" | "thread"; id: string } | null;

export type Item = { seat: PaneId } | { msg: ViewMsg } | { part: string } | { task: number };

export const involves = (m: ViewMsg, pane: PaneId) => m.from === pane || m.to === pane;

/// Whether `item` belongs to the selection; everything does when nothing is selected.
export function lit(st: ViewState, s: Select, item: Item): boolean {
  if (!s) return true;
  if (s.type === "seat") {
    if ("seat" in item) return item.seat === s.id || st.msgs.some((m) => involves(m, s.id) && involves(m, item.seat));
    if ("msg" in item) return involves(item.msg, s.id);
    if ("part" in item) return [...st.tasks.values()].some((k) => k.owner === s.id && k.part === item.part);
    return st.tasks.get(item.task)?.owner === s.id;
  }
  if (s.type === "part") {
    if ("seat" in item) return st.seats[item.seat]?.task?.part === s.id;
    if ("msg" in item) return item.msg.part === s.id;
    if ("part" in item) return item.part === s.id;
    return st.tasks.get(item.task)?.part === s.id;
  }
  const thread = st.msgs.filter((m) => m.thread === s.id);
  if ("seat" in item) return thread.some((m) => involves(m, item.seat));
  if ("msg" in item) return item.msg.thread === s.id;
  const part = "part" in item ? item.part : st.tasks.get(item.task)?.part;
  return thread.some((m) => m.part === part);
}
