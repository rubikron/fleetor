// Which part of the goal each task belongs to (D-499): orch's tasks under the goal are
// the parts; a worker's posted task joins the part of the task it held when posting.
// The one place this is decided, so an explicit link can replace it.

import type { TaskRecord } from "../board";
import type { PaneId } from "../types";

export const OTHER_PART = "other";
export const partId = (task: number) => `t${task}`;

const isWorker = (pane: PaneId) => pane.startsWith("worker-");

/// The task `pane` had taken up and not finished or let go just before entry `seq`.
function heldWhenPosting(board: TaskRecord[], pane: PaneId, seq: number): number | null {
  let held: { task: number; seq: number } | null = null;
  for (const r of board) {
    let taken: number | null = null;
    for (const e of r.chain) {
      if (e.seq >= seq) break;
      const { entry } = e;
      if (entry.entry === "taken-up") taken = e.from === pane ? e.seq : null;
      else if (
        entry.entry === "released" ||
        entry.entry === "removed" ||
        entry.entry === "handoff" ||
        (entry.entry === "status" && entry.status !== "in-progress") ||
        (entry.entry === "receipt" && entry.status === "exit 0")
      )
        taken = null;
    }
    if (taken !== null && (!held || taken > held.seq)) held = { task: r.number, seq: taken };
  }
  return held?.task ?? null;
}

/// Task number to part id, for every task on the board.
export function partsOf(board: TaskRecord[], goal: number | null): Map<number, string> {
  const parts = new Map<number, string>();
  const tasks = board.filter((r) => r.block.kind === "task").sort((a, b) => a.number - b.number);
  for (const r of tasks) {
    if (goal === null || r.block.parent !== goal) {
      parts.set(r.number, OTHER_PART);
      continue;
    }
    const held = isWorker(r.creator) ? heldWhenPosting(board, r.creator, r.chain[0].seq) : null;
    const theirs = held === null ? undefined : parts.get(held);
    parts.set(r.number, theirs && theirs !== OTHER_PART ? theirs : partId(r.number));
  }
  return parts;
}
