// Where two neighbouring Teams rows' confirmed intervals overlap (D-205). Only rows with
// enough tasks have an interval, so a row under n = 5 never overlaps anything.

import type { TeamRow } from "./types";

export interface Band {
  lo: number;
  hi: number;
}

export function sharedBand(a: TeamRow, b: TeamRow): Band | null {
  const [x, y] = [a.confirmed.interval, b.confirmed.interval];
  if (!a.enough || !b.enough || !x || !y) return null;
  const lo = Math.max(x.lo, y.lo);
  const hi = Math.min(x.hi, y.hi);
  return lo <= hi ? { lo, hi } : null;
}

/// Entry `i` is the band rows `i` and `i + 1` share, in the order given.
export function adjacentBands(rows: TeamRow[]): (Band | null)[] {
  return rows.slice(1).map((row, i) => sharedBand(rows[i], row));
}
