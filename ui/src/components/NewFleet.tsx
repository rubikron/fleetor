// New fleet (WP-43, D-307): a dialog over the frame, on first launch and from the sidebar.
// The goal is the operator's first message to orch after Start, never a field here (D-360).

import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { fetchNextConfig, gateHosts, gateLimits, newTarget, pickTarget, workerHosts } from "../fleet/api";
import {
  DEFAULT_YOUR_LOGIN,
  ORCH,
  canTakeASeat,
  workerPane,
  type FleetConfig,
  type GateState,
  type Limits,
  type SeatChoice,
  type SeatPick,
  type SetupsView,
} from "../fleet/types";
import { useSeatPickers, type SeatPickers } from "../ui/useSeatPickers";
import { harnessName } from "../lib/names";
import { useGateSetups } from "../fleet/useScoreboard";
import { setupHint, type SetupKey } from "../fleet/setupHint";
import { SeatRow, parseSeatValue, seatMenuOptions, seatValue } from "./StartGate";
import { Menu } from "../ui/Menu";
import { SetupHintLine } from "./SetupHintLine";

const COUNT = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight"];

/// What Start does, in the operator's words (D-361, D-362, D-110).
export function startLine(workers: number): string {
  const n = COUNT[workers] ?? String(workers);
  return `Orch and ${n} worker${workers === 1 ? "" : "s"} start in their own clone of this folder. orch adds or suspends seats as the work needs. Nobody acts until you message orch.`;
}

/// "a", "a and b", "a, b and c".
function andList(items: string[]): string {
  return items.length < 2 ? (items[0] ?? "") : `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`;
}

/// The line beside the stepper: the workers' harnesses, and that orch may add more.
export function workersLine(gate: GateState): string {
  const live = gate.seats.workers.filter((s): s is SeatChoice => s !== null);
  const names = andList([...new Set(live.map((s) => harnessName(s.harness)))]);
  return `worker${live.length === 1 ? "" : "s"} on ${names}`;
}

/// The machine has no harness that can take a seat (D-194's state).
export function nothingRunnable(gate: GateState): boolean {
  return !gate.harnesses.some(canTakeASeat);
}

/// The pre-fill's reason while the seat still holds it; "your pick" once it was changed.
export function whyFor(pick: SeatPick | undefined, seat: SeatChoice): string | undefined {
  if (!pick) return undefined;
  return pick.harness === seat.harness && pick.model === seat.model ? pick.why : "your pick";
}

/// The footer's line: what Start does, and first that it stops a running fleet.
export function footLine(workers: number, running: number | null): string {
  const line = startLine(workers);
  return running === null ? line : `The running fleet stops, then ${line.charAt(0).toLowerCase()}${line.slice(1)}`;
}

/// A worker seat's one why line: what the record says of its setup, then the pre-fill's reason.
export function seatWhy(setups: SetupsView | null, seat: SeatChoice, pick: SeatPick | undefined): string | undefined {
  const hint = setupHint(setups, "worker", seat.harness, seat.model);
  const record =
    hint === null
      ? undefined
      : hint.kind === "none"
        ? "no history for this setup"
        : hint.kind === "few"
          ? `${hint.row.n} task${hint.row.n === 1 ? "" : "s"} so far`
          : `${hint.row.confirmed.k} of ${hint.row.n} accepted`;
  return [record, whyFor(pick, seat)].filter(Boolean).join(" · ") || undefined;
}

/// A home-relative path, as the operator reads it.
export function shortPath(path: string): string {
  return path.replace(/^\/(?:Users|home)\/[^/]+(?=\/|$)/, "~");
}

const svg = (d: ReactNode) => (
  <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {d}
  </svg>
);
const I = {
  x: svg(<path d="M4 4l8 8M12 4l-8 8" />),
  chev: svg(<path d="M4 6l4 4 4-4" />),
  folder: svg(<path d="M2 4.5h4l1.5 1.5H14V12H2z" />),
  fplus: svg(
    <>
      <path d="M2 4.5h4l1.5 1.5H14V12H2z" />
      <path d="M8 7.5v3M6.5 9h3" />
    </>,
  ),
  sliders: svg(
    <>
      <path d="M3 5h6M12 5h1M3 11h1M7 11h6" />
      <circle cx="10.5" cy="5" r="1.5" />
      <circle cx="5.5" cy="11" r="1.5" />
    </>,
  ),
  agent: svg(
    <>
      <rect x="3" y="4" width="10" height="8" rx="2" />
      <path d="M6 8h.01M10 8h.01" />
    </>,
  ),
  text: svg(<path d="M3 12 6 4l3 8M4.2 9h3.6M11 8.5c1.6 0 2 .8 2 2V12M13 10.5c-2.5 0-3.2.4-3.2 1" />),
  plus: svg(<path d="M8 3v10M3 8h10" />),
  term: svg(
    <>
      <rect x="2" y="3" width="12" height="10" rx="1.5" />
      <path d="M5 7l2 1.5L5 10M8.5 10.5h2.5" />
    </>,
  ),
};

/// Orch's model, revealed by the sliders button: the vendor's list, or a typed name.
function OrchModel({ gate, seat, onModel }: { gate: GateState; seat: SeatChoice; onModel: (m: string) => void }) {
  const models = gate.harnesses.find((h) => h.name === seat.harness)?.models ?? [];
  const [typed, setTyped] = useState<string | null>(null);
  if (models.length > 0) {
    return (
      <label className="nf__dd nf__dd--under">
        <select aria-label="orch model" value={seat.model ?? ""} onChange={(e) => onModel(e.target.value)}>
          <option value="">{DEFAULT_YOUR_LOGIN}</option>
          {seat.model !== null && !models.some((m) => m.slug === seat.model) && <option value={seat.model}>{seat.model}</option>}
          {models.map((m) => (
            <option key={m.slug} value={m.slug}>
              {m.display_name}
            </option>
          ))}
        </select>
        {I.chev}
      </label>
    );
  }
  return (
    <label className="nf__dd nf__dd--under">
      <input
        aria-label="orch model"
        spellCheck={false}
        placeholder={DEFAULT_YOUR_LOGIN}
        value={typed ?? seat.model ?? ""}
        onChange={(e) => setTyped(e.target.value)}
        onBlur={() => {
          if (typed !== null) onModel(typed);
          setTyped(null);
        }}
      />
    </label>
  );
}

/// Worker network for this run (D-263) as one sentence: D-233's defaults plus added hosts.
function Network({
  registries,
  hosts,
  error,
  onChange,
}: {
  registries: number | null;
  hosts: string[];
  error: string | null;
  onChange: (h: string[]) => void;
}) {
  const [draft, setDraft] = useState("");
  const add = () => {
    const host = draft.trim();
    if (!host) return;
    onChange([...hosts, host]);
    setDraft("");
  };
  return (
    <div className="nf__sect">
      <div className="nf__lbl">Network for workers</div>
      <p className="nf__dim">
        Package registries and each harness&apos;s API{registries ? ` (${registries} hosts)` : ""}
        {hosts.length > 0 ? ", plus:" : "."}
      </p>
      {hosts.length > 0 && (
        <ul className="nf__hosts">
          {hosts.map((h) => (
            <li key={h}>
              <span className="mono">{h}</span>
              <button className="nf__ghost" aria-label={`remove ${h}`} title={`Remove ${h}`} onClick={() => onChange(hosts.filter((x) => x !== h))}>
                {I.x}
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="nf__row">
        <input
          className="nf__field mono"
          aria-label="add a host"
          placeholder="host, e.g. localhost:5432"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") add();
          }}
        />
        <button className="nf__btn" onClick={add} disabled={!draft.trim()}>
          {I.plus}Add host
        </button>
      </div>
      {error && <p className="nf__err">{error}</p>}
    </div>
  );
}

/// The run's limits (D-259): blank is no limit; time shows in hours, stored in minutes.
function LimitFields({ limits, onSave }: { limits: Limits | null; onSave: (l: Limits) => void }) {
  if (!limits) return null;
  const num = (v: string) => (v.trim() === "" || Number.isNaN(Number(v)) ? null : Number(v));
  const field = (label: string, value: number | null, mode: "decimal" | "numeric", save: (v: number | null) => void) => (
    <label>
      {label}
      <input className="nf__field nf__num mono" inputMode={mode} placeholder="none" defaultValue={value ?? ""} onBlur={(e) => save(num(e.target.value))} />
    </label>
  );
  return (
    <div className="nf__sect">
      <div className="nf__lbl">Limits for this run</div>
      <div className="nf__row nf__lim">
        {field("spend $", limits.spend_usd, "decimal", (v) => onSave({ ...limits, spend_usd: v }))}
        {field("time h", limits.time_min === null ? null : limits.time_min / 60, "decimal", (v) =>
          onSave({ ...limits, time_min: v === null ? null : Math.round(v * 60) }),
        )}
        {field("failed attempts per task", limits.attempts, "numeric", (v) =>
          onSave({ ...limits, attempts: v === null ? null : Math.round(v) }),
        )}
      </div>
      <p className="nf__small">A breach pauses every pane at its next tool call and asks you.</p>
    </div>
  );
}

export interface NewFleetDialogProps {
  config: FleetConfig | null;
  gate: GateState | null;
  pickers: SeatPickers;
  setups: SetupsView | null;
  network: { hosts: string[]; error: string | null; push: (h: string[]) => void };
  limits: Limits | null;
  onLimits: (l: Limits) => void;
  /// The running fleet's worker count; Start stops that fleet first (D-099). Null with none.
  running?: number | null;
  /// How many registry hosts workers reach by default (D-233).
  registries?: number | null;
  /// Why the folder couldn't be used or read: one line under the folder.
  folderError: string | null;
  /// Why the last launch brought no fleet up, or a refused seat.
  errors: string[];
  launching: boolean;
  /// Advanced starts open (the screenshot harness's state).
  advanced?: boolean;
  onChoose: () => void;
  onNew: () => void;
  onStart: (name: string) => void;
  onClose: () => void;
  onScoreboard?: (key: SetupKey) => void;
  /// The Scoreboard beside "Show models": the seats' record in full.
  onOpenScoreboard?: () => void;
}

/// The dialog itself, pure, so a render probe can mount every state.
export function NewFleetDialog({
  config,
  gate,
  pickers,
  setups,
  network,
  limits,
  onLimits,
  registries = null,
  running = null,
  folderError,
  errors,
  launching,
  advanced = false,
  onChoose,
  onNew,
  onStart,
  onClose,
  onScoreboard,
  onOpenScoreboard,
}: NewFleetDialogProps) {
  const [name, setName] = useState("");
  const orchListed = (gate?.harnesses.find((h) => h.name === gate.seats.orch.harness)?.models.length ?? 0) > 0;
  const orchHint = gate ? setupHint(setups, "orch", gate.seats.orch.harness, gate.seats.orch.model) : null;
  const showModel = !!gate && (!orchListed || !!orchHint);
  const [open, setOpen] = useState(advanced);
  const [showModels, setShowModels] = useState(false);
  // The all-workers menu (D-315): orch's pre-fill, one harness and model for all, or mixed.
  const liveWorkers = (gate?.seats.workers ?? []).filter((w): w is SeatChoice => w !== null);
  const names = (seats: { harness: string }[]) => andList([...new Set(seats.map((x) => harnessName(x.harness)))]);
  const workerPicks = (gate?.seats.workers ?? []).flatMap((w, at) => (w && pickers.picks[workerPane(at + 1)] ? [pickers.picks[workerPane(at + 1)]] : []));
  const hasPicks = workerPicks.length > 0 && workerPicks.length === liveWorkers.length;
  const onPicks = hasPicks && liveWorkers.every((w, at) => w.harness === workerPicks[at].harness && w.model === workerPicks[at].model);
  const pickNames = names(workerPicks);
  const mixedNames = names(liveWorkers);
  const allValue = onPicks ? "auto" : pickers.workersAgree && liveWorkers[0] ? seatValue(liveWorkers[0]) : "mixed";
  const box = useRef<HTMLDivElement>(null);

  const folder = config?.target_path ?? "";
  const blocked = gate !== null && nothingRunnable(gate);
  const refusals = gate?.verdict.refusals ?? [];
  const workers = gate ? gate.seats.workers.filter((s) => s !== null).length : 0;
  const ready = !!folder && !folderError && !!gate && refusals.length === 0 && !launching;

  // Focus goes once to the next thing to do: Folder when there is none, else Start.
  const focused = useRef(false);
  useEffect(() => {
    if (focused.current || (!config && !folderError)) return;
    const pick = (sel: string) => box.current?.querySelector<HTMLElement>(sel);
    const el = blocked ? pick(".nf__empty button") : !folder || folderError ? pick(".nf__folder") : ready ? pick(".nf__start") : null;
    if (el) {
      el.focus();
      focused.current = true;
    }
  }, [blocked, config, folder, folderError, ready]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !launching) onClose();
      if (e.key === "Enter" && e.metaKey && ready && !blocked) onStart(name);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [launching, ready, blocked, name, onClose, onStart]);

  const body = blocked ? (
    <div className="nf__empty">
      <div className="nf__empty-ic">{I.term}</div>
      <p>
        No agent CLI is installed.
        <br />
        Install one, log in from any terminal, then check again: <code>claude</code>, <code>codex</code> or <code>opencode</code>.
      </p>
      <button className="nf__btn" onClick={pickers.recheck} disabled={pickers.rechecking}>
        {pickers.rechecking ? "Checking…" : "Check again"}
      </button>
    </div>
  ) : (
    <>
      <div className={`nf__g2${showModel && gate ? " nf__g2--model" : ""}`}>
        <div>
          <div className="nf__fl">
            <span>Folder</span>
            <button className="nf__ghost" title="New folder" aria-label="New folder" onClick={onNew}>
              {I.fplus}
            </button>
          </div>
          <button className={`nf__dd nf__folder${folder ? "" : " nf__dd--ph"}`} onClick={onChoose} aria-label="Choose a folder">
            {I.folder}
            <span className="nf__grow">{folder ? config?.target || folder : "Choose a folder…"}</span>
          </button>
        </div>
        <div>
          <div className="nf__fl">
            <span>Orch</span>
          </div>
          {gate ? (
            <>
              <Menu
                className="nf__dd"
                label="orch"
                value={seatValue(gate.seats.orch)}
                options={seatMenuOptions(gate, gate.seats.orch, true)}
                onPick={(v) => {
                  const [harness, model] = parseSeatValue(v);
                  pickers.chooseHarness(ORCH, harness);
                  pickers.chooseModel(ORCH, model);
                }}
                before={I.agent}
                after={I.chev}
              />
            </>
          ) : (
            <div className="nf__dd nf__dd--ph">
              {I.agent}
              <span className="nf__grow">{pickers.loading ? "Checking your logins…" : "Unavailable"}</span>
            </div>
          )}
        </div>
        {folderError ? (
          <p className="nf__err">{folderError}</p>
        ) : folder ? (
          <p className="nf__under mono">
            <span className="nf__path">{`${shortPath(folder)} `}</span>
            {(config?.repo === "ready" ? [config.branch, config.head] : [])
              .filter(Boolean)
              .map((part, i) => (
                <span key={part} className="nf__fixed">
                  {i === 0 ? "· " : " · "}
                  {part}
                </span>
              ))}
          </p>
        ) : null}
        {showModel && gate && (
          <div className="nf__orch-more">
            {!orchListed && <OrchModel gate={gate} seat={gate.seats.orch} onModel={(m) => pickers.chooseModel(ORCH, m)} />}
            {orchHint && (
              <div className="nf__orch-hint">
                <SetupHintLine hint={orchHint} onScoreboard={onScoreboard} bare />
              </div>
            )}
          </div>
        )}
      </div>

      <div className="nf__blk">
        <div className="nf__fl">
          <span>
            Name <span className="nf__opt">[Optional]</span>
          </span>
        </div>
        <label className="nf__dd">
          {I.text}
          <input aria-label="Name" placeholder="Named from your first message" value={name} onChange={(e) => setName(e.target.value)} />
        </label>
      </div>

      {gate && (
        <div className="nf__blk">
          <div className="nf__fl">
            <span>Start with</span>
          </div>
          <div className="nf__row">
            <span className="nf__stepper">
              <button aria-label="one fewer worker" disabled={workers <= 1} onClick={() => pickers.setWorkerCount(workers - 1)}>
                −
              </button>
              <b>{workers}</b>
              <button aria-label="one more worker" onClick={() => pickers.setWorkerCount(workers + 1)}>
                +
              </button>
            </span>
            <span className="nf__small nf__on">{`worker${workers === 1 ? "" : "s"} on`}</span>
            <Menu
              className="nf__dd nf__dd--all"
              label="all workers"
              value={allValue}
              options={[
                ...(hasPicks ? [{ value: "auto", label: `orch picks · ${pickNames}` }] : []),
                ...(allValue === "mixed" ? [{ value: "mixed", label: `mixed · ${mixedNames}`, disabled: true }] : []),
                ...seatMenuOptions(gate, liveWorkers[0]),
              ]}
              onPick={(v) => {
                if (v === "auto") {
                  gate.seats.workers.forEach((seat, at) => {
                    const pick = pickers.picks[workerPane(at + 1)];
                    if (!seat || !pick) return;
                    pickers.chooseHarness(workerPane(at + 1), pick.harness);
                    pickers.chooseModel(workerPane(at + 1), pick.model ?? "");
                  });
                  return;
                }
                const [harness, model] = parseSeatValue(v);
                pickers.chooseWorkersHarness(harness);
                pickers.chooseWorkersModel(model);
              }}
              before={I.agent}
              after={I.chev}
            />
          </div>
        </div>
      )}

      {gate && (
        <button className={`nf__adv${open ? " nf__adv--open" : ""}`} aria-expanded={open} onClick={() => setOpen(!open)}>
          Advanced {I.chev}
        </button>
      )}
      {gate && open && (
        <div className="nf__more">
          <div className="nf__sect">
            <div className="nf__lbl">Seats</div>
            <ul className={`nf__seats${showModels ? " nf__seats--models" : ""}`}>
              {gate.seats.workers.map((seat, at) => {
                const slot = at + 1;
                if (!seat) return null;
                return (
                  <SeatRow
                    key={slot}
                    label={`worker-${slot}`}
                    gate={gate}
                    seat={seat}
                    sentinel={DEFAULT_YOUR_LOGIN}
                    onHarness={(h) => pickers.chooseHarness(workerPane(slot), h)}
                    onModel={(m) => pickers.chooseModel(workerPane(slot), m)}
                    showModel={showModels}
                    combined={!showModels}
                    showFacts={false}
                    aside={seatWhy(setups, seat, pickers.picks[workerPane(slot)])}
                  />
                );
              })}
            </ul>
            <div className="nf__links">
              <button className="nf__link" onClick={() => setShowModels(!showModels)}>
                {showModels ? "Pick from the list" : "Type a model name"}
              </button>
              {onOpenScoreboard && (
                <button className="nf__link" onClick={onOpenScoreboard}>
                  Scoreboard
                </button>
              )}
            </div>
          </div>
          <Network registries={registries} hosts={network.hosts} error={network.error} onChange={network.push} />
          <LimitFields limits={limits} onSave={onLimits} />
          <div className="nf__sect">
            <button className="nf__btn" onClick={pickers.recheck} disabled={pickers.rechecking}>
              {pickers.rechecking ? "Re-checking…" : "Re-check logins"}
            </button>
          </div>
        </div>
      )}

      {config && folder && !folderError && !launching && config.part && (
        <p className="nf__dirty">
          <code>{config.part}</code> is part of the {config.target} repository, so the fleet works on all of it.
        </p>
      )}

      {config && folder && !folderError && !launching && config.repo !== "ready" && (
        <p className="nf__dirty">
          {config.repo === "none"
            ? "This folder isn't a git repository yet. Starting creates one here and commits its files, so the fleet has a commit to start from."
            : "This repository has no commits yet. Starting commits its files, so the fleet has a commit to start from."}{" "}
          Files that look like secrets, such as <code>.env</code>, are left out.
        </p>
      )}

      {config && folder && !folderError && !launching && config.repo === "ready" && config.dirty > 0 && (
        <p className="nf__dirty">
          This folder has {config.dirty} uncommitted change{config.dirty === 1 ? "" : "s"}. The fleet starts from your last commit
          {config.head ? (
            <>
              {" "}
              <code>{config.head}</code>
            </>
          ) : null}
          ; your edits stay here.
        </p>
      )}

      {running !== null && (
        <p className="nf__aware">
          Starting stops the running fleet (orch + {running}). Its work stays in its branches.
        </p>
      )}
      {refusals.map((r) => (
        <p key={r.seat} className="nf__err">
          {r.seat}: {r.reason}
        </p>
      ))}
      {errors.map((e) => (
        <p key={e} className="nf__err">
          {e}
        </p>
      ))}
    </>
  );

  return (
    <div className="nf-scrim">
      <div className="nf" role="dialog" aria-modal="true" aria-labelledby="nf-title" ref={box}>
        <div className="nf__head">
          <h2 id="nf-title">New fleet</h2>
          <button className="nf__ghost nf__x" title="Close" aria-label="Close" onClick={onClose} disabled={launching}>
            {I.x}
          </button>
        </div>
        <div className="nf__body">
          <fieldset className="nf__fs" disabled={launching}>
            {body}
          </fieldset>
        </div>
        {!blocked && (
          <div className="nf__foot">
            <span className="nf__small">{footLine(workers || 1, running)}</span>
            <button className="nf__start" onClick={() => onStart(name)} disabled={!ready} aria-busy={launching}>
              {launching ? (
                "Starting…"
              ) : (
                <>
                  Start <span className="nf__kc">⌘ ↵</span>
                </>
              )}
            </button>
          </div>
        )}
      </div>
    </div>
  );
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

interface NewFleetProps {
  running?: number | null;
  onOpenScoreboard?: () => void;
  launching: boolean;
  launchError: string | null;
  onStart: (name: string) => void;
  onClose: () => void;
  onTargetChanged: () => void;
  onScoreboard?: (key: SetupKey) => void;
}

/// The dialog with its state: the next fleet's folder, seats, network and limits.
export function NewFleet({ running = null, onOpenScoreboard, launching, launchError, onStart, onClose, onTargetChanged, onScoreboard }: NewFleetProps) {
  const [config, setConfig] = useState<FleetConfig | null>(null);
  const [folderError, setFolderError] = useState<string | null>(null);
  const [limits, setLimits] = useState<Limits | null>(null);
  const [registries, setRegistries] = useState<number | null>(null);
  // The pre-fill and the remembered overrides are per folder (D-248).
  const pickers = useSeatPickers(config ? config.target_path : folderError ? null : undefined);
  const network = useHosts(config?.target_path);
  const setups = useGateSetups();

  const loadConfig = useCallback(() => {
    fetchNextConfig()
      .then((c) => {
        setConfig(c);
        setFolderError(null);
      })
      .catch((e) => setFolderError(String(e)));
  }, []);
  useEffect(loadConfig, [loadConfig]);
  useEffect(() => {
    void gateLimits().then(setLimits).catch(() => {});
    void workerHosts().then(setRegistries).catch(() => {});
  }, []);
  const saveLimits = (next: Limits) => {
    setLimits(next);
    void gateLimits(next).then(setLimits).catch(() => {});
  };

  const adopt = (pick: () => Promise<string | null>) => async () => {
    try {
      if (await pick()) {
        loadConfig();
        onTargetChanged();
      }
    } catch (e) {
      setFolderError(String(e));
    }
  };

  return (
    <NewFleetDialog
      config={config}
      gate={pickers.gate}
      pickers={pickers}
      setups={setups}
      network={network}
      limits={limits}
      onLimits={saveLimits}
      registries={registries}
      running={running}
      onOpenScoreboard={onOpenScoreboard}
      folderError={folderError}
      errors={[pickers.error, launchError].filter((e): e is string => !!e)}
      launching={launching}
      onChoose={adopt(pickTarget)}
      onNew={adopt(newTarget)}
      onStart={onStart}
      onClose={onClose}
      onScoreboard={onScoreboard}
    />
  );
}
