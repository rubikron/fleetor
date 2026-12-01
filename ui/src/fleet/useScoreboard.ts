// The Scoreboard's data (WP-38): one read when the view opens. Nothing polls and
// nothing is pushed, so a read never wakes an agent (D-110).

import { useEffect, useState } from "react";
import { scoreboardSetups, scoreboardTeams } from "./api";
import type { SetupsView, TeamsView } from "./types";
import type { SetupKey } from "./setupHint";

export interface ScoreboardFilter {
  repo: string | null;
  days: number | null;
}

export type ScoreboardTab = "setups" | "teams";

export interface ScoreboardState {
  setups: SetupsView | null;
  teams?: TeamsView | null;
  tab?: ScoreboardTab;
  setTab?: (tab: ScoreboardTab) => void;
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
  const [teams, setTeams] = useState<TeamsView | null>(null);
  const [tab, setTab] = useState<ScoreboardTab>("setups");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [focus, setFocus] = useState<SetupKey | null>(null);
  const [filter, setFilterState] = useState<ScoreboardFilter>({ repo: null, days: null });

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    setLoading(true);
    const read =
      tab === "teams"
        ? scoreboardTeams(filter.repo, filter.days).then((v) => !cancelled && setTeams(v))
        : scoreboardSetups(filter.repo, filter.days).then((v) => !cancelled && setSetups(v));
    read
      .then(() => {
        if (!cancelled) setError(null);
      })
      .catch((e) => !cancelled && setError(String(e)))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [active, filter, tab]);

  const setFilter = (next: Partial<ScoreboardFilter>) => setFilterState((f) => ({ ...f, ...next }));
  return { setups, teams, tab, setTab, error, loading, filter, setFilter, focus, setFocus };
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
