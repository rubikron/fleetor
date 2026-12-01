// The Scoreboard's data (WP-38): one read when the view opens. Nothing polls and
// nothing is pushed, so a read never wakes an agent (D-110).

import { useEffect, useState } from "react";
import { scoreboardSetups } from "./api";
import type { SetupsView } from "./types";
import type { SetupKey } from "./setupHint";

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
  /// Shows only this setup's row; set by the start gate's link, cleared by its chip.
  focus?: SetupKey | null;
  setFocus?: (focus: SetupKey | null) => void;
}

export function useScoreboard(active: boolean): ScoreboardState {
  const [setups, setSetups] = useState<SetupsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [focus, setFocus] = useState<SetupKey | null>(null);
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
  return { setups, error, loading, filter, setFilter, focus, setFocus };
}

/// The setups the start gate hints from: read once when the gate mounts, never again,
/// with no filters. A failed read leaves it null and the gate shows no hints.
export function useGateSetups(): SetupsView | null {
  const [setups, setSetups] = useState<SetupsView | null>(null);
  useEffect(() => {
    let cancelled = false;
    scoreboardSetups(null, null)
      .then((v) => !cancelled && setSetups(v))
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);
  return setups;
}
