// The Scoreboard's data (WP-38): one read when the view opens. Nothing polls and
// nothing is pushed, so a read never wakes an agent (D-110).

import { useEffect, useState } from "react";
import { scoreboardSetups } from "./api";
import type { SetupsView } from "./types";

export interface ScoreboardState {
  setups: SetupsView | null;
  error: string | null;
  loading: boolean;
}

export function useScoreboard(active: boolean): ScoreboardState {
  const [setups, setSetups] = useState<SetupsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    setLoading(true);
    scoreboardSetups()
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
  }, [active]);

  return { setups, error, loading };
}
