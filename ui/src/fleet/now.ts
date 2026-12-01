// Tasks · Now (D-200): the work in flight, newest activity first.

import type { TaskRecord } from "./board";
import { elapsed } from "./flags";

export const STALE_AFTER_MS = 15 * 60_000;

export const lastActivity = (record: TaskRecord): number => record.chain.reduce((latest, e) => Math.max(latest, e.at), 0);

export const isStale = (record: TaskRecord, now: number): boolean => now - lastActivity(record) > STALE_AFTER_MS;

export const staleText = (record: TaskRecord, now: number): string => `stale ${elapsed(now - lastActivity(record))}`;

export const ago = (ms: number): string => (ms < 60_000 ? "just now" : `${elapsed(ms)} ago`);

export const inFlight = (board: TaskRecord[]): TaskRecord[] =>
  board.filter((r) => r.block.kind === "task" && r.status === "in-progress");

/// `owner` is `any`, `unowned`, or a pane.
export function nowList(board: TaskRecord[], owner: string): TaskRecord[] {
  return inFlight(board)
    .filter((r) => owner === "any" || (owner === "unowned" ? !r.owner : r.owner?.pane === owner))
    .sort((a, b) => lastActivity(b) - lastActivity(a) || b.number - a.number);
}

/// Tasks whose latest done came from `run`.
export function landedThisRun(board: TaskRecord[], run: string | null): number {
  if (!run) return 0;
  return board.filter((r) => {
    if (r.block.kind !== "task" || r.status !== "done") return false;
    const closing = [...r.chain].reverse().find((e) => e.entry.entry === "status" && e.entry.status === "done");
    return closing?.run === run;
  }).length;
}

/// A receipt with no verdict since it, for a task still in flight.
export function awaitingVerdict(record: TaskRecord): string | null {
  const last = record.chain.map((e) => e.entry.entry);
  const receipt = last.lastIndexOf("receipt");
  if (receipt < 0 || last.indexOf("reviewed", receipt) >= 0) return null;
  const reviewer = record.block.reviewer;
  return reviewer ? `receipt, no verdict from ${reviewer}` : "receipt, no verdict yet";
}
