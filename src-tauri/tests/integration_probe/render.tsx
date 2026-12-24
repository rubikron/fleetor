// The render probe behind `tests/integration_view_renders.rs` (WP-36).
// It renders the real `IntegrationScreen` for each state and prints the markup.

import { renderToStaticMarkup } from "react-dom/server";
import { IntegrationScreen, type ReadState } from "../../../ui/src/components/IntegrationView";
import { incomingState } from "../../../ui/src/fleet/integration";
import type {
  ChainEntry,
  ChainEvent,
  IntegrationBranch,
  IntegrationRead,
  PaneId,
  TaskBlock,
} from "../../../ui/src/fleet/types";
import type { TaskStoreInfo } from "../../../ui/src/fleet/useFleet";

let seq = 0;
const at = (task: number, from: PaneId, entry: ChainEntry): ChainEvent => ({
  seq: ++seq,
  type: "chain",
  task,
  from,
  at: 1_789_000_000_000 + seq * 60_000,
  run: "run-1",
  lineage: "lin-1",
  entry,
});

const block = (outcome: string, owner: PaneId): TaskBlock => ({
  kind: "task",
  outcome,
  technical: ["cargo test"],
  vision: ["one grammar"],
  owner,
  parent: null,
  instructions: null,
});
const receipt = (branch: string, commit: string): ChainEntry => ({
  entry: "receipt",
  check: "cargo test",
  status: "exit 0",
  branch,
  commit,
  uncommitted: false,
  accepted: true,
});
const br = (n: number) => `fleet/parser/s1/worker-${n}`;

const CHAIN: ChainEvent[] = [
  at(15, "orch", { entry: "opened", block: block("Errors name the file and line", "worker-1") }),
  at(15, "worker-1", { entry: "taken-up" }),
  at(15, "worker-1", receipt(br(1), "c3a91b2")),
  at(15, "orch", { entry: "reviewed", met: true, requested: false }),
  at(14, "orch", { entry: "opened", block: block("The parser accepts trailing commas", "worker-2") }),
  at(14, "worker-2", { entry: "taken-up" }),
  at(14, "worker-2", receipt(br(2), "e07f4d1")),
  at(16, "orch", { entry: "opened", block: block("Comments are allowed after values", "worker-3") }),
  at(16, "worker-3", { entry: "taken-up" }),
  at(16, "worker-3", receipt(br(3), "88b20c4")),
  at(16, "orch", { entry: "reviewed", met: false, requested: false }),
  at(17, "orch", { entry: "opened", block: block("Duplicate keys are reported", "worker-4") }),
  at(17, "worker-4", { entry: "taken-up" }),
  at(17, "worker-4", receipt(br(4), "5f12ae8")),
];

const row = (slot: number, over: Partial<IntegrationBranch>): IntegrationBranch => ({
  slot,
  branch: br(slot),
  exists: true,
  tip: `${slot}`.repeat(40),
  vs_trunk: { ahead: 3, behind: 0 },
  vs_integration: { ahead: 3, behind: 1 },
  in_integration: false,
  receipt: null,
  prediction: null,
  ...over,
});
const rec = (commit: string, at_tip: boolean | null, in_integration: boolean | null = false) => ({
  commit,
  known: true,
  at_tip,
  in_integration,
});

const READ: IntegrationRead = {
  session: "lin-1",
  worktree: "/shell/worktrees/integration",
  git: true,
  trunk: { name: "main", tip: "4d1e07a".padEnd(40, "0") },
  detached: false,
  trunk_fallback: false,
  integration: { name: "fleet/integration", tip: "9ac2f10".padEnd(40, "0") },
  integration_vs_trunk: { ahead: 7, behind: 0 },
  trunk_merge: { state: "clean" },
  rows: [
    row(1, {
      vs_trunk: { ahead: 4, behind: 0 },
      vs_integration: { ahead: 0, behind: 0 },
      in_integration: true,
      receipt: rec("c3a91b2", true, true),
    }),
    row(2, { receipt: rec("e07f4d1", true), prediction: { state: "clean" } }),
    row(3, {
      tip: "1d6e9a0".padEnd(40, "0"),
      receipt: rec("88b20c4", false),
      prediction: { state: "conflict", paths: ["src/parser/comments.rs", "tests/parser_comments.rs"] },
    }),
    row(4, {
      vs_trunk: { ahead: 2, behind: 0 },
      vs_integration: { ahead: 0, behind: 0 },
      in_integration: true,
      receipt: rec("5f12ae8", true, true),
    }),
  ],
};

const STORE: TaskStoreInfo = { live: true, target: "/work/repo", run: "run-1", lineage: "lin-1" };
const PANES = {
  "worker-1": { harness: "claude", model: "opus" },
  "worker-2": { harness: "claude", model: "sonnet" },
  "worker-3": { harness: "codex", model: "gpt-5" },
  "worker-4": { harness: "opencode" },
};
const NOW = 1_790_000_000_000;

const screen = (state: ReadState, extra: { open?: number; chain?: ChainEvent[]; store?: TaskStoreInfo } = {}) =>
  renderToStaticMarkup(
    <IntegrationScreen
      state={state}
      chain={extra.chain ?? CHAIN}
      store={extra.store ?? STORE}
      panes={PANES}
      now={NOW}
      initialOpen={extra.open ?? null}
    />,
  );
const ready = (read: IntegrationRead, predicting = false): ReadState => ({
  kind: "ready",
  read,
  at: NOW - 4000,
  predicting,
});

// Verdicts are history from old runs; no state reads them.
const LINES = (slot: number, opts: { verdict?: "met" | "not met"; status?: string } = {}) => {
  const n = 20 + slot;
  const w = `worker-${slot}` as PaneId;
  const sent = receipt(br(slot), `c${slot}c${slot}c${slot}c${slot}`.slice(0, 7));
  return [
    at(n, "orch", { entry: "opened", block: block(`Task ${n}`, w) }),
    at(n, w, { entry: "taken-up" }),
    at(n, w, opts.status ? { ...sent, status: opts.status } as ChainEntry : sent),
    ...(opts.verdict ? [at(n, "worker-4", { entry: "reviewed", met: opts.verdict === "met", requested: false })] : []),
  ];
};
const rc = (slot: number, at_tip: boolean | null, in_integration: boolean | null = false) => ({
  commit: `c${slot}c${slot}c${slot}c${slot}`.slice(0, 7),
  known: true,
  at_tip,
  in_integration,
});
const STATES_CHAIN: ChainEvent[] = [
  ...LINES(1, { verdict: "not met" }),
  ...LINES(2, { verdict: "met" }),
  ...LINES(3),
  ...LINES(4),
  ...LINES(5, { status: "exit 101", verdict: "met" }),
  ...LINES(6, { verdict: "not met" }),
  ...LINES(7),
];
const STATES_READ: IntegrationRead = {
  ...READ,
  rows: [
    row(7, { receipt: rc(7, true), prediction: { state: "unmeasured", why: "git merge-tree failed" } }),
    row(4, { vs_integration: { ahead: 0, behind: 2 }, receipt: rc(4, true) }),
    row(6, { receipt: rc(6, true), prediction: { state: "clean" } }),
    row(3, { in_integration: true, vs_integration: { ahead: 0, behind: 0 }, receipt: rc(3, true, true) }),
    row(5, { receipt: rc(5, true), prediction: { state: "clean" } }),
    row(2, { tip: "2b2b2b2".padEnd(40, "0"), receipt: rc(2, false), prediction: { state: "clean" } }),
    row(1, {
      tip: "1a1a1a1".padEnd(40, "0"),
      receipt: rc(1, false),
      prediction: { state: "conflict", paths: ["src/parser.rs", "src/lexer.rs"] },
    }),
  ],
};

const f = (over: Partial<IntegrationBranch>, extra: Partial<Parameters<typeof incomingState>[0]> = {}) =>
  incomingState({
    git: row(1, { receipt: rc(1, true), ...over }),
    prediction: { state: "clean" },
    receiptStatus: "exit 0",
    ...extra,
  });
const conflict = { state: "conflict" as const, paths: ["a"] };
const STATES = {
  conflict: f({}, { prediction: conflict }),
  conflictBeatsStale: f({ receipt: rc(1, false) }, { prediction: conflict }),
  stale: f({ receipt: rc(1, false) }),
  staleBeatsMerged: f({ receipt: rc(1, false), in_integration: true }),
  merged: f({ in_integration: true, vs_integration: { ahead: 0, behind: 0 } }, { receiptStatus: null }),
  mergedBeatsNothing: f({ in_integration: true, vs_integration: { ahead: 0, behind: 0 } }),
  nothing: f({ vs_integration: { ahead: 0, behind: 1 } }),
  nothingBeatsNeedsReceipt: f({ vs_integration: { ahead: 0, behind: 0 } }, { receiptStatus: "exit 101" }),
  nothingWithoutIntegration: f({ vs_integration: null, vs_trunk: { ahead: 0, behind: 0 } }),
  needsNoReceipt: f({ receipt: null }, { receiptStatus: null }),
  needsFailed: f({}, { receiptStatus: "exit 101" }),
  needsUnknownTip: f({ receipt: rc(1, null) }),
  needsBeatsPredicting: f({}, { receiptStatus: "exit 101", prediction: null }),
  predictingPending: f({}, { prediction: null }),
  predictingUnmeasured: f({}, { prediction: { state: "unmeasured", why: "x" } }),
  ready: f({}),
};

const noPrediction = { ...READ, rows: READ.rows.map((r) => ({ ...r, prediction: null })) };

console.log(
  JSON.stringify({
    populated: screen(ready(READ)),
    opened: screen(ready(READ), { open: 3 }),
    noIntegration: screen(
      ready({ ...noPrediction, integration: null, rows: noPrediction.rows.map((r) => ({ ...r, vs_integration: null, in_integration: null })) }),
    ),
    noBranches: screen(ready({ ...READ, integration: null, rows: [] })),
    loading: screen({ kind: "loading" }),
    pending: screen(ready(noPrediction, true)),
    detached: screen(
      ready({
        ...READ,
        trunk: null,
        detached: true,
        rows: [
          { ...READ.rows[0], vs_trunk: null },
          { ...READ.rows[1], vs_trunk: null, prediction: { state: "unmeasured", why: "git merge-tree failed" } },
          { ...READ.rows[2], exists: false, tip: null, vs_trunk: null, vs_integration: null, in_integration: null, prediction: null },
        ],
      }),
    ),
    readyConflict: screen(
      ready({
        ...READ,
        trunk_merge: { state: "conflict", paths: ["src/parser.rs", "src/lexer.rs"] },
      }),
    ),
    readyChecking: screen(ready({ ...READ, trunk_merge: null }, true)),
    nothingAhead: screen(ready({ ...READ, integration_vs_trunk: { ahead: 0, behind: 0 }, trunk_merge: null })),
    noIntegrationCard: screen(
      ready({ ...READ, integration: null, integration_vs_trunk: null, trunk_merge: null, rows: [] }),
    ),
    detachedCard: screen(
      ready({ ...READ, trunk: null, detached: true, integration_vs_trunk: null, trunk_merge: null, rows: [] }),
    ),
    error: screen({ kind: "error", message: "git exited with status 128", at: NOW - 3000 }),
    shared: screen(ready({ ...READ, git: false, rows: [], trunk: null, integration: null })),
    idle: screen({ kind: "idle" }),
    states: screen(ready(STATES_READ), { chain: STATES_CHAIN }),
    stateWords: STATES,
    noReceiptMerged: screen(
      ready({ ...READ, rows: [{ ...READ.rows[0], receipt: null }] }),
      { chain: [] },
    ),
  }),
);
