// What the record says about one seat's setup, for the start gate (WP-38, D-204).
// Pure: the gate reads the setups once and every seat's hint is derived from that.

import type { SetupRow, SetupsView } from "./types";

export type SeatRole = "orch" | "worker";

/// A setup as the Scoreboard keys it: role, harness, and the model id a launch records.
export interface SetupKey {
  role: SeatRole;
  harness: string;
  model: string;
}

export type SetupHint =
  | { kind: "history"; key: SetupKey; row: SetupRow }
  | { kind: "few"; key: SetupKey; row: SetupRow }
  | { kind: "none"; key: SetupKey };

/// A launch records the picked slug verbatim and nothing for the sentinel, so a seat
/// on the sentinel has no setup to look up and gets no hint.
export function setupHint(
  view: SetupsView | null,
  role: SeatRole,
  harness: string,
  model: string | null,
): SetupHint | null {
  if (view === null || model === null) return null;
  const key: SetupKey = { role, harness, model };
  const row = view.rows.find((r) => r.role === role && r.harness === harness && r.model === model);
  if (row === undefined || row.n === 0) return { kind: "none", key };
  return { kind: row.enough ? "history" : "few", key, row };
}

export function sameSetup(a: SetupKey, b: SetupKey): boolean {
  return a.role === b.role && a.harness === b.harness && a.model === b.model;
}
