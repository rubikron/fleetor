// The fleet's live worker seats (D-247): the ones placed at launch, plus any
// orch added mid-run. Slots are never reused within a run, so pane ids are keys.

import { WORKER_SLOTS, workerPane, ORCH, type PaneId } from "./types";

const slotOf = (pane: PaneId) => Number(pane.replace(/^worker-/, "")) || 0;

/// Workers in slot order. `boot` is the launch's `seats` (orch first); an older
/// backend sends none, and then every slot not `off` counts.
export function liveSeats(boot: PaneId[] | undefined, added: PaneId[], off: Set<PaneId>): PaneId[] {
  const placed = boot && boot.length > 0 ? boot.filter((p) => p !== ORCH) : WORKER_SLOTS.map(workerPane).filter((p) => !off.has(p));
  return [...new Set([...placed, ...added])].sort((a, b) => slotOf(a) - slotOf(b));
}
