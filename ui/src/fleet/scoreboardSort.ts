// Sorting the Setups and Teams tables by one measure at a time (D-206). Rows under n = 5 sort
// among themselves and stay below the rows with enough tasks; a cell with no number
// sorts last whichever way the column runs. Nothing here scores or ranks.

import type { SetupRow, TeamRow } from "./types";

export type SortKey = "confirmed" | "rework" | "check_gap" | "interventions" | "cost" | "median";
export interface Sort {
  key: SortKey;
  dir: "asc" | "desc";
}

export function nextSort(cur: Sort | null, key: SortKey): Sort | null {
  if (cur?.key !== key) return { key, dir: "asc" };
  return cur.dir === "asc" ? { key, dir: "desc" } : null;
}

type Sortable = (SetupRow | TeamRow) & { check_gap?: SetupRow["check_gap"]; median_ms?: number | null };

function value(row: Sortable, key: SortKey): number | null {
  switch (key) {
    case "confirmed":
      return row.confirmed.n ? row.confirmed.k / row.confirmed.n : null;
    case "rework":
      return row.rework && row.rework.n ? row.rework.k / row.rework.n : null;
    case "check_gap":
      return row.check_gap && row.check_gap.n ? row.check_gap.k / row.check_gap.n : null;
    case "interventions":
      return row.interventions.n ? row.interventions.per_task : null;
    case "cost":
      return row.cost.state === "priced" ? row.cost.usd : null;
    case "median":
      return row.median_ms ?? null;
  }
}

export function sortRows<T extends Sortable>(rows: T[], sort: Sort | null): T[] {
  if (!sort) return rows;
  const sign = sort.dir === "asc" ? 1 : -1;
  const within = (group: T[]) =>
    group
      .map((row, i) => ({ row, i, v: value(row, sort.key) }))
      .sort((a, b) => {
        if (a.v === null || b.v === null) return a.v === b.v ? a.i - b.i : a.v === null ? 1 : -1;
        return sign * (a.v - b.v) || a.i - b.i;
      })
      .map((x) => x.row);
  return [...within(rows.filter((r) => r.enough)), ...within(rows.filter((r) => !r.enough))];
}
