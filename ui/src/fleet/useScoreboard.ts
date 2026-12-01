// The Scoreboard's data (WP-38): one read when the view opens. Nothing polls and
// nothing is pushed, so a read never wakes an agent (D-110).

import { useEffect, useState } from "react";
import { scoreboardSetups } from "./api";
import type { SetupsView } from "./types";

export interface ScoreboardFilter {
  repo: string | null;
  days: number | null;
}

export interface ScoreboardState {
  setups: SetupsView | null;
  error: string | null;
  loading: boolean;
  filter: ScoreboardFilter;
  setFilter: (next: Partial<ScoreboardFilter>) => void;
}

export function useScoreboard(active: boolean): ScoreboardState {
  const [setups, setSetups] = useState<SetupsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [filter, setFilterState] = useState<ScoreboardFilter>({ repo: null, days: null });

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    setLoading(true);
    scoreboardSetups(filter.repo, filter.days)
      .then((v) => {
        if (cancelled) return;
        setSetups(v);
        setError(null);
      })
      .catch((e) => !cancelled && setError(String(e)))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [active, filter]);

  const setFilter = (next: Partial<ScoreboardFilter>) => setFilterState((f) => ({ ...f, ...next }));
  return { setups, error, loading, filter, setFilter };
}
