// The Scoreboard's data (WP-34): one read when the view opens, one per pick or
// Refresh. Nothing polls and nothing is pushed, so a read never wakes an agent
// (D-110).

import { useCallback, useEffect, useState } from "react";
import { scoreboardLineage, scoreboardLive } from "./api";
import type { RunRecord, ScoreboardView } from "./types";

export type Scope = "run" | "lineage";

export interface ScoreboardState {
  scope: Scope;
  setScope: (scope: Scope) => void;
  /// The archived lineage on screen: the newest run's id, or `null` when none.
  selected: string | null;
  view: ScoreboardView | null;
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
  const [picked, setPicked] = useState<string | null>(null);
  const [view, setView] = useState<ScoreboardView | null>(null);
  const [readMs, setReadMs] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [nonce, setNonce] = useState(0);

  const scope: Scope = scopePicked ?? (archived.length > 0 ? "lineage" : "run");
  const selected =
    picked && archived.some((r) => r.id === picked) ? picked : (archived[0]?.id ?? null);

  useEffect(() => {
    if (!active) return;
    if (scope === "lineage" && !selected) return;
    let cancelled = false;
    setLoading(true);
    setView(null);
    const read = scope === "run" ? scoreboardLive() : scoreboardLineage(selected as string);
    read
      .then((v) => {
        if (cancelled) return;
        setView(v);
        setReadMs(Date.now());
        setError(null);
      })
      .catch((e) => !cancelled && setError(String(e)))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [active, scope, selected, nonce]);

  const refresh = useCallback(() => setNonce((n) => n + 1), []);
  return { scope, setScope, selected, view, readMs, error, loading, select: setPicked, refresh };
}
