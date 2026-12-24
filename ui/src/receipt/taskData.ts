// A task card's facts, read off the chain and the stage strip's git data (D-253).

import type { TaskRecord } from "../fleet/board";
import { receiptCommit, type StageGit } from "../fleet/stages";
import type { ChainEvent, PaneIdentityMap } from "../fleet/types";
import type { TaskStoreInfo } from "../fleet/useFleet";
import type { TaskCardData } from "./card";

const HARNESS: Record<string, string> = { "claude-code": "Claude Code" };
export const harnessName = (id: string) => HARNESS[id] ?? id;

/// Null when the task has no receipt.
export function taskCardData(
  record: TaskRecord,
  goal: TaskRecord | undefined,
  git: StageGit,
  store: TaskStoreInfo | null,
  panes: PaneIdentityMap,
): TaskCardData | null {
  const before = (i: number, match: (e: ChainEvent) => boolean) => record.chain.slice(0, i).reverse().find(match);
  const event = before(record.chain.length, (e) => e.entry.entry === "receipt");
  if (event?.entry.entry !== "receipt") return null;
  const receipt = event.entry;
  const commit = receiptCommit(record);
  const fact = commit ? git.get(commit) : undefined;
  const claimed = before(record.chain.indexOf(event), (e) => e.entry.entry === "taken-up");
  const done = before(record.chain.length, (e) => e.entry.entry === "status" && e.entry.status === "done");
  // Panes describe this run only; an older receipt's harness is not known.
  const pane = store?.live && store.run === event.run ? panes[event.from] : undefined;
  return {
    number: record.number,
    title: record.block.outcome,
    repo: store?.target.split("/").filter(Boolean).pop() ?? null,
    goal: goal?.block.outcome ?? null,
    seat: event.from,
    harness: pane ? harnessName(pane.harness) : null,
    model: pane?.model ?? null,
    at: event.at,
    check: receipt.check,
    status: receipt.status,
    commit: receipt.commit ?? null,
    branch: receipt.branch ?? null,
    uncommitted: !!receipt.uncommitted,
    claimedAt: claimed?.at ?? null,
    doneAt: record.status === "done" ? (done?.at ?? null) : null,
    accepted: receipt.status === "exit 0" && !receipt.uncommitted && (fact?.in_integration === true || fact?.in_trunk === true),
  };
}
