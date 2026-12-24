// A webview reload mid-run (D-454): the live fleet comes back from the backend's
// boot snapshot and its log, and a pending `--launch` is never run over it.

import type { FleetEvent, PaneId, Reattach } from "./types";

export interface Attached {
  off: PaneId[];
  seats: PaneId[];
  /// The highest seq replayed; live events at or below it are already shown.
  replayedTo: number;
}

/// Replays the live fleet's log, oldest first, through `take`; null when none runs.
export async function reattachFleet(current: () => Promise<Reattach | null>, take: (event: FleetEvent) => void): Promise<Attached | null> {
  const live = await current();
  if (!live) return null;
  for (const event of live.events) take(event);
  const replayedTo = live.events.reduce((top, e) => Math.max(top, e.seq), 0);
  return { off: live.off, seats: live.seats, replayedTo };
}

export interface BootSteps<S> {
  reattach: () => Promise<{ off: PaneId[]; seats: PaneId[] } | null>;
  attached: (live: { off: PaneId[]; seats: PaneId[] }) => void;
  pending: () => Promise<S | null>;
  launch: (source: S) => void;
}

/// Once the listeners are up: reattach a running fleet, otherwise run a pending launch.
export async function bootFleet<S>(steps: BootSteps<S>): Promise<"attached" | "launched" | "idle"> {
  const live = await steps.reattach().catch(() => null);
  if (live) {
    steps.attached(live);
    return "attached";
  }
  const pending = await steps.pending();
  if (!pending) return "idle";
  steps.launch(pending);
  return "launched";
}
