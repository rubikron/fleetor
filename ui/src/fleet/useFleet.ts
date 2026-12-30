// The single live-state hook: launch the embedded fleet, then stream every
// appended event into two lists.
//
// **Two lists, not one, and that is the point.** `feed` is a scrolling activity
// log and is bounded — dropping its oldest rows costs nothing. `messages` is the
// record of what the fleet actually said, and is not bounded by anything: this
// product's whole deliverable is that record, so silently discarding the oldest
// message once 300 events have gone by would be a hole in the thing being sold.
//
// The listener is attached at mount, **before** any launch. A Tauri `emit` with
// no listener is a drop, and a launch's own first act is to append notices about
// the target — so subscribing afterwards loses exactly the events that explain
// where the fleet is working.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  fetchConfig,
  fetchTasks,
  launchFleet,
  onFleetEvent,
  onFleetLaunching,
  onTaskEvent,
  type LaunchFailure,
  type LaunchSource,
  currentFleet,
} from "./api";
import { stopListening } from "./listeners";
import { reattachFleet } from "./reattach";
import {
  isCommand,
  isMessage,
  isTask,
  type ChainEvent,
  type CommandEvent,
  type FleetConfig,
  type FleetEvent,
  type MessageEvent,
  type PaneId,
  type PaneIdentityMap,
  type TaskEvent,
} from "./types";

/// The task store on screen: the live fleet's (`live`), or the gate target's
/// shown read-only when no fleet runs.
export interface TaskStoreInfo {
  live: boolean;
  target: string;
  run: string | null;
  lineage: string | null;
}

/// A task entry for the Activity feed. Run-log events carry no timestamp, so
/// it is placed by arrival: `after` is the last run-log `seq` seen before it.
export interface TaskFeedEntry {
  event: ChainEvent;
  after: number;
}

/// Add entries to a list kept oldest first, once each by `seq`.
function mergeChain(have: ChainEvent[], incoming: ChainEvent[]): ChainEvent[] {
  const seen = new Set(have.map((e) => e.seq));
  const fresh = incoming.filter((e) => !seen.has(e.seq));
  if (fresh.length === 0) return have;
  return [...have, ...fresh].sort((a, b) => a.seq - b.seq);
}

export interface FleetView {
  ready: boolean;
  /// The fleet listeners are attached, so a launch's events will be heard.
  listening: boolean;
  error: string | null;
  feed: FleetEvent[];
  messages: MessageEvent[];
  commands: CommandEvent[];
  /// Legacy run-log task events; only a reopened pre-D-100 run has any.
  tasks: TaskEvent[];
  /// Seat, order, ask and handoff events, unbounded: the Fleet view replays them (D-499).
  marks: FleetEvent[];
  /// Every chain entry in the task store being shown, oldest first.
  chain: ChainEvent[];
  /// Whose store that is and whether it can be written; `null` until read.
  taskStore: TaskStoreInfo | null;
  /// This lineage's task entries, for the Activity feed.
  taskFeed: TaskFeedEntry[];
  config: FleetConfig | null;
  /// What each pane was placed as, folded out of the spawn events (#50).
  ///
  /// **A fold rather than a query**, for the reason there is no query to make: the
  /// roster is harness-free and stays that way (M25), so the spawn event is the
  /// only per-pane channel carrying a harness — which is exactly what C56 said a
  /// badge would need and expected to cost a new command. It did not: the event was
  /// already on the wire and already rendered in the feed.
  panes: PaneIdentityMap;
  refreshConfig: () => void;
  /// Bring a fleet up (D-099). Feed, messages, pane identities and tasks reset
  /// when the backend says the verdict passed, and `onVerdictPassed` runs with
  /// them — so a refused launch resets nothing. Rejects with the backend's
  /// `LaunchFailure`. Resolves with the seats this fleet left `off` (D-222).
  launch: (source: LaunchSource, onVerdictPassed: () => void) => Promise<{ off: PaneId[]; seats: PaneId[] }>;
  /// After a webview reload: the running fleet's seats, its log replayed; null when none runs.
  reattach: () => Promise<{ off: PaneId[]; seats: PaneId[] } | null>;
  /// Workers orch added mid-run, in arrival order (D-247).
  added: PaneId[];
  /// Seats suspended now (D-335): their tab stays, nothing spawns them.
  suspended: PaneId[];
  /// Who suspended each seat and why; `at` only when the event arrived live.
  suspensions: Partial<Record<PaneId, Suspension>>;
  /// Seats let back up this run; each acts on its next message (D-110).
  resumed: PaneId[];
  /// Workers moved in this run (D-508): what each last ran, when, and how many times.
  moves: Partial<Record<PaneId, Move>>;
}

export interface Move {
  /// `harness/model`, as it was.
  from: string;
  at?: number;
  count: number;
}

export interface Suspension {
  by: PaneId;
  reason: string;
  at?: number;
}

function asFailure(e: unknown): LaunchFailure {
  if (e && typeof e === "object" && "reason" in e) return e as LaunchFailure;
  return { reason: String(e), torn_down: false };
}

const MAX_FEED = 300;
const isMark = (e: FleetEvent) => e.type.startsWith("seat-") || e.type.startsWith("ask-") || e.type === "handoff" || (e.type as string).startsWith("order-");

export function useFleet(): FleetView {
  const [ready, setReady] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [feed, setFeed] = useState<FleetEvent[]>([]);
  const [messages, setMessages] = useState<MessageEvent[]>([]);
  const [commands, setCommands] = useState<CommandEvent[]>([]);
  const [tasks, setTasks] = useState<TaskEvent[]>([]);
  const [marks, setMarks] = useState<FleetEvent[]>([]);
  const [config, setConfig] = useState<FleetConfig | null>(null);
  const [panes, setPanes] = useState<PaneIdentityMap>({});
  const [added, setAdded] = useState<PaneId[]>([]);
  const [suspended, setSuspended] = useState<PaneId[]>([]);
  const [suspensions, setSuspensions] = useState<Partial<Record<PaneId, Suspension>>>({});
  const [resumed, setResumed] = useState<PaneId[]>([]);
  const [moves, setMoves] = useState<Partial<Record<PaneId, Move>>>({});
  const [configNonce, setConfigNonce] = useState(0);
  const listenerReady = useRef(false);
  const [listening, setListening] = useState(false);
  // The reset a launch in flight is owed, taken exactly once.
  const owedReset = useRef<(() => void) | null>(null);

  const [chain, setChain] = useState<ChainEvent[]>([]);
  const [taskStore, setTaskStore] = useState<TaskStoreInfo | null>(null);
  // Bumped whenever the store on screen changes, so a read of the old one is dropped.
  const taskStoreGen = useRef(0);
  // The last run-log seq seen, and the one each task entry arrived after.
  const lastRunSeq = useRef(0);
  const arrivedAfter = useRef(new Map<number, number>());
  // The log a reattach replayed; live events at or below it are already shown.
  const replayedTo = useRef(0);
  // The log's last seq when this fleet came up: anything after it happened while we watched.
  const bootSeq = useRef(Number.POSITIVE_INFINITY);

  // Task state on a launch (D-099, Coordination A): clear, then the new fleet's
  // store arrives on `fleet://task` and through `loadTasks`.
  const resetTasks = useCallback(() => {
    taskStoreGen.current += 1;
    lastRunSeq.current = 0;
    arrivedAfter.current.clear();
    setTasks([]);
    setChain([]);
  }, []);

  const loadTasks = useCallback(async () => {
    const gen = taskStoreGen.current;
    try {
      const snapshot = await fetchTasks();
      if (gen !== taskStoreGen.current) return;
      setTaskStore({
        live: snapshot.live,
        target: snapshot.target,
        run: snapshot.run ?? null,
        lineage: snapshot.lineage ?? null,
      });
      setChain((have) => mergeChain(have, snapshot.events));
    } catch {
      /* the Tasks view renders empty */
    }
  }, []);

  // Drop the run being left. Fired by the backend's "verdict passed" event; the
  // launch's own settle calls it too, so it happens once whichever lands first.
  const reset = useCallback(() => {
    const onVerdictPassed = owedReset.current;
    if (!onVerdictPassed) return;
    owedReset.current = null;
    replayedTo.current = 0;
    setReady(false);
    setFeed([]);
    setMessages([]);
    setCommands([]);
    setMarks([]);
    setPanes({});
    setAdded([]);
    setSuspended([]);
    setSuspensions({});
    setMoves({});
    setResumed([]);
    resetTasks();
    onVerdictPassed();
  }, [resetTasks]);

  const launch = useCallback(
    async (source: LaunchSource, onVerdictPassed: () => void) => {
      owedReset.current = onVerdictPassed;
      try {
        bootSeq.current = Number.POSITIVE_INFINITY;
        const snap = await launchFleet(source);
        bootSeq.current = snap.latest_seq;
        reset();
        setSuspended(snap.suspended ?? []);
        setReady(true);
        return { off: snap.off, seats: snap.seats ?? [] };
      } catch (e) {
        const failure = asFailure(e);
        if (failure.torn_down) {
          reset();
          resetTasks();
        }
        // Refused at the verdict: the fleet that was running still is.
        owedReset.current = null;
        throw failure;
      } finally {
        setConfigNonce((n) => n + 1);
      }
    },
    [reset, resetTasks],
  );

  const take = useCallback((event: FleetEvent) => {
    lastRunSeq.current = Math.max(lastRunSeq.current, event.seq);
    // Plan usage changes with every turn and has its own readout.
    if (event.type !== "plan-usage") setFeed((f) => [event, ...f].slice(0, MAX_FEED));
    if (isMessage(event)) setMessages((m) => [event, ...m]);
    if (isMark(event)) setMarks((m) => [...m, event]);
    if (isCommand(event)) setCommands((c) => [event, ...c]);
    if (isTask(event)) setTasks((t) => [event, ...t]);
    // Only a spawn carries a harness; every other transition leaves the
    // pane's identity exactly as it was rather than clearing it, so a pane
    // that has died still says what it ran.
    if (event.type === "seat-added") setAdded((a) => (a.includes(event.pane) ? a : [...a, event.pane]));
    if (event.type === "seat-suspended") {
      const live = event.seq > bootSeq.current;
      setSuspended((s) => (s.includes(event.pane) ? s : [...s, event.pane]));
      setSuspensions((m) => ({ ...m, [event.pane]: { by: event.by, reason: event.reason, at: live ? Date.now() : undefined } }));
      setResumed((r) => r.filter((p) => p !== event.pane));
    }
    if (event.type === "seat-resumed") {
      setSuspended((s) => s.filter((p) => p !== event.pane));
      setSuspensions(({ [event.pane]: _gone, ...rest }) => rest);
      setResumed((r) => (r.includes(event.pane) ? r : [...r, event.pane]));
    }
    if (event.type === "seat-moved") {
      const at = event.seq > bootSeq.current ? Date.now() : undefined;
      setMoves((m) => ({ ...m, [event.pane]: { from: event.from, at, count: (m[event.pane]?.count ?? 0) + 1 } }));
    }
    if (event.type === "pane-state" && event.harness) {
      const { pane, harness, mark, model } = event;
      setPanes((p) => ({ ...p, [pane]: { harness, mark, model } }));
    }
  }, []);

  // A webview reload mid-run: the live fleet's seats, and its log replayed
  // through the listener's own path (D-454).
  const reattach = useCallback(async () => {
    const live = await reattachFleet(async () => {
      const current = await currentFleet();
      if (current) bootSeq.current = current.latest_seq;
      return current;
    }, take);
    if (!live) return null;
    replayedTo.current = live.replayedTo;
    setReady(true);
    setConfigNonce((n) => n + 1);
    return { off: live.off, seats: live.seats };
  }, [take]);

  // Attach the event listener on mount — before any launch, so events emitted
  // during one are captured.
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    let unlistenLaunching: (() => void) | undefined;
    let unlistenTasks: (() => void) | undefined;

    (async () => {
      try {
        unlisten = await onFleetEvent((event) => {
          if (event.seq <= replayedTo.current) return;
          take(event);
        });
        unlistenLaunching = await onFleetLaunching(reset);
        unlistenTasks = await onTaskEvent((event) => {
          if (!arrivedAfter.current.has(event.seq)) {
            arrivedAfter.current.set(event.seq, lastRunSeq.current);
          }
          setChain((have) => mergeChain(have, [event]));
        });
        if (cancelled) {
          stopListening(unlisten, "fleet events");
          stopListening(unlistenLaunching, "fleet launching");
          stopListening(unlistenTasks, "task events");
          return;
        }
        listenerReady.current = true;
        setListening(true);
      } catch (e) {
        if (!cancelled) setError(String(e));
      }
    })();

    return () => {
      cancelled = true;
      stopListening(unlisten, "fleet events");
      stopListening(unlistenLaunching, "fleet launching");
      stopListening(unlistenTasks, "task events");
    };
  }, [reset, take]);

  // The store on screen: the live fleet's once one is up, otherwise the gate
  // target's, re-read whenever the gate's target may have moved.
  useEffect(() => {
    if (!ready) {
      taskStoreGen.current += 1;
      setChain([]);
    }
    void loadTasks();
  }, [ready, configNonce, loadTasks]);

  // Config works before a launch (fleet_config reads config.json directly
  // when no fleet is up), so the start gate can show what
  // a click will launch.
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const cfg = await fetchConfig();
        if (!cancelled) setConfig(cfg);
      } catch {
        /* the gate and top bar render placeholders */
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [ready, configNonce]);

  // The Activity feed shows this lineage's entries only: this run and the runs
  // it was reopened from, not every session the target has had.
  const lineage = taskStore?.live ? taskStore.lineage : null;
  const taskFeed = useMemo(
    () =>
      chain
        .filter((event) => lineage !== null && event.lineage === lineage)
        .map((event) => ({ event, after: arrivedAfter.current.get(event.seq) ?? 0 })),
    [chain, lineage],
  );

  return {
    ready,
    listening,
    error,
    feed,
    messages,
    commands,
    tasks,
    marks,
    chain,
    taskStore,
    taskFeed,
    config,
    panes,
    refreshConfig: () => setConfigNonce((n) => n + 1),
    launch,
    reattach,
    added,
    suspended,
    suspensions,
    resumed,
    moves,
  };
}
