import { useCallback, useState, useEffect, useRef } from "react";
import { fetchNextConfig, pickTarget, setTarget } from "../fleet/api";
import {
  DEFAULT_YOUR_LOGIN,
  ORCH,
  WORKER_SLOTS,
  workerPane,
  type FleetConfig,
} from "../fleet/types";
import type { RunsView } from "../fleet/useRuns";
import { useSeatPickers } from "../ui/useSeatPickers";
import { useGateSetups } from "../fleet/useScoreboard";
import type { SetupKey } from "../fleet/setupHint";
import { OffRow, SeatRow } from "./StartGate";
import { HomeCards, type HomeCardsProps } from "./MissionControl";

const DEBOUNCE_MS = 600;

interface HomepageProps {
  runs: RunsView;
  /// A launch is in flight: New fleet and the session rows wait for it.
  launching: boolean;
  /// Why the last launch brought no fleet up, shown beside New fleet.
  launchError: string | null;
  onStart: () => void;
  onOpen: (id: string) => void;
  onShowFleet: () => void;
  onTargetChanged: () => void;
  /// The live fleet's worker cards; null with no fleet running.
  fleet?: HomeCardsProps | null;
  /// Open the Scoreboard showing only this setup.
  onScoreboard?: (key: SetupKey) => void;
}

export function Homepage({
  runs,
  launching,
  launchError,
  onStart,
  onOpen,
  onShowFleet,
  onTargetChanged,
  fleet,
  onScoreboard,
}: HomepageProps) {
  // The gate's own config: the next fleet's target, not the running fleet's.
  const [config, setConfig] = useState<FleetConfig | null>(null);
  const [configExpanded, setConfigExpanded] = useState(true);
  const [picking, setPicking] = useState(false);
  const [pickError, setPickError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [draft, setDraft] = useState<string | null>(null);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pickers = useSeatPickers();
  const setups = useGateSetups();

  const loadConfig = useCallback(() => {
    fetchNextConfig()
      .then(setConfig)
      .catch((e) => setPickError(String(e)));
  }, []);
  useEffect(loadConfig, [loadConfig]);

  const targetPath = config?.target_path ?? "";
  const shown = draft ?? targetPath;

  const commit = async (value: string) => {
    const trimmed = value.trim();
    if (!trimmed || trimmed === targetPath) return;
    setSaving(true);
    setPickError(null);
    try {
      await setTarget(trimmed);
      setDraft(null);
      loadConfig();
      onTargetChanged();
    } catch (e) {
      setPickError(String(e));
    } finally {
      setSaving(false);
    }
  };

  const onInput = (value: string) => {
    setDraft(value);
    setPickError(null);
    if (timerRef.current) clearTimeout(timerRef.current);
    timerRef.current = setTimeout(() => void commit(value), DEBOUNCE_MS);
  };

  useEffect(() => {
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current);
    };
  }, []);

  const choose = async () => {
    setPicking(true);
    setPickError(null);
    try {
      const picked = await pickTarget();
      if (picked) {
        setDraft(null);
        loadConfig();
        onTargetChanged();
      }
    } catch (e) {
      setPickError(String(e));
    } finally {
      setPicking(false);
    }
  };

  const gate = pickers.gate;
  const workers = gate?.seats.workers ?? [];
  const live = workers.filter((s) => s !== null);
  const workerHarnesses = [...new Set(live.map((s) => s.harness))];
  const refusals = gate?.verdict.refusals ?? [];

  const configSummary = gate
    ? `${gate.seats.orch.harness} orch · ${workerHarnesses.join(", ")} workers · ${live.length} seats`
    : pickers.loading
      ? "loading…"
      : "unavailable";

  return (
    <div className="home">
      {fleet && <HomeCards {...fleet} />}
      <div className="homepage">
        <div className="homepage__sessions">
          <h3 className="homepage__heading">Recent sessions</h3>
          {runs.runs.length === 0 ? (
            <p className="homepage__empty">No past sessions yet.</p>
          ) : (
            <ul className="homepage__run-list">
              {runs.runs.slice(0, 10).map((run) => {
                const body = (
                  <>
                    <span className="homepage__run-label">{run.label || run.id.slice(0, 8)}</span>
                    <span className="homepage__run-meta mono">
                      {run.state === "running"
                        ? "Running now"
                        : run.state === "archiving"
                          ? "Archiving…"
                          : run.cannot_reopen
                        ? `can’t reopen — ${run.cannot_reopen}`
                        : `${run.messages} msgs · ${run.events} events${run.target ? ` · ${run.target}` : ""}`}
                    </span>
                  </>
                );
                return (
                  <li key={run.id}>
                    {run.state === "running" ? (
                      <button className="homepage__run" onClick={onShowFleet} title="Go to the running fleet">
                        {body}
                      </button>
                    ) : run.state === "archiving" || run.cannot_reopen ? (
                      <div className="homepage__run homepage__run--closed">{body}</div>
                    ) : (
                      <button
                        className="homepage__run"
                        onClick={() => onOpen(run.id)}
                        disabled={launching}
                        title="Open this session — the fleet you have now is archived first"
                      >
                        {body}
                      </button>
                    )}
                  </li>
                );
              })}
            </ul>
          )}
          {runs.error && <p className="homepage__error">{runs.error}</p>}
        </div>
        <div className="homepage__launch">
          <span className="brand" style={{ fontSize: "1.5rem" }}>FLEETOR</span>
          {config && (
            <span className="homepage__branch mono">{config.branch}</span>
          )}
          <div className="homepage__target">
            <input
              className="homepage__target-input mono"
              type="text"
              value={shown}
              spellCheck={false}
              autoCorrect="off"
              autoCapitalize="off"
              placeholder="/path/to/repo"
              aria-label="Target folder"
              disabled={saving}
              onChange={(e) => onInput(e.target.value)}
            />
            <button
              className="homepage__target-pick"
              onClick={() => void choose()}
              disabled={picking || saving}
            >
              {picking ? "…" : "Choose folder…"}
            </button>
          </div>
          {pickError && <p className="homepage__error">{pickError}</p>}

          <button
            className="homepage__config-toggle"
            onClick={() => setConfigExpanded(!configExpanded)}
            aria-expanded={configExpanded}
          >
            {configExpanded ? "▾" : "▸"} {configSummary}
          </button>

          {configExpanded && gate && (
            <ul className="homepage__config pane-gate__facts">
              <SeatRow
                label="orchestrator"
                gate={gate}
                seat={gate.seats.orch}
                sentinel={DEFAULT_YOUR_LOGIN}
                onHarness={(h) => pickers.chooseHarness(ORCH, h)}
                onModel={(m) => pickers.chooseModel(ORCH, m)}
                setups={setups}
                onScoreboard={onScoreboard}
                role="orch"
              />
              {WORKER_SLOTS.map((slot) => {
                const seat = workers[slot - 1];
                if (seat === null) return <OffRow key={slot} slot={slot} />;
                if (!seat) return null;
                return (
                  <SeatRow
                    key={slot}
                    label={`worker ${slot}`}
                    gate={gate}
                    seat={seat}
                    sentinel={DEFAULT_YOUR_LOGIN}
                    onHarness={(h) => pickers.chooseHarness(workerPane(slot), h)}
                    onModel={(m) => pickers.chooseModel(workerPane(slot), m)}
                    showFacts={workers[slot - 2]?.harness !== seat.harness}
                    setups={setups}
                    onScoreboard={onScoreboard}
                  />
                );
              })}
              <li className="pane-gate__fact">
                <span className="k">harness</span>
                <span className="v">change in Settings</span>
              </li>
            </ul>
          )}

          {pickers.error && <p className="homepage__error">{pickers.error}</p>}

          {(gate?.verdict.refusals ?? []).map((r) => (
            <p key={r.seat} className="homepage__error">
              {r.seat}: {r.reason}
            </p>
          ))}

          {launchError && <p className="homepage__error">{launchError}</p>}

          <div className="homepage__actions">
            <button
              className="homepage__start"
              onClick={onStart}
              disabled={refusals.length > 0 || launching}
            >
              New fleet
            </button>
            <button
              className="homepage__recheck"
              onClick={pickers.recheck}
              disabled={pickers.rechecking || pickers.loading}
            >
              {pickers.rechecking ? "Re-checking…" : "Re-check logins"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
