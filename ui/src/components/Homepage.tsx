// The first screen (WP-43, D-360, D-362): a folder, one fleet line and Start. The goal is
// the operator's first message to orch after Start, never a field here.

import { useCallback, useState, useEffect, type ReactNode } from "react";
import { fetchNextConfig, gateHosts, gateLimits, newTarget, pickTarget } from "../fleet/api";
import {
  DEFAULT_YOUR_LOGIN,
  ORCH,
  SEAT_CEILING,
  canTakeASeat,
  workerPane,
  type FleetConfig,
  type GateState,
  type Limits,
  type SeatChoice,
  type SeatPick,
  type SetupsView,
} from "../fleet/types";
import type { RunsView } from "../fleet/useRuns";
import { useSeatPickers, type SeatPickers } from "../ui/useSeatPickers";
import { harnessName } from "../receipt/taskData";
import { useGateSetups } from "../fleet/useScoreboard";
import type { SetupKey } from "../fleet/setupHint";
import { SeatRow } from "./StartGate";
import { HomeCards, type HomeCardsProps } from "./MissionControl";

interface HomepageProps {
  runs: RunsView;
  /// A launch is in flight: Start and the session rows wait for it.
  launching: boolean;
  /// Why the last launch brought no fleet up, shown under Start.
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

const COUNT = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight"];

/// What Start does, in the operator's words (D-361, D-362, D-110).
export function startLine(workers: number): string {
  const n = COUNT[workers] ?? String(workers);
  return `Orch and ${n} worker${workers === 1 ? "" : "s"} start in their own clone of this folder. Nobody acts until you message orch.`;
}

function liveWorkers(gate: GateState) {
  return gate.seats.workers.filter((s) => s !== null);
}

/// The fleet line's parts: orch's harness, the worker count and their harnesses.
export function fleetParts(gate: GateState): { orch: string; workers: number; harnesses: string } {
  const live = liveWorkers(gate);
  return {
    orch: harnessName(gate.seats.orch.harness),
    workers: live.length,
    harnesses: [...new Set(live.map((s) => harnessName(s.harness)))].join(", "),
  };
}

/// The machine has no harness that can take a seat (D-194's state).
export function nothingRunnable(gate: GateState): boolean {
  return !gate.harnesses.some(canTakeASeat);
}

/// The fleet line's network word: D-233's defaults, plus what the operator added.
export function networkWord(hosts: string[]): string {
  return hosts.length === 0 ? "defaults" : `defaults + ${hosts.length}`;
}

const HOSTS_KEY = "fleetor:hosts";

/// Added hosts are remembered per folder (WP-43).
function useHosts(target: string | undefined) {
  const [hosts, setHosts] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const push = useCallback(
    (next: string[]) => {
      void gateHosts(next)
        .then((clean) => {
          setHosts(clean);
          setError(null);
          if (target) window.localStorage.setItem(`${HOSTS_KEY}:${target}`, JSON.stringify(clean));
        })
        .catch((e) => setError(String(e)));
    },
    [target],
  );
  useEffect(() => {
    if (target === undefined) return;
    let saved: unknown = [];
    try {
      saved = JSON.parse(window.localStorage.getItem(`${HOSTS_KEY}:${target}`) ?? "[]");
    } catch {
      saved = [];
    }
    push(Array.isArray(saved) ? saved.filter((h): h is string => typeof h === "string") : []);
  }, [target, push]);
  return { hosts, error, push };
}

export interface StartPanelProps {
  config: FleetConfig | null;
  /// Extra worker hosts for the fleet line's network word.
  hosts?: string[];
  gate: GateState | null;
  loading: boolean;
  launching: boolean;
  errors: string[];
  onChoose: () => void;
  onNew: () => void;
  onChange: () => void;
  onStart: () => void;
  onRecheck: () => void;
  rechecking: boolean;
  /// The fleet panel, shown inline under the fleet line while open (D-384: no overlays).
  sheet?: ReactNode;
}

/// The folder row, the fleet line and Start. Pure, so a render probe can mount every state.
export function StartPanel({
  config,
  hosts = [],
  gate,
  loading,
  launching,
  errors,
  onChoose,
  onNew,
  onChange,
  onStart,
  onRecheck,
  rechecking,
  sheet,
}: StartPanelProps) {
  const folder = config?.target_path ?? "";
  const refusals = gate?.verdict.refusals ?? [];
  const blocked = gate !== null && nothingRunnable(gate);

  const parts = gate ? fleetParts(gate) : null;
  const ready = !!folder && !!gate && refusals.length === 0 && !launching;
  const loggedIn = gate ? gate.harnesses.filter(canTakeASeat).map((h) => h.name) : [];

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Enter" && e.metaKey && ready && !blocked) onStart();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [ready, blocked, onStart]);

  return (
    <div className="start">
      <h1 className="start__heading">Open a folder</h1>
      <div className="start__folder">
        <span className={`start__field mono${folder ? "" : " start__field--empty"}`}>
          {folder || "No folder chosen"}
        </span>
        <button className="start__btn" onClick={onChoose}>
          Choose…
        </button>
        <button className="start__btn" onClick={onNew}>
          New folder
        </button>
      </div>

      <div className="start__fleet">
        {parts ? (
          <span className="start__fleet-text">
            Fleet · orch <span className="mono">{parts.orch}</span> · {parts.workers} worker
            {parts.workers === 1 ? "" : "s"} <span className="mono">{parts.harnesses}</span> · network:{" "}
            {networkWord(hosts)}
          </span>
        ) : (
          <span className="start__fleet-text">
            Fleet · {loading ? "checking your logins…" : "unavailable"}
          </span>
        )}
        {gate && (
          <button className="start__link" onClick={onChange} aria-expanded={!!sheet}>
            {sheet ? "done" : "change"}
          </button>
        )}
      </div>
      {sheet}

      {config && config.dirty > 0 && (
        <p className="start__dirty">
          This folder has {config.dirty} uncommitted change{config.dirty === 1 ? "" : "s"}. The
          fleet starts from your last commit
          {config.head ? <code className="mono"> {config.head}</code> : null}; your edits stay here.
        </p>
      )}

      {blocked ? (
        <div className="start__setup">
          <p>fLeetor runs Claude Code, codex or opencode. Install one and log in from any terminal:</p>
          <p className="mono">claude · codex login · opencode auth login</p>
          <button className="start__btn" onClick={onRecheck} disabled={rechecking}>
            {rechecking ? "Checking…" : "Check again"}
          </button>
        </div>
      ) : (
        <div className="start__go">
          <button className="start__primary" onClick={onStart} disabled={!ready}>
            Start <span className="start__kbd">⌘↩</span>
          </button>
          <span className="start__line">
            {folder && parts ? startLine(parts.workers) : "Choose a folder to start."}
          </span>
        </div>
      )}

      {loggedIn.length > 0 && <p className="start__line">Logged in: {loggedIn.map(harnessName).join(" · ")}</p>}

      {refusals.map((r) => (
        <p key={r.seat} className="start__error">
          {r.seat}: {r.reason}
        </p>
      ))}
      {errors.map((e) => (
        <p key={e} className="start__error">
          {e}
        </p>
      ))}
    </div>
  );
}

/// The pre-fill's reason while the seat still holds it; "your pick" once it was changed.
export function whyFor(pick: SeatPick | undefined, seat: SeatChoice): string | undefined {
  if (!pick) return undefined;
  return pick.harness === seat.harness && pick.model === seat.model ? pick.why : "your pick";
}

/// The limits row: blank means no limit. Time is shown in hours, stored in minutes.
function LimitsPanel() {
  const [limits, setLimits] = useState<Limits | null>(null);
  useEffect(() => {
    void gateLimits().then(setLimits).catch(() => {});
  }, []);
  if (!limits) return null;
  const save = (next: Limits) => {
    setLimits(next);
    void gateLimits(next).then(setLimits).catch(() => {});
  };
  const num = (v: string) => (v.trim() === "" || Number.isNaN(Number(v)) ? null : Number(v));
  return (
    <div className="start-sheet__section">
      <h3>Limits for this run</h3>
      <div className="start-sheet__row">
        <label>
          spend $
          <input
            className="start-sheet__num mono"
            inputMode="decimal"
            defaultValue={limits.spend_usd ?? ""}
            onBlur={(e) => save({ ...limits, spend_usd: num(e.target.value) })}
          />
        </label>
        <label>
          time h
          <input
            className="start-sheet__num mono"
            inputMode="decimal"
            defaultValue={limits.time_min === null ? "" : limits.time_min / 60}
            onBlur={(e) => {
              const h = num(e.target.value);
              save({ ...limits, time_min: h === null ? null : Math.round(h * 60) });
            }}
          />
        </label>
        <label>
          failed attempts per task
          <input
            className="start-sheet__num mono"
            inputMode="numeric"
            defaultValue={limits.attempts ?? ""}
            onBlur={(e) => {
              const n = num(e.target.value);
              save({ ...limits, attempts: n === null ? null : Math.round(n) });
            }}
          />
        </label>
      </div>
      <p className="start__line">
        On a breach every pane stops at its next tool call and you decide; messages still go. Spend
        counts priced seats only (Claude Code).
      </p>
    </div>
  );
}

/// Worker network for this run (D-263): D-233's defaults, plus hosts the operator adds.
function NetworkPanel({ hosts, error, onChange }: { hosts: string[]; error: string | null; onChange: (h: string[]) => void }) {
  const [draft, setDraft] = useState("");
  const add = () => {
    const host = draft.trim();
    if (!host) return;
    onChange([...hosts, host]);
    setDraft("");
  };
  return (
    <div className="start-sheet__section">
      <h3>Network for workers</h3>
      <div className="start-sheet__chips">
        <span className="start-sheet__chip" title="package registries and each harness's own API host (D-233)">
          registries + harness API
        </span>
        {hosts.map((h) => (
          <span key={h} className="start-sheet__chip mono">
            {h}
            <button aria-label={`remove ${h}`} onClick={() => onChange(hosts.filter((x) => x !== h))}>
              ×
            </button>
          </span>
        ))}
      </div>
      <div className="start-sheet__row">
        <input
          className="start-sheet__host mono"
          placeholder="docs.rs, localhost, github.com"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") add();
          }}
        />
        <button className="start__btn" onClick={add} disabled={!draft.trim()}>
          Add host
        </button>
      </div>
      {error && <p className="start__error">{error}</p>}
    </div>
  );
}

interface FleetSheetProps {
  gate: GateState;
  network: { hosts: string[]; error: string | null; push: (h: string[]) => void };
  pickers: SeatPickers;
  setups: SetupsView | null;
  onScoreboard?: (key: SetupKey) => void;
  onClose: () => void;
}

/// "change": seats, worker count and, on request, models. Network and limits join later
/// (D-263, D-259). A stand-in for S5's sheet primitive.
export function FleetSheet({ gate, network, pickers, setups, onScoreboard, onClose }: FleetSheetProps) {
  const [showModels, setShowModels] = useState(false);
  const workers = gate.seats.workers;
  const count = workers.filter((s) => s !== null).length;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <section className="start-sheet" aria-label="Change the fleet">
      <ul className="start-sheet__seats pane-gate__facts">
        <SeatRow
          label="orch"
          gate={gate}
          seat={gate.seats.orch}
          sentinel={DEFAULT_YOUR_LOGIN}
          onHarness={(h) => pickers.chooseHarness(ORCH, h)}
          onModel={(m) => pickers.chooseModel(ORCH, m)}
          setups={setups}
          onScoreboard={onScoreboard}
          role="orch"
          orchestrator
          showModel={showModels}
          showFacts={false}
          aside={whyFor(pickers.picks[ORCH], gate.seats.orch)}
        />
        {workers.map((seat, at) => {
          const slot = at + 1;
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
              setups={setups}
              onScoreboard={onScoreboard}
              showModel={showModels}
              showFacts={false}
              aside={whyFor(pickers.picks[workerPane(slot)], seat)}
            />
          );
        })}
      </ul>
      <div className="start-sheet__row">
        <span>workers</span>
        <button
          className="start__btn"
          aria-label="one fewer worker"
          disabled={count <= 1}
          onClick={() => pickers.setWorkerCount(count - 1)}
        >
          −
        </button>
        <span className="mono">{count}</span>
        <button
          className="start__btn"
          aria-label="one more worker"
          disabled={count >= SEAT_CEILING}
          onClick={() => pickers.setWorkerCount(count + 1)}
        >
          +
        </button>
        <span className="start-sheet__grow" />
        <button className="start__link" onClick={() => setShowModels(!showModels)}>
          {showModels ? "hide models" : "show models"}
        </button>
      </div>
      <NetworkPanel hosts={network.hosts} error={network.error} onChange={network.push} />
      <LimitsPanel />
      <div className="start-sheet__row">
        <button className="start__btn" onClick={pickers.recheck} disabled={pickers.rechecking}>
          {pickers.rechecking ? "Re-checking…" : "Re-check logins"}
        </button>
      </div>
    </section>
  );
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
  const [pickError, setPickError] = useState<string | null>(null);
  const [sheet, setSheet] = useState(false);
  const closeSheet = useCallback(() => setSheet(false), []);
  // The pre-fill and the remembered overrides are per folder (D-248).
  const pickers = useSeatPickers(config ? config.target_path : pickError ? null : undefined);
  const network = useHosts(config?.target_path);
  const setups = useGateSetups();

  const loadConfig = useCallback(() => {
    fetchNextConfig()
      .then(setConfig)
      .catch((e) => setPickError(String(e)));
  }, []);
  useEffect(loadConfig, [loadConfig]);

  const adopt = (pick: () => Promise<string | null>) => async () => {
    setPickError(null);
    try {
      if (await pick()) {
        loadConfig();
        onTargetChanged();
      }
    } catch (e) {
      setPickError(String(e));
    }
  };

  const errors = [pickError, pickers.error, launchError].filter((e): e is string => !!e);

  return (
    <div className="home">
      {fleet && <HomeCards {...fleet} />}
      <div className="homepage">
        <StartPanel
          config={config}
          hosts={network.hosts}
          gate={pickers.gate}
          loading={pickers.loading}
          launching={launching}
          errors={errors}
          onChoose={adopt(pickTarget)}
          onNew={adopt(newTarget)}
          onChange={() => setSheet(!sheet)}
          onStart={onStart}
          onRecheck={pickers.recheck}
          rechecking={pickers.rechecking}
          sheet={
            sheet && pickers.gate ? (
              <FleetSheet
                gate={pickers.gate}
                network={network}
                pickers={pickers}
                setups={setups}
                onScoreboard={onScoreboard}
                onClose={closeSheet}
              />
            ) : undefined
          }
        />
        {runs.runs.length > 0 && (
          <div className="homepage__sessions">
            <h3 className="homepage__heading">Recent</h3>
            <ul className="homepage__run-list">
              {runs.runs.slice(0, 5).map((run) => {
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
                            : `${run.messages} msgs${run.target ? ` · ${run.target}` : ""}`}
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
            {runs.error && <p className="start__error">{runs.error}</p>}
          </div>
        )}
      </div>
    </div>
  );
}
