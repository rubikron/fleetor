// The Integration view's join: git facts per worker branch, and the task chain
// entry that names the branch (WP-36). Nothing here is stored.

import type { TaskRecord } from "./board";
import { integrationVerdict, mergedFlag } from "./flags";
import type {
  IntegrationBranch,
  IntegrationPrediction,
  IntegrationRead,
  PaneId,
} from "./types";
import { workerPane } from "./types";

export type Landing =
  | { kind: "blank" }
  | { kind: "nothing" }
  | { kind: "merged" }
  | { kind: "in-integration" }
  | { kind: "merged-at-receipt" }
  | { kind: "clean" }
  | { kind: "conflict"; paths: string[] }
  | { kind: "pending" }
  | { kind: "unmeasured"; why: string };

export type IncomingState =
  | "conflict"
  | "receipt stale"
  | "waiting on review"
  | "ready"
  | "merged"
  | "nothing to land";

export interface IntegrationRow {
  git: IntegrationBranch;
  pane: PaneId;
  task: TaskRecord | null;
  verdict: "met" | "not met" | null;
  verdictBy: string | null;
  verdictOlder: boolean;
  receiptStatus: string | null;
  prediction: IntegrationPrediction | null;
  landing: Landing;
  flag: string | null;
  state: IncomingState;
}

/// One state per branch, first match wins (D-203).
export function incomingState(
  row: Pick<IntegrationRow, "git" | "prediction" | "verdict" | "verdictOlder">,
): IncomingState {
  const { git, prediction, verdict, verdictOlder } = row;
  if (prediction?.state === "conflict") return "conflict";
  if (git.receipt?.known && git.exists && git.receipt.at_tip === false) return "receipt stale";
  if (git.in_integration) return "merged";
  if (!git.exists || (git.vs_integration ?? git.vs_trunk)?.ahead === 0) return "nothing to land";
  if (verdict !== "met" || verdictOlder) return "waiting on review";
  return prediction?.state === "clean" ? "ready" : "waiting on review";
}

const ORDER: Record<IncomingState, number> = {
  conflict: 0,
  "receipt stale": 0,
  "waiting on review": 1,
  ready: 2,
  merged: 3,
  "nothing to land": 4,
};

export function sortIncoming(rows: IntegrationRow[]): IntegrationRow[] {
  return [...rows].sort((a, b) => ORDER[a.state] - ORDER[b.state] || a.git.slot - b.git.slot);
}

/// The latest receipt on each branch, for the backend to look at.
export function receiptRefs(board: TaskRecord[]): { branch: string; commit: string }[] {
  const latest = new Map<string, { at: number; commit: string }>();
  for (const record of board) {
    for (const event of record.chain) {
      const { entry } = event;
      if (entry.entry !== "receipt" || !entry.branch || !entry.commit) continue;
      const have = latest.get(entry.branch);
      if (!have || event.at >= have.at) latest.set(entry.branch, { at: event.at, commit: entry.commit });
    }
  }
  return [...latest].map(([branch, { commit }]) => ({ branch, commit }));
}

/// The task a branch carries: the one whose latest receipt names it, else the
/// open task its worker owns in this lineage.
function taskOf(board: TaskRecord[], git: IntegrationBranch, lineage: string | null): TaskRecord | null {
  let best: { record: TaskRecord; at: number } | null = null;
  for (const record of board) {
    for (const event of record.chain) {
      if (event.entry.entry !== "receipt" || event.entry.branch !== git.branch) continue;
      if (!best || event.at >= best.at) best = { record, at: event.at };
    }
  }
  if (best) return best.record;
  const pane = workerPane(git.slot);
  const owned = board.filter(
    (r) =>
      r.block.kind === "task" &&
      r.status === "in-progress" &&
      r.owner?.pane === pane &&
      (lineage === null || r.owner.lineage === lineage),
  );
  return owned[owned.length - 1] ?? null;
}

function latestReceipt(board: TaskRecord[], branch: string) {
  let best: { at: number; status: string } | null = null;
  for (const record of board) {
    for (const event of record.chain) {
      const { entry } = event;
      if (entry.entry !== "receipt" || entry.branch !== branch) continue;
      if (!best || event.at >= best.at) best = { at: event.at, status: entry.status };
    }
  }
  return best;
}

function landingOf(
  view: IntegrationRead,
  git: IntegrationBranch,
  prediction: IntegrationPrediction | null,
  predicting: boolean,
): Landing {
  if (!view.integration || !git.exists) return { kind: "blank" };
  if (git.vs_trunk && git.vs_trunk.ahead === 0) return { kind: "nothing" };
  if (git.in_integration) return view.trunk ? { kind: "merged" } : { kind: "in-integration" };
  if (git.receipt?.in_integration) return { kind: "merged-at-receipt" };
  if (prediction?.state === "clean") return { kind: "clean" };
  if (prediction?.state === "conflict") return { kind: "conflict", paths: prediction.paths };
  if (prediction?.state === "unmeasured") return { kind: "unmeasured", why: prediction.why };
  return predicting ? { kind: "pending" } : { kind: "blank" };
}

export function integrationRows(
  view: IntegrationRead,
  board: TaskRecord[],
  lineage: string | null,
  predicting: boolean,
  predictions: Map<string, IntegrationPrediction> = new Map(),
): IntegrationRow[] {
  const rows = view.rows.map((git) => {
    const task = taskOf(board, git, lineage);
    const verdictEntry = task ? integrationVerdict(task) : undefined;
    const verdictEvent = verdictEntry ? task?.chain.find((e) => e.entry === verdictEntry) : undefined;
    const receipt = latestReceipt(board, git.branch);
    const cached = predictions.get(git.branch);
    const prediction = git.prediction ?? cached ?? null;
    const landing = landingOf(view, git, prediction, predicting);
    const merged = landing.kind === "merged";
    const row = {
      git,
      pane: workerPane(git.slot),
      task,
      verdict: verdictEntry ? (verdictEntry.met ? ("met" as const) : ("not met" as const)) : null,
      verdictBy: verdictEvent?.from || null,
      verdictOlder: !!verdictEvent && !!receipt && verdictEvent.at < receipt.at,
      receiptStatus: receipt?.status ?? null,
      prediction,
      landing,
      flag: mergedFlag(merged, !!git.receipt, !!verdictEntry),
    };
    return { ...row, state: incomingState(row) };
  });
  return sortIncoming(rows);
}
