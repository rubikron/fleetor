// A goal is a lineage of runs: a fresh run and every reopen of it (R1). Its key is the
// lineage root's sessions id; a run archived before WP-27 is its own goal.

import type { RunRecord } from "../fleet/types";

export const goalKey = (run: RunRecord): string => run.sessions ?? run.id;

/// One run per goal, the first seen in `runs` (newest first, as the list comes).
export function latestPerGoal(runs: RunRecord[]): RunRecord[] {
  const seen = new Set<string>();
  return runs.filter((r) => {
    const k = goalKey(r);
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  });
}
