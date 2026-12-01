// The Scoreboard's data (WP-34): one read when the view opens, one per pick or
// Refresh. Nothing polls and nothing is pushed, so a read never wakes an agent
// (D-110).

import { useCallback, useEffect, useState } from "react";
import { scoreboardLineage } from "./api";
import type { RunRecord, ScoreboardView } from "./types";

export interface ScoreboardState {
  /// The archived lineage on screen: the newest run's id, or `null` when none.
  selected: string | null;
  view: ScoreboardView | null;
  error: string | null;
  loading: boolean;
  select: (id: string) => void;
  refresh: () => void;
}

export function useScoreboard(rows: RunRecord[], active: boolean): ScoreboardState {
  const archived = rows.filter((r) => r.state === "archived");
  const [picked, setPicked] = useState<string | null>(null);
  const [view, setView] = useState<ScoreboardView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [nonce, setNonce] = useState(0);

  const selected =
    picked && archived.some((r) => r.id === picked) ? picked : (archived[0]?.id ?? null);

  useEffect(() => {
    if (!active || !selected) return;
    let cancelled = false;
    setLoading(true);
    scoreboardLineage(selected)
      .then((v) => {
        if (cancelled) return;
        setView(v);
        setError(null);
      })
      .catch((e) => !cancelled && setError(String(e)))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [active, selected, nonce]);

  const refresh = useCallback(() => setNonce((n) => n + 1), []);
  return { selected, view, error, loading, select: setPicked, refresh };
}
