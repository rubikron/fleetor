// The Scoreboard's data (WP-34): one read when the view opens, one per pick or
// Refresh. Nothing polls and nothing is pushed, so a read never wakes an agent
// (D-110).

import { useCallback, useEffect, useState } from "react";
import { scoreboardCompare, scoreboardGoals, scoreboardLineage, scoreboardLive } from "./api";
import type { CompareView, GoalView, RunRecord, ScoreboardView } from "./types";

export type Scope = "run" | "lineage" | "all";
export type GroupBy = "composition" | "goal";

export interface ScoreboardState {
  scope: Scope;
  setScope: (scope: Scope) => void;
  groupBy: GroupBy;
  setGroupBy: (by: GroupBy) => void;
  /// The archived lineage on screen: the newest run's id, or `null` when none.
  selected: string | null;
  /// This run or one lineage, by `scope`.
  view: ScoreboardView | null;
  /// Every archived lineage, by fleet composition.
  compare: CompareView | null;
  /// One lineage's tasks by goal.
  goals: GoalView | null;
  /// When the live run was read, for the "read 21:07:12" chip.
  readMs: number | null;
  error: string | null;
  loading: boolean;
  select: (id: string) => void;
  refresh: () => void;
}

export function useScoreboard(rows: RunRecord[], active: boolean): ScoreboardState {
  const archived = rows.filter((r) => r.state === "archived");
  const [scopePicked, setScope] = useState<Scope | null>(null);
  const [groupBy, setGroupBy] = useState<GroupBy>("composition");
  const [picked, setPicked] = useState<string | null>(null);
  const [view, setView] = useState<ScoreboardView | null>(null);
  const [compare, setCompare] = useState<CompareView | null>(null);
  const [goals, setGoals] = useState<GoalView | null>(null);
  const [readMs, setReadMs] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [nonce, setNonce] = useState(0);

  const scope: Scope = scopePicked ?? (archived.length > 0 ? "lineage" : "run");
  const selected =
    picked && archived.some((r) => r.id === picked) ? picked : (archived[0]?.id ?? null);

  useEffect(() => {
    if (!active) return;
    const byGoal = scope === "all" && groupBy === "goal";
    if ((scope === "lineage" || byGoal) && !selected) return;
    let cancelled = false;
    setLoading(true);
    setView(null);
    setCompare(null);
    setGoals(null);
    const done = (apply: () => void) => {
      if (cancelled) return;
      apply();
      setReadMs(Date.now());
      setError(null);
    };
    const read: Promise<void> =
      scope === "run"
        ? scoreboardLive().then((v) => done(() => setView(v)))
        : scope === "lineage"
          ? scoreboardLineage(selected as string).then((v) => done(() => setView(v)))
          : byGoal
            ? scoreboardGoals(selected as string).then((v) => done(() => setGoals(v)))
            : scoreboardCompare().then((v) => done(() => setCompare(v)));
    read
      .catch((e) => !cancelled && setError(String(e)))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [active, scope, groupBy, selected, nonce]);

  const refresh = useCallback(() => setNonce((n) => n + 1), []);
  return {
    scope,
    setScope,
    groupBy,
    setGroupBy,
    selected,
    view,
    compare,
    goals,
    readMs,
    error,
    loading,
    select: setPicked,
    refresh,
  };
}
