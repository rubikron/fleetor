// The Scoreboard's data (WP-38): one read when the view opens, and the live run's
// tokens every few seconds while it stays open (D-495). A read never wakes an agent (D-110).

import { useEffect, useState } from "react";
import { scoreboardRunTokens, scoreboardSetups, scoreboardTeams } from "./api";
import type { SeatTokens, SetupsView, TeamsView } from "./types";
import type { SetupKey } from "./setupHint";

export interface ScoreboardFilter {
  repo: string | null;
  days: number | null;
}

const TOKENS_MS = 5000;

export type ScoreboardTab = "setups" | "teams";

export interface ScoreboardState {
  setups: SetupsView | null;
  teams?: TeamsView | null;
  tab?: ScoreboardTab;
  setTab?: (tab: ScoreboardTab) => void;
  /// The live run's tokens by seat; null with no fleet up.
  run?: SeatTokens[] | null;
  runError?: string | null;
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

  const [run, setRun] = useState<SeatTokens[] | null>(null);
  const [runError, setRunError] = useState<string | null>(null);
  useEffect(() => {
    if (!active) return;
    let live = true;
    let timer: number | undefined;
    const read = async () => {
      try {
        const next = await scoreboardRunTokens();
        if (!live) return;
        setRun(next);
        setRunError(null);
      } catch (e) {
        if (live) setRunError(String(e));
      }
      if (live) timer = window.setTimeout(read, TOKENS_MS);
    };
    void read();
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [active]);

  const setFilter = (next: Partial<ScoreboardFilter>) => setFilterState((f) => ({ ...f, ...next }));
  return { setups, teams, tab, setTab, run, runError, error, loading, filter, setFilter, focus, setFocus };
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
