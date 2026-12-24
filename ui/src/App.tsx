// The shell (D-381): title bar, the rail, and a canvas that is Home before a
// fleet and orch plus the right-panel slot while one runs. Drill-ins and the
// rail's views open as sheets over the canvas. Terminals live in the PaneHost
// and are never torn down (L7).
//
// The spend gate is an overlay on the whole workspace, not a card inside the
// orchestrator pane: the screen whose job is stating cost covers what it gates.

import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { TopBar } from "./components/TopBar";
import { Sidebar, type View } from "./components/Sidebar";
import { IntegrationView } from "./components/IntegrationView";
import { TaskBoard } from "./components/TaskBoard";
import { SettingsPanel } from "./components/SettingsPanel";
import { Homepage } from "./components/Homepage";
import { ReturningHome } from "./components/ReturningHome";
import { continueRun } from "./fleet/continueRun";
import { useLastRunCard } from "./fleet/useLastRunCard";
import { RunHistory } from "./components/RunHistory";
import { RunReview } from "./components/RunReview";
import { RunShareCard } from "./receipt/RunShareCard";
import { Scoreboard } from "./components/Scoreboard";
import { useScoreboard } from "./fleet/useScoreboard";
import { FeedView } from "./components/FeedView";
import { useFleet } from "./fleet/useFleet";
import { bootFleet } from "./fleet/reattach";
import { useRuns } from "./fleet/useRuns";
import { useContextGauge } from "./fleet/useContextGauge";
import { useAttention } from "./fleet/useAttention";
import { useZoom } from "./ui/useZoom";
import { useSidebarCollapse } from "./ui/useSidebarCollapse";
import { usePaneJump } from "./ui/usePaneJump";
import { useWindowState } from "./ui/useWindowState";
import { useTheme } from "./ui/useTheme";
import { FleetPanes } from "./shell/FleetPanes";
import { Canvas, Panel, SeatSheet, StopConfirm, type PaneModes } from "./shell/Canvas";
import type { PaneMode } from "./shell/ChatView";
import { NeedsYouStrip, SeatRows, type NeedsYouActions } from "./shell/Overview";
import { ActivityLanes, GoalTiles, goalTiles, tileState, useActivity } from "./shell/Pictures";
import { StatusBar, usePlanUsage } from "./shell/StatusBar";
import { OrderPanel } from "./order/OrderPanel";
import { useOrder } from "./order/useOrder";
import { useNow } from "./components/TaskBoard";
import { currentTask, ownedBy } from "./components/MissionControl";
import { planItems, useNeedsYou, type NeedsYouItem } from "./fleet/needsYou";
import { setDraft } from "./fleet/composerDraft";
import { replayBoard } from "./fleet/board";
import { useStageGit } from "./fleet/stages";
import { Sheet, SheetsProvider, useEscapeToPop, useSheetStack, type SheetEntry, type SheetView } from "./shell/sheets";
import {
  killPane,
  resolveNeedsYou,
  sendAsOperator,
  setTerminalColors,
  stopFleet,
  takePendingLaunch,
  taskOp,
  type LaunchFailure,
  type LaunchSource,
} from "./fleet/api";
import { warmTheme, warmThemeLight } from "./theme";
import { ORCH, type PaneId, type PaneStatus } from "./fleet/types";
import { liveSeats } from "./fleet/seats";

/// The operator's task changes go through the hub, like the composer's messages.
const TASK_OPS = { run: taskOp, message: sendAsOperator };

const SHEET_TITLE: Record<SheetView, string> = {
  feed: "Feed",
  tasks: "Tasks",
  integration: "Integration",
  history: "All runs",
  scoreboard: "Scoreboard",
  settings: "Settings",
};

const entryLabel = (entry: SheetEntry): string =>
  entry.kind === "view" ? SHEET_TITLE[entry.view] : entry.kind === "seat" ? entry.pane : entry.kind === "review" ? "Review" : "Share card";

export function App() {
  // The canvas. Always Home at launch: no fleet is running yet.
  const [view, setView] = useState<View>("home");
  // New goal opens S4's start screen; Home from the rail, or a launch, comes back to the card.
  const [startingNew, setStartingNew] = useState(false);
  const sheets = useSheetStack();
  useEscapeToPop(sheets);
  const top = sheets.stack[sheets.stack.length - 1];
  const sheetView = top?.kind === "view" ? top.view : null;

  const [started, setStarted] = useState(false);
  const [stopped, setStopped] = useState(false);
  const [off, setOff] = useState<Set<PaneId>>(() => new Set());
  // The launch's placed seats (orch first); seats orch adds arrive as events (D-247).
  const [bootSeats, setBootSeats] = useState<PaneId[]>([]);
  // Bumped on every launch: the panes key off it, because `TerminalPane` spawns
  // from a mount effect and the old buffers belong to the run being left.
  const [generation, setGeneration] = useState(0);
  const [launching, setLaunching] = useState(false);
  const [launchError, setLaunchError] = useState<string | null>(null);
  const inFlight = useRef(false);
  const [statuses, setStatuses] = useState<Record<PaneId, PaneStatus>>({});
  const [selectedPane, setSelectedPane] = useState<PaneId>(ORCH);
  const [unreadPanes, setUnreadPanes] = useState<Set<PaneId>>(() => new Set());
  // Chat is each pane's default view; Terminal is one click away (D-383).
  const [paneModes, setPaneModes] = useState<Record<PaneId, PaneMode>>({});
  const fleet = useFleet();
  // The live workers: one list that every pane, row and lane follows (D-247).
  const seats = useMemo(() => liveSeats(bootSeats, fleet.added, off), [bootSeats, fleet.added, off]);
  const roster = useMemo(() => [ORCH, ...seats], [seats]);
  const runs = useRuns();
  const refreshRuns = runs.refresh;
  useEffect(() => {
    if (sheetView === "history" || sheetView === "scoreboard") refreshRuns();
  }, [sheetView, refreshRuns]);
  const scoreboard = useScoreboard(sheetView === "scoreboard");
  const [taskRequest, setTaskRequest] = useState<{ number: number; nonce: number } | null>(null);
  const pushSheet = sheets.push;
  const openTask = useCallback(
    (number: number) => {
      setTaskRequest({ number, nonce: Date.now() });
      pushSheet({ kind: "view", view: "tasks" });
    },
    [pushSheet],
  );
  const gauges = useContextGauge(fleet.ready && started);
  const attention = useAttention(fleet.ready && started);
  const zoom = useZoom();
  const sidebar = useSidebarCollapse();
  const themeControls = useTheme();
  useWindowState();

  // What a pane is told when it asks its terminal for its colours (D-097).
  useEffect(() => {
    const { foreground, background } = themeControls.theme === "light" ? warmThemeLight : warmTheme;
    if (foreground && background) void setTerminalColors(foreground, background).catch(() => {});
  }, [themeControls.theme]);

  const paneFocusRegistry = useRef<Partial<Record<PaneId, () => void>>>({});
  const registerPaneFocus = useCallback((pane: PaneId, focus: () => void) => {
    paneFocusRegistry.current[pane] = focus;
  }, []);

  const selectPane = useCallback((pane: PaneId) => {
    setSelectedPane(pane);
    setUnreadPanes((prev) => {
      if (!prev.has(pane)) return prev;
      const next = new Set(prev);
      next.delete(pane);
      return next;
    });
  }, []);

  // A pane's output marks it unread unless it is the one on screen; orch always is.
  const onStatus = useCallback(
    (pane: PaneId, status: PaneStatus) => {
      setStatuses((prev) => (prev[pane] === status ? prev : { ...prev, [pane]: status }));
      if (pane === selectedPane || pane === ORCH) return;
      setUnreadPanes((prev) => (prev.has(pane) ? prev : new Set(prev).add(pane)));
    },
    [selectedPane],
  );

  const openSheet = sheets.open;
  const closeSheets = sheets.close;
  const openSeat = useCallback(
    (pane: PaneId) => {
      selectPane(pane);
      if (pane === ORCH) closeSheets();
      else openSheet({ kind: "seat", pane });
    },
    [selectPane, openSheet, closeSheets],
  );

  // Cmd+1..5: orch's column, or that worker's sheet, with keyboard focus in its terminal.
  const jumpToPane = useCallback(
    (pane: PaneId) => {
      setView("fleet");
      openSeat(pane);
      setPaneModes((m) => ({ ...m, [pane]: "terminal" }));
      window.setTimeout(() => paneFocusRegistry.current[pane]?.(), 0);
    },
    [openSeat],
  );
  usePaneJump(jumpToPane, roster);

  const onRail = useCallback(
    (next: View) => {
      if (next === "home" || next === "fleet") {
        if (next === "home") setStartingNew(false);
        setView(next);
        closeSheets();
      } else {
        openSheet({ kind: "view", view: next });
      }
    },
    [openSheet, closeSheets],
  );

  // The rail is an icon strip while a fleet runs and full on Home (D-302); ⌘B still toggles.
  const setRail = sidebar.set;
  useEffect(() => {
    setRail(view === "fleet");
  }, [view, setRail]);

  // A pane that moved between slots refits on the next resize (L8).
  useEffect(() => {
    const id = window.setTimeout(() => window.dispatchEvent(new Event("resize")), 0);
    return () => window.clearTimeout(id);
  }, [view, top, sidebar.collapsed]);

  // The one way a fleet comes up, fresh or reopened (D-099). The panes remount and
  // the resets wait for the backend's "verdict passed", so a refused launch changes
  // nothing but the view.
  const launchFleet = fleet.launch;
  const launch = useCallback(
    async (source: LaunchSource) => {
      if (inFlight.current) return false;
      inFlight.current = true;
      setLaunching(true);
      setLaunchError(null);
      setView("fleet");
      closeSheets();
      try {
        const placed = await launchFleet(source, () => {
          setStarted(false);
          setStopped(false);
          setGeneration((g) => g + 1);
          setStatuses({ [ORCH]: "idle" });
          setUnreadPanes(new Set());
        });
        setOff(new Set(placed.off));
        setBootSeats(placed.seats);
        setStarted(true);
        setStartingNew(false);
        return true;
      } catch (e) {
        setLaunchError((e as LaunchFailure).reason);
        setView("home");
        return false;
      } finally {
        inFlight.current = false;
        setLaunching(false);
        refreshRuns();
      }
    },
    [launchFleet, refreshRuns, closeSheets],
  );

  // Every way back into a past run is Continue: reopen, then an unsent draft for orch (D-440, D-445).
  const continueLineage = useCallback(
    (id: string) => void continueRun(id, { open: (i) => launch({ kind: "reopen", id: i }), setDraft }),
    [launch],
  );
  const lastCard = useLastRunCard(runs.runs);
  const returning = !startingNew && lastCard !== null;

  // Once the listeners are up: a fleet that is already running is reattached
  // (a webview reload, D-454); otherwise `--launch <spec>` runs the Start
  // button's own launch (D-221).
  const reattach = fleet.reattach;
  const booted = useRef(false);
  useEffect(() => {
    if (!fleet.listening || booted.current) return;
    booted.current = true;
    void bootFleet({
      reattach,
      attached: (live) => {
        setOff(new Set(live.off));
        setBootSeats(live.seats);
        setStarted(true);
        setView("fleet");
      },
      pending: takePendingLaunch,
      launch: (source) => void launch(source),
    });
  }, [fleet.listening, launch, reattach]);

  const restart = useCallback((pane: PaneId) => {
    // Kill only: the pane's own spawn effect brings it back with a fitted size.
    void killPane(pane).catch(() => {});
    setStatuses((prev) => ({ ...prev, [pane]: "dead" }));
  }, []);

  const [stopAsk, setStopAsk] = useState(false);
  const [stopping, setStopping] = useState(false);
  // Stop and review opens the review once the stopped run is archived (D-405).
  const [reviewAfter, setReviewAfter] = useState<string | null | undefined>(undefined);
  const stop = useCallback(async () => {
    setStopping(true);
    try {
      setReviewAfter(runs.runs.find((r) => r.state === "archived")?.id ?? null);
      await stopFleet();
      setStopped(true);
      setStarted(false);
      closeSheets();
      refreshRuns();
    } finally {
      setStopping(false);
      setStopAsk(false);
    }
  }, [closeSheets, refreshRuns, runs.runs]);
  useEffect(() => {
    if (!stopAsk) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setStopAsk(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [stopAsk]);

  const board = useMemo(() => replayBoard(fleet.chain), [fleet.chain]);
  const git = useStageGit(board, undefined, started && view === "fleet");
  const usage = usePlanUsage(started);
  const plans = useMemo(() => planItems(usage, fleet.panes, seats), [usage, fleet.panes, seats]);
  const needs = useNeedsYou(fleet.ready && started, attention.map, fleet.messages, plans);
  const [needsError, setNeedsError] = useState<string | null>(null);
  const activity = useActivity(started && view === "fleet");
  const now = useNow();
  const modes: PaneModes = {
    mode: (pane) => paneModes[pane] ?? "chat",
    setMode: (pane, mode) => setPaneModes((m) => ({ ...m, [pane]: mode })),
    permission: (pane) => (attention.map[pane]?.state === "permission" ? (attention.map[pane]?.text ?? "") : undefined),
    now,
  };
  const taskRecords = useMemo(
    () => board.filter((r) => r.block.kind === "task" && r.status !== "dropped" && r.status !== "removed"),
    [board],
  );
  const acceptedCount = taskRecords.filter((r) => tileState(r, git) === "accepted").length;
  const hotSeats = useMemo(() => new Set(needs.flatMap((i) => (i.seat ? [i.seat] : []))), [needs]);
  const focusComposer = (pane: PaneId) =>
    window.setTimeout(() => {
      const scope = pane === ORCH ? ".orch-column" : ".sheet";
      document.querySelector<HTMLInputElement>(`${scope} .composer__input`)?.focus();
    }, 0);
  const act: NeedsYouActions = {
    onOpenSeat: openSeat,
    onRestart: restart,
    onReply: (pane) => {
      openSeat(pane);
      focusComposer(pane);
    },
    onOpenTask: openTask,
    onResolve: (item: NeedsYouItem, choice: string) => {
      setNeedsError(null);
      resolveNeedsYou(item.key, choice)
        .then(() => {
          const draft = item.choices.find((c) => c.id === choice)?.draft;
          if (draft) {
            setDraft(draft, ORCH);
            focusComposer(ORCH);
          }
        })
        .catch((e) => setNeedsError(String(e)));
    },
  };
  const cards = {
    statuses,
    off,
    panes: fleet.panes,
    gauges,
    attention: attention.map,
    attentionFailed: attention.failed,
    chain: fleet.chain,
    taskStore: fleet.taskStore,
    selected: selectedPane,
    unreadPanes,
  };

  const orderState = useOrder(stop);
  const order = orderState.order;
  // The right panel is the order until it is approved, then the overview; a pending amendment brings it back (D-350).
  const showOrder =
    started && order !== null && (order.status !== "approved" || order.amendments.some((a) => a.status === "pending"));
  const lastArchived = runs.runs.find((r) => r.state === "archived");
  useEffect(() => {
    if (reviewAfter === undefined || !stopped || !lastArchived || lastArchived.id === reviewAfter) return;
    setReviewAfter(undefined);
    openSheet({ kind: "review", run: lastArchived.id, label: lastArchived.label });
  }, [reviewAfter, stopped, lastArchived, openSheet]);
  const panel = stopped ? (
    <Panel title="Run stopped">
      <p className="panel__note">Every pane was stopped and the run is archived.</p>
      {lastArchived && (
        <button className="rv-btn" onClick={() => openSheet({ kind: "review", run: lastArchived.id, label: lastArchived.label })}>
          Read the review
        </button>
      )}

    </Panel>
  ) : showOrder && order ? (
    <OrderPanel
      order={order}
      seatCount={1 + seats.length}
      busy={orderState.busy}
      error={orderState.error}
      onApprove={orderState.approve}
      onShelve={orderState.shelve}
      onEditIntent={orderState.editIntent}
      onAccept={orderState.accept}
      onReject={orderState.reject}
    />
  ) : (
    <div className="panel overview">
      <NeedsYouStrip
        items={needs}
        act={act}
        actions={
          started && !stopAsk && (
            <button type="button" className="btn" onClick={() => setStopAsk(true)}>
              Stop fleet
            </button>
          )
        }
        notice={
          stopAsk && (
            <StopConfirm
              stopping={stopping}
              openBlocks={goalTiles(board, git, order).tiles.filter((t) => t.state !== "accepted").length}
              onConfirm={() => void stop()}
              onCancel={() => setStopAsk(false)}
            />
          )
        }
      />
      {needsError && <p className="needs__error">{needsError}</p>}
      <ActivityLanes activity={activity} seats={seats} now={now} />
      <GoalTiles board={board} git={git} hotSeats={hotSeats} onOpenTask={openTask} order={order} />
      <SeatRows
        seats={seats}
        panes={fleet.panes}
        statuses={statuses}
        attention={attention.map}
        board={board}
        lineage={fleet.taskStore?.lineage}
        git={git}
        messages={fleet.messages}
        onOpenSeat={openSeat}
        onOpenTask={openTask}
      />
    </div>
  );

  const renderView = (v: SheetView): ReactNode => {
    switch (v) {
      case "feed":
        return (
          <FeedView messages={fleet.messages} commands={fleet.commands} feed={fleet.feed} taskFeed={fleet.taskFeed} roster={roster} />
        );
      case "tasks":
        return (
          <TaskBoard chain={fleet.chain} store={fleet.taskStore} ops={TASK_OPS} panes={fleet.panes} openRequest={taskRequest} active />
        );
      case "integration":
        return <IntegrationView active chain={fleet.chain} store={fleet.taskStore} panes={fleet.panes} />;
      case "history":
        return (
          <RunHistory
            runs={runs}
            launching={launching}
            onOpen={continueLineage}
            onShowFleet={() => onRail("fleet")}
            onReview={(run) => pushSheet({ kind: "review", run: run.id, label: run.label })}
          />
        );
      case "scoreboard":
        return <Scoreboard state={scoreboard} onOpenTask={openTask} />;
      case "settings":
        return <SettingsPanel theme={themeControls.theme} onToggleTheme={themeControls.toggle} />;
    }
  };

  const below = sheets.stack[sheets.stack.length - 2];
  const backLabel = below ? entryLabel(below) : view === "home" ? "Home" : "Overview";
  const sheet: ReactNode =
    top === undefined ? null : top.kind === "seat" ? (
      <SeatSheet
        pane={top.pane}
        identity={fleet.panes[top.pane]}
        task={(() => {
          const held = currentTask(ownedBy(board, top.pane, fleet.taskStore?.lineage));
          return held ? `#${held.number} ${held.block.outcome}` : undefined;
        })()}
        off={off.has(top.pane)}
        backLabel={backLabel}
        onBack={sheets.pop}
        modes={modes}
      />
    ) : top.kind === "review" ? (
      <RunReview
        run={top.run}
        label={top.label}
        backLabel={backLabel}
        onBack={sheets.pop}
        headActions={
          <button type="button" className="btn" onClick={() => pushSheet({ ...top, kind: "share" })}>
            Share card
          </button>
        }
      />
    ) : top.kind === "share" ? (
      <Sheet width="wide" title="Share card" meta={top.label} backLabel={backLabel} onBack={sheets.pop}>
        <RunShareCard run={top.run} />
      </Sheet>
    ) : (
      <Sheet width="wide" title={SHEET_TITLE[top.view]} backLabel={backLabel} onBack={sheets.pop}>
        {renderView(top.view)}
      </Sheet>
    );

  return (
    <SheetsProvider value={sheets}>
      <div className="app">
        <TopBar
          config={fleet.config}
          runStartedMs={started ? runs.runs.find((r) => r.state === "running")?.started_ms : undefined}
          error={fleet.error}
          zoom={zoom.zoom}
        />
        <div className="body">
          <Sidebar
            view={sheetView ?? view}
            onSelect={onRail}
            messageCount={fleet.messages.length}
            attention={attention.map}
            needs={{
              count: needs.length,
              title: `${needs.length} waiting on you: ${needs.map((i) => (i.seat ? `${i.seat} ${i.kind}` : i.kind)).join(", ")}`,
            }}
            collapsed={sidebar.collapsed}
            onToggleCollapse={sidebar.toggle}
            project={fleet.config?.target}
            runs={runs.runs}
            onOpenRun={continueLineage}
          />
          <main className="workspace">
            <div className={`stage-view ${view === "fleet" ? "" : "is-hidden"}`}>
              <Canvas panel={panel} modes={modes} orch={fleet.panes[ORCH]} />
            </div>
            <div className={`stage-view ${view === "home" ? "" : "is-hidden"}`}>
              {returning ? (
                <ReturningHome
                  runs={runs}
                  card={lastCard}
                  launching={launching}
                  error={launchError}
                  onContinue={continueLineage}
                  onNewGoal={() => setStartingNew(true)}
                  onShowFleet={() => onRail("fleet")}
                  onReview={(id) => pushSheet({ kind: "review", run: id, label: lastCard?.label || id })}
                />
              ) : (
                <Homepage
                  runs={runs}
                  launching={launching}
                  launchError={launchError}
                  onStart={() => void launch({ kind: "fresh" })}
                  onOpen={continueLineage}
                  onShowFleet={() => onRail("fleet")}
                  onTargetChanged={fleet.refreshConfig}
                  onScoreboard={(key) => {
                    scoreboard.setFocus?.(key);
                    openSheet({ kind: "view", view: "scoreboard" });
                  }}
                  fleet={started ? { ...cards, onOpen: jumpToPane } : null}
                />
              )}
            </div>
            {sheet}
            {/* The one place panes are allowed to unmount (building.md §7.5's
                exception): every launch remounts them. */}
            <FleetPanes
              key={`fleet-${generation}`}
              started={started}
              seats={seats}
              suspended={fleet.suspended}
              statuses={statuses}
              panes={fleet.panes}
              fontSize={zoom.terminalFontSize}
              theme={themeControls.theme}
              onStatus={onStatus}
              onRestart={restart}
              onRegisterFocus={registerPaneFocus}
              gauges={gauges}
              attention={attention.map}
            />
          </main>
        </div>
        {started && (
          <StatusBar
            usage={usage}
            workers={seats.length}
            accepted={acceptedCount}
            tasks={taskRecords.length}
            startedMs={runs.runs.find((r) => r.state === "running")?.started_ms}
            now={now}
          />
        )}
      </div>
    </SheetsProvider>
  );
}
