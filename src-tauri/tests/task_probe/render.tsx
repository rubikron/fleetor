// The render probe behind `tests/task_view_renders.rs` (D-100).
//
// It imports the real `TaskBoard` and renders it through React's server
// renderer against synthetic chain entries. It renders and prints; it asserts
// nothing — the same shape as `tests/history_probe/render.tsx`.

import { renderToStaticMarkup } from "react-dom/server";
import { EventFeed } from "../../../ui/src/components/EventFeed";
import { HomeCards, MissionControl } from "../../../ui/src/components/MissionControl";
import { Actions } from "../../../ui/src/components/TaskActions";
import { TaskBoard, type TaskOps } from "../../../ui/src/components/TaskBoard";
import type { ChainEntry, ChainEvent, FleetEvent, PaneId, TaskBlock, TimelineExtra } from "../../../ui/src/fleet/types";
import type { TaskStoreInfo } from "../../../ui/src/fleet/useFleet";
import { STALE_AFTER_MS, isStale, landedThisRun, nowList } from "../../../ui/src/fleet/now";
import { replayBoard } from "../../../ui/src/fleet/board";
import { declaredFiles, overlaps, overlapsFor } from "../../../ui/src/fleet/overlap";
import type { ComponentProps } from "react";

const ByGoal = (props: ComponentProps<typeof TaskBoard>) => <TaskBoard initialTab="goal" {...props} />;

let seq = 0;
const at = (task: number, from: PaneId, entry: ChainEntry, run = "run-1"): ChainEvent => ({
  seq: ++seq,
  type: "chain",
  task,
  from,
  at: 1_789_000_000_000 + seq * 60_000,
  run,
  lineage: run === "run-1" ? "lin-1" : "lin-2",
  entry,
});

const goal: TaskBlock = { kind: "goal", outcome: "one grammar", vision: ["the parser is the product"] };
const task = (outcome: string, owner: PaneId | null, parent: number | null): TaskBlock => ({
  kind: "task",
  outcome,
  technical: ["cargo test -p parser"],
  vision: ["one grammar"],
  owner,
  parent,
  instructions: "start from the tokenizer",
});

const CHAIN: ChainEvent[] = [
  at(1, "operator", { entry: "opened", block: goal }),
  at(2, "orch", { entry: "opened", block: task("nested groups parse", "worker-2", 1) }),
  at(3, "orch", { entry: "opened", block: task("errors name the token", null, 1) }),
  at(4, "worker-3", { entry: "opened", block: task("the tokenizer leaks", null, null) }),
  at(2, "worker-2", { entry: "taken-up", note: "starting" }),
  at(2, "worker-3", { entry: "commented", text: "the tokenizer leaks a buffer" }),
  at(2, "orch", {
    entry: "edited",
    field: "technical",
    old: ["cargo test -p parser"],
    new: ["cargo test -p parser", "clippy is clean"],
  }),
  at(2, "worker-2", { entry: "status", status: "done", note: "cargo test passes" }, "run-2"),
  at(3, "orch", { entry: "status", status: "dropped" }),
];

// S2: #5 released by its owner then released again by orch for worker-1;
// #6 still held by a pane from the earlier session.
const RELEASE = { why: "out of context", done: "the tokenizer", left: "the parser" };
const HANDED_ON: ChainEvent[] = [
  ...CHAIN,
  at(5, "orch", { entry: "opened", block: task("spans survive a reparse", "worker-3", 1) }),
  at(5, "worker-3", { entry: "taken-up" }),
  at(5, "worker-3", { entry: "released", ...RELEASE, where: "fleet/logstat/worker-3 @ a1b2c3d" }),
  at(5, "worker-1", { entry: "taken-up" }),
  at(5, "orch", {
    entry: "released",
    ...RELEASE,
    where: "fleet/logstat/worker-1 @ d4e5f6a",
    on_behalf_of: "worker-1",
  }),
  at(5, "worker-1", {
    entry: "receipt",
    check: "cargo test -p parser",
    status: "exit 101",
    branch: "fleet/logstat/worker-1",
    commit: "d4e5f6a",
    uncommitted: true,
    accepted: false,
  }),
  at(6, "orch", { entry: "opened", block: task("errors carry a span", null, 1) }),
  at(6, "worker-4", { entry: "taken-up" }),
];

// S3: every entry is this session's (run-2), so owners are the live panes.
const now2 = (task: number, from: PaneId, entry: ChainEntry) => at(task, from, entry, "run-2");
const ASSIGNED = now2(3, "orch", { entry: "opened", block: task("errors name the token", "worker-1", 1) });
const REVIEWED: ChainEvent[] = [
  now2(1, "operator", { entry: "opened", block: goal }),
  now2(2, "orch", {
    entry: "opened",
    block: { ...task("nested groups parse", "worker-2", 1), reviewer: "worker-3" },
  }),
  ASSIGNED,
  now2(4, "orch", { entry: "opened", block: task("spans survive a reparse", null, 1) }),
  now2(5, "orch", { entry: "opened", block: task("errors carry a span", null, 1) }),
  now2(2, "worker-2", { entry: "taken-up" }),
  now2(2, "worker-2", {
    entry: "receipt",
    check: "cargo test -p parser",
    status: "exit 0",
    branch: "fleet/logstat/worker-2",
    commit: "a1b2c3d",
    accepted: true,
    tail: "running 12 tests\ntest result: ok. 12 passed; 0 failed\n",
  }),
  now2(2, "worker-2", { entry: "status", status: "done" }),
  now2(2, "worker-4", { entry: "reviewed", met: true, requested: false }),
  now2(4, "worker-4", { entry: "taken-up" }),
  now2(4, "worker-4", { entry: "status", status: "done" }),
  now2(5, "worker-1", { entry: "taken-up" }),
  now2(5, "operator", { entry: "reviewer-set", new: "worker-2" }),
  now2(1, "orch", {
    entry: "handoff",
    built: "the parser accepts nested groups",
    evidence: ["cargo test -p parser"],
    open_tasks: [3, 5],
  }),
];
const LATER = REVIEWED[REVIEWED.length - 1].at + 60_000;
// Old runs' verdicts: history that changes nothing.
const ANSWERED: ChainEvent[] = [
  ...REVIEWED,
  now2(2, "worker-3", { entry: "reviewed", met: false, reason: "depth 3 still fails", requested: true }),
];

const MET: ChainEvent[] = [
  ...REVIEWED,
  now2(2, "worker-3", { entry: "reviewed", met: true, requested: true }),
];
const RED: ChainEvent[] = [
  ...ANSWERED,
  now2(2, "worker-2", {
    entry: "receipt",
    check: "cargo test -p parser",
    status: "exit 101",
    branch: "fleet/logstat/worker-2",
    commit: "a1b2c3d",
    accepted: true,
  }),
];

// A claim with its backbrief, a tag, an overlapping claim and a tripped kill criterion.
const BRIEFED: ChainEvent[] = [
  now2(1, "operator", { entry: "opened", block: goal }),
  now2(2, "orch", {
    entry: "opened",
    block: { ...task("nested groups parse", null, 1), kill: "the grammar needs backtracking" },
  }),
  now2(3, "orch", { entry: "opened", block: task("errors name the token", null, 1) }),
  now2(2, "worker-2", {
    entry: "taken-up",
    files: ["src/parser", "docs/grammar.md"],
    approach: "recursive descent",
    out: "error recovery",
  }),
  now2(3, "worker-3", { entry: "taken-up", files: ["src/parser/errors.rs"] }),
  now2(2, "worker-2", {
    entry: "receipt",
    check: "cargo test -p parser",
    status: "exit 0",
    branch: "fleet/logstat/worker-2",
    commit: "a1b2c3d",
    accepted: true,
  }),
  now2(2, "worker-2", { entry: "commented", text: "ready for you", tags: ["integrate", "look"] }),
];
const KILLED: ChainEvent = now2(3, "worker-3", {
  entry: "released",
  why: "needs backtracking",
  done: "nothing",
  left: "all of it",
  where: "fleet/logstat/worker-3 @ b2c3d4e",
  killed: true,
});
const LANDED = [{ commit: "a1b2c3d", known: true, in_integration: true, in_trunk: true }];
const MISSING = [{ commit: "a1b2c3d", known: false, in_integration: null, in_trunk: null }];
const UNREVIEWED = REVIEWED.filter((e) => e.task !== 2);
const cardsOf = (chain: ChainEvent[]) =>
  renderToStaticMarkup(
    <MissionControl
      selected="orch"
      onSelect={() => {}}
      statuses={{}}
      panes={{}}
      gauges={{}}
      attention={{}}
      attentionFailed={false}
      messages={[]}
      chain={chain}
      taskStore={LIVE}
      unreadPanes={new Set()}
      now={LATER}
    />,
  );

// S4: worker-2 opens a destructive task under no goal; two panes flag it,
// orch removes it, the operator restores it. worker-4's find is attached.
const CURATED: ChainEvent[] = [
  now2(1, "operator", { entry: "opened", block: goal }),
  now2(2, "worker-2", { entry: "opened", block: task("delete the fixtures", null, null) }),
  now2(3, "worker-4", { entry: "opened", block: task("the lexer leaks", null, null) }),
  now2(2, "worker-2", { entry: "taken-up" }),
  now2(2, "worker-3", { entry: "flagged", reason: "the suite reads those fixtures" }),
  now2(2, "worker-3", { entry: "flagged", reason: "and so does CI" }),
  now2(2, "worker-1", { entry: "flagged", reason: "agreed" }),
  now2(3, "orch", { entry: "attached", new: 1 }),
];
const REMOVED: ChainEvent[] = [
  ...CURATED,
  now2(2, "orch", { entry: "removed", reason: "it deletes what the suite reads" }),
];
const RESTORED: ChainEvent[] = [
  ...REMOVED,
  now2(2, "operator", { entry: "restored", reason: "it was a rename" }),
];

const LIVE: TaskStoreInfo = { live: true, target: "/work/logstat", run: "run-2", lineage: "lin-2" };
const GATE: TaskStoreInfo = { live: false, target: "/work/logstat", run: null, lineage: null };

const T0 = 1_789_000_000_000;
const EXTRAS: TimelineExtra[] = [
  { kind: "message", seq: 90, at: T0 + 4.5 * 60_000, from: "orch", to: "worker-2", body: "take #2, reviewer will be worker-3", accepted: true },
  { kind: "commit", at: T0 + 5.5 * 60_000, by: "worker-2", hash: "0ef0436", subject: "baseline check", added: 1, removed: 0 },
];

const CALLS = [
  { at: T0 + 4.6 * 60_000, tool: "read", what: "notes/" },
  { at: T0 + 4.7 * 60_000, tool: "ran", what: "ls notes" },
  { at: T0 + 4.8 * 60_000, tool: "edited", what: "notes/baseline.txt" },
  { at: T0 + 4.9 * 60_000, tool: "ran", what: "git add notes/baseline.txt" },
  { at: T0 + 5.0 * 60_000, tool: "ran", what: 'git commit -m "baseline check"' },
  { at: T0 + 5.1 * 60_000, tool: "ran", what: 'fleet done 2 --check "test -f notes/baseline.txt"' },
];
const MANY = [
  ...CALLS,
  ...Array.from({ length: 8 }, (_, i) => ({ at: T0 + (5.2 + i / 10) * 60_000, tool: i % 2 ? "read" : "ran", what: `step ${i}` })),
];
const ACTED: TimelineExtra[] = [{ kind: "actions", at: T0 + 4.5 * 60_000, by: "worker-2", harness: "claude-code", calls: CALLS }];
const BLIND: TimelineExtra[] = [{ kind: "actions", at: T0 + 4.5 * 60_000, by: "worker-2", harness: "opencode", calls: null }];

const OPS: TaskOps = { run: async () => "1", message: async () => {} };

const notice = (seq: number, text: string): FleetEvent => ({ seq, type: "notice", level: "info", text });

// Now: #4 acted 5m before NOW, #3 exactly 15m, #2 30m; #5 is not taken up; #6 landed in run-2, #7 in run-1.
const N0 = 1_790_000_000_000;
const NOW_AT = N0 + 60 * 60_000;
const atN = (task: number, from: PaneId, min: number, entry: ChainEntry, run = "run-2"): ChainEvent => ({
  seq: ++seq,
  type: "chain",
  task,
  from,
  at: N0 + min * 60_000,
  run,
  lineage: "lin-2",
  entry,
});
const NOW_CHAIN: ChainEvent[] = [
  atN(1, "operator", 0, { entry: "opened", block: goal }),
  atN(2, "orch", 1, { entry: "opened", block: task("old and quiet", "worker-1", 1) }),
  atN(3, "orch", 1, { entry: "opened", block: task("on the line", "worker-2", 1) }),
  atN(4, "orch", 1, { entry: "opened", block: task("fresh", "worker-3", 1) }),
  atN(5, "orch", 1, { entry: "opened", block: task("not yet taken up", "worker-4", 1) }),
  atN(6, "orch", 1, { entry: "opened", block: task("landed now", "worker-1", 1) }),
  atN(7, "orch", 1, { entry: "opened", block: task("landed earlier", "worker-1", 1) }),
  atN(2, "worker-1", 25, { entry: "taken-up", files: ["docs"] }),
  atN(2, "worker-1", 30, { entry: "commented", text: "still reading" }),
  atN(3, "worker-2", 40, { entry: "taken-up", files: ["crates/parser/"] }),
  atN(3, "worker-2", 45, {
    entry: "receipt",
    check: "cargo test",
    status: "exit 0",
    branch: "fleet/x/worker-2",
    commit: "a1b2c3d",
    uncommitted: false,
    accepted: true,
  }),
  atN(4, "worker-3", 50, { entry: "taken-up", files: ["./crates/parser/lex.rs", "crates/parser-cli"] }),
  atN(4, "worker-3", 55, { entry: "commented", text: "tokenizer first", tags: ["blocked"] }),
  atN(6, "worker-1", 10, { entry: "taken-up" }),
  atN(6, "worker-1", 20, { entry: "status", status: "done" }),
  atN(7, "worker-1", 11, { entry: "taken-up" }, "run-1"),
  atN(7, "worker-1", 21, { entry: "status", status: "done" }, "run-1"),
];
const NOW_BOARD = replayBoard(NOW_CHAIN);
const rec = (n: number) => NOW_BOARD.find((r) => r.number === n)!;
const pure = {
  stale: STALE_AFTER_MS,
  order: nowList(NOW_BOARD, "any").map((r) => r.number),
  workerThree: nowList(NOW_BOARD, "worker-3").map((r) => r.number),
  staleAt: [2, 3, 4].map((n) => isStale(rec(n), NOW_AT)),
  edge: [
    isStale(rec(4), N0 + 55 * 60_000 + STALE_AFTER_MS),
    isStale(rec(4), N0 + 55 * 60_000 + STALE_AFTER_MS + 1),
  ],
  landed: [landedThisRun(NOW_BOARD, "run-2"), landedThisRun(NOW_BOARD, "run-1"), landedThisRun(NOW_BOARD, null)],
  declared: declaredFiles(rec(4)),
  overlaps: overlaps(NOW_BOARD, "lin-2"),
  mine: overlapsFor(NOW_BOARD, "worker-4", "lin-2", ["crates/parser"]).map((o) => o.task),
  otherLineage: overlaps(NOW_BOARD, "lin-1"),
};
const NOW_FACTS = [{ commit: "a1b2c3d", known: true, in_integration: false, in_trunk: false }];
const nowBoard = (chain: ChainEvent[], props: Partial<ComponentProps<typeof TaskBoard>> = {}) =>
  renderToStaticMarkup(<TaskBoard chain={chain} store={LIVE} ops={OPS} now={NOW_AT} stageFacts={NOW_FACTS} {...props} />);

process.stdout.write(
  JSON.stringify({
    pure,
    nowList: nowBoard(NOW_CHAIN),
    nowEmpty: nowBoard(NOW_CHAIN.filter((e) => e.task !== 2 && e.task !== 3 && e.task !== 4)),
    nowByGoal: nowBoard(NOW_CHAIN, { initialTab: "goal" }),
    list: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialFilter="all" />),
    // The default tab is Open.
    openTab: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} />),
    thisRun: renderToStaticMarkup(
      <ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialFilter="all" initialRun="this" />,
    ),
    noRun: renderToStaticMarkup(<ByGoal chain={CHAIN} store={{ ...LIVE, run: null }} ops={OPS} />),
    page: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialOpen={2} />),
    timeline: renderToStaticMarkup(
      <ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialOpen={2} initialExtras={EXTRAS} />,
    ),
    acted: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialOpen={2} initialExtras={ACTED} />),
    actedOpen: renderToStaticMarkup(<Actions by="worker-2" harness="claude-code" calls={CALLS} defaultOpen />),
    manyOpen: renderToStaticMarkup(<Actions by="worker-2" harness="claude-code" calls={MANY} defaultOpen />),
    manyAll: renderToStaticMarkup(<Actions by="worker-2" harness="claude-code" calls={MANY} defaultOpen defaultAll />),
    blind: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialOpen={2} initialExtras={BLIND} />),
    readonly: renderToStaticMarkup(<ByGoal chain={CHAIN} store={GATE} ops={OPS} initialOpen={2} />),
    newGoal: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialForm="goal" />),
    newTask: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialForm="task" />),
    editing: renderToStaticMarkup(
      <ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialOpen={2} initialEdit />,
    ),
    closed: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialFilter="closed" />),
    noMatch: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialOwner="worker-1" />),
    // Newest first: the take-up arrived after run-log seq 1, the done after seq 2.
    activity: renderToStaticMarkup(
      <EventFeed
        feed={[notice(3, "third"), notice(2, "second"), notice(1, "first")]}
        tasks={[
          { event: CHAIN[4], after: 1 },
          { event: CHAIN[7], after: 2 },
        ]}
      />,
    ),
    dropped: renderToStaticMarkup(<ByGoal chain={CHAIN} store={LIVE} ops={OPS} initialOpen={3} />),
    released: renderToStaticMarkup(
      <ByGoal chain={HANDED_ON} store={LIVE} ops={OPS} initialOpen={5} />,
    ),
    releasing: renderToStaticMarkup(
      <ByGoal chain={HANDED_ON} store={LIVE} ops={OPS} initialOpen={6} initialRelease />,
    ),
    released_activity: renderToStaticMarkup(
      <EventFeed feed={[notice(1, "first")]} tasks={[{ event: HANDED_ON[13], after: 1 }, { event: HANDED_ON[14], after: 1 }]} />,
    ),
    releasingList: renderToStaticMarkup(<ByGoal chain={HANDED_ON} store={LIVE} ops={OPS} />),
    monitor: renderToStaticMarkup(
      <ByGoal chain={REVIEWED} store={LIVE} ops={OPS} now={LATER} initialFilter="all" />,
    ),
    early: renderToStaticMarkup(
      <ByGoal chain={REVIEWED} store={LIVE} ops={OPS} now={ASSIGNED.at + 4 * 60_000} initialFilter="all" />,
    ),
    answeredList: renderToStaticMarkup(
      <ByGoal chain={ANSWERED} store={LIVE} ops={OPS} now={LATER} initialFilter="all" />,
    ),
    briefed: renderToStaticMarkup(
      <ByGoal chain={BRIEFED} store={LIVE} ops={OPS} now={LATER} initialOpen={2} stageFacts={LANDED} />,
    ),
    unlanded: renderToStaticMarkup(
      <ByGoal chain={BRIEFED} store={LIVE} ops={OPS} now={LATER} initialOpen={2} stageFacts={MISSING} />,
    ),
    briefedList: renderToStaticMarkup(<ByGoal chain={BRIEFED} store={LIVE} ops={OPS} now={LATER} />),
    briefedActivity: renderToStaticMarkup(
      <EventFeed feed={[]} tasks={[BRIEFED[3], BRIEFED[6], KILLED].map((event) => ({ event, after: 1 }))} />,
    ),
    killed: renderToStaticMarkup(<ByGoal chain={[...BRIEFED, KILLED]} store={LIVE} ops={OPS} initialOpen={3} />),
    redList: renderToStaticMarkup(
      <ByGoal chain={RED} store={LIVE} ops={OPS} now={LATER} initialFilter="all" />,
    ),
    metPage: renderToStaticMarkup(<TaskBoard chain={MET} store={LIVE} ops={OPS} now={LATER} initialOpen={2} />),
    verdict: renderToStaticMarkup(
      <ByGoal chain={ANSWERED} store={LIVE} ops={OPS} now={LATER} initialOpen={2} />,
    ),
    stripFailed: renderToStaticMarkup(
      <ByGoal chain={RED} store={LIVE} ops={OPS} now={LATER} initialFilter="all" stageFacts={[]} />,
    ),
    stripTrunk: renderToStaticMarkup(
      <ByGoal chain={MET} store={LIVE} ops={OPS} now={LATER} initialFilter="all" stageFacts={LANDED} />,
    ),
    stripUnknown: renderToStaticMarkup(
      <ByGoal chain={MET} store={LIVE} ops={OPS} now={LATER} initialFilter="all" stageFacts={MISSING} />,
    ),
    stripPage: renderToStaticMarkup(
      <ByGoal chain={RED} store={LIVE} ops={OPS} now={LATER} initialOpen={2} stageFacts={[]} />,
    ),
    handoff: renderToStaticMarkup(
      <ByGoal chain={REVIEWED} store={LIVE} ops={OPS} now={LATER} initialOpen={1} />,
    ),
    laterForm: renderToStaticMarkup(
      <ByGoal chain={REVIEWED} store={LIVE} ops={OPS} now={LATER} initialForm="task" />,
    ),
    cards: renderToStaticMarkup(
      <MissionControl
        selected="orch"
        onSelect={() => {}}
        statuses={{}}
        panes={{}}
        gauges={{}}
        attention={{}}
        attentionFailed={false}
        messages={[]}
        chain={REVIEWED}
        taskStore={LIVE}
        unreadPanes={new Set()}
        now={LATER}
      />,
    ),
    cardsMet: cardsOf(MET),
    cardsNotMet: cardsOf(ANSWERED),
    cardsNoReview: cardsOf(UNREVIEWED),
    homeCards: renderToStaticMarkup(
      <HomeCards
        statuses={{}}
        panes={{}}
        gauges={{}}
        attention={{}}
        attentionFailed={false}
        chain={REVIEWED}
        taskStore={LIVE}
        selected="orch"
        unreadPanes={new Set()}
        onOpen={() => {}}
        now={LATER}
      />,
    ),
    flagged: renderToStaticMarkup(<ByGoal chain={CURATED} store={LIVE} ops={OPS} initialOpen={2} />),
    curatedList: renderToStaticMarkup(<ByGoal chain={CURATED} store={LIVE} ops={OPS} />),
    attached: renderToStaticMarkup(<ByGoal chain={CURATED} store={LIVE} ops={OPS} initialOpen={3} />),
    unowned: renderToStaticMarkup(<ByGoal chain={CURATED} store={LIVE} ops={OPS} initialOwner="unowned" />),
    flagging: renderToStaticMarkup(
      <ByGoal chain={CURATED} store={LIVE} ops={OPS} initialOpen={2} initialMode="flag" />,
    ),
    removing: renderToStaticMarkup(
      <ByGoal chain={CURATED} store={LIVE} ops={OPS} initialOpen={2} initialMode="remove" />,
    ),
    removed: renderToStaticMarkup(<ByGoal chain={REMOVED} store={LIVE} ops={OPS} />),
    removedList: renderToStaticMarkup(
      <ByGoal chain={REMOVED} store={LIVE} ops={OPS} initialFilter="removed" />,
    ),
    removedOnly: renderToStaticMarkup(
      <ByGoal chain={REMOVED} store={LIVE} ops={OPS} initialFilter="removed" initialOpen={2} />,
    ),
    restored: renderToStaticMarkup(<ByGoal chain={RESTORED} store={LIVE} ops={OPS} initialOpen={2} />),
    restoredList: renderToStaticMarkup(<ByGoal chain={RESTORED} store={LIVE} ops={OPS} />),
    curated_activity: renderToStaticMarkup(
      <EventFeed feed={[notice(1, "first")]} tasks={RESTORED.slice(4).map((event) => ({ event, after: 1 }))} />,
    ),
    releasingLive: renderToStaticMarkup(
      <ByGoal chain={REVIEWED} store={LIVE} ops={OPS} now={LATER} initialOpen={5} initialRelease />,
    ),
    // Assigned in an earlier session: nobody is being waited on.
    stale: renderToStaticMarkup(
      <ByGoal
        chain={[CHAIN[0], at(9, "orch", { entry: "opened", block: task("old work", "worker-1", 1) })]}
        store={LIVE}
        ops={OPS}
        now={LATER}
      />,
    ),
    empty: renderToStaticMarkup(<ByGoal chain={[]} store={GATE} />),
  }),
);
