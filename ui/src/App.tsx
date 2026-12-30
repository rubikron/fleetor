// The shell (D-307): the frame's three columns. The centre is Home before a
// fleet and the seats as tabs while one runs, each its terminal (D-484); drill-ins and
// the rail's views open as document tabs after them. The right panel's tabs and its bottom strip
// hold everything else. Terminals live in the PaneHost and are never torn down (L7).
//
// The spend gate is an overlay on the whole workspace, not a card inside the
// orchestrator pane: the screen whose job is stating cost covers what it gates.

import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ErrorBanner } from "./components/TopBar";
import { Sidebar, type View } from "./components/Sidebar";
import { IntegrationView } from "./components/IntegrationView";
import { LandingPanel } from "./components/LandingPanel";
import { LaunchStepList, useLaunchStep } from "./components/LaunchSteps";
import { useRunReview } from "./fleet/useRunReview";
import { TaskBoard } from "./components/TaskBoard";
import { SettingsPanel } from "./components/SettingsPanel";
import { Handover } from "./components/Handover";
import { Homepage } from "./components/Homepage";
import { NewFleet } from "./components/NewFleet";
import { ReturningHome } from "./components/ReturningHome";
import { continueRun } from "./fleet/continueRun";
import { useLastRunCard } from "./fleet/useLastRunCard";
import { RunHistory } from "./components/RunHistory";
import { RunReview } from "./components/RunReview";
import { RunShareCard } from "./receipt/RunShareCard";
import { Scoreboard } from "./components/Scoreboard";
import { useScoreboard } from "./fleet/useScoreboard";
import { MessageFeed } from "./components/MessageFeed";
import { useFleet } from "./fleet/useFleet";
import { bootFleet } from "./fleet/reattach";
import { useRuns } from "./fleet/useRuns";
import { useContextGauge } from "./fleet/useContextGauge";
import { useAttention } from "./fleet/useAttention";
import { useZoom } from "./ui/useZoom";
import { FleetView } from "./shell/fleet/FleetView";
import { FleetMini } from "./shell/fleet/Mini";
import { useFleetData } from "./fleet/view/useFleetData";
import { usePaneJump } from "./ui/usePaneJump";
import { useWindowState } from "./ui/useWindowState";
import { useTheme } from "./ui/useTheme";
import { FleetPanes } from "./shell/FleetPanes";
import { Panel, SeatView, StopConfirm, SuspendAsk } from "./shell/Canvas";
import { Frame, PanelIcon, useFrame } from "./shell/Frame";
import { CentreTabs, CentreTop, homeMeta } from "./shell/Centre";
import { BottomStrip, RightPanel, type PanelTabId, type StripTabId } from "./shell/RightPanel";
import { ShareIcon } from "./shell/Frame";
import { CommandPalette, usePaletteKey } from "./shell/CommandPalette";
import { paletteCommands } from "./shell/paletteCommands";
import { DeclaredFiles } from "./viewer/DeclaredFiles";
import { unsavedReason } from "./editor/pending";
import { closeFiles, show } from "./viewer/fileDocs";
import { WorktreeViewer } from "./viewer/WorktreeViewer";
import { openDocWindow } from "./viewer/api";
import { useDocs, useNewDoc, type OpenDoc } from "./viewer/useDocs";
import { goalTitle, harnessName } from "./lib/names";
import { NeedsYouStrip, type RowFeedback, SeatRows, WorkLine, type NeedsYouActions } from "./shell/Overview";
import { ActivityLanes, GoalTiles, goalTiles, tileState, useActivity } from "./shell/Pictures";
import { UsageRow, totalsLine, usePlanUsage } from "./shell/usage";
import { useRunMessages } from "./fleet/runFeed";
import { OrderPanel } from "./order/OrderPanel";
import { useOrder } from "./order/useOrder";
import { useNow } from "./components/TaskBoard";
import { askNumber, moveRequest, planItems, useNeedsYou, type NeedsYouItem } from "./fleet/needsYou";
import { setDraft } from "./fleet/composerDraft";
import { replayBoard } from "./fleet/board";
import { stageSteps, useStageGit } from "./fleet/stages";
import { DocHeadSlot, Sheet, SheetsProvider, useEscapeToPop, useSheetStack, type DocTab, type SheetEntry, type SheetView } from "./shell/sheets";
import {
  killPane,
  answerAsk,
  resolveNeedsYou,
  seatOp,
  sendAsOperator,
  setTerminalColors,
  listRuns,
  stopFleet,
  takePendingLaunch,
  taskOp,
  type LaunchFailure,
  type LaunchSource,
  type SeatAction,
} from "./fleet/api";
import { warmTheme, warmThemeLight } from "./theme";
import { ORCH, type PaneId, type PaneStatus } from "./fleet/types";
import { liveSeats } from "./fleet/seats";
import { useRowKeys } from "./shell/useRowKeys";

/// The operator's task changes go through the hub, like the composer's messages.
const TASK_OPS = { run: taskOp, message: sendAsOperator };
/// How long an action's result line stays on a resolved row.
const RESULT_MS = 4000;
/// A failure's own words: Tauri rejects with a string, a thrown Error carries a message.
const reason = (e: unknown) => (e instanceof Error ? e.message : String(e));

const SHEET_TITLE: Record<SheetView, string> = {
  feed: "Feed",
  tasks: "Tasks",
  integration: "Integration",
  history: "All fleets",
  scoreboard: "Scoreboard",
  settings: "Settings",
};

const entryLabel = (entry: SheetEntry): string =>
  entry.kind === "view" ? SHEET_TITLE[entry.view] : entry.kind === "review" ? "Review" : entry.kind === "share" ? "Share card" : "Handover";

export function App() {
  // The canvas. Always Home at launch: no fleet is running yet.
  const [view, setView] = useState<View>("home");
  // New fleet (D-307): open on a first launch with no runs, and from the sidebar.
  const [newFleet, setNewFleet] = useState(false);
  const [palette, setPalette] = useState(false);
  const togglePalette = useCallback(() => setPalette((p) => !p), []);
  usePaletteKey(togglePalette, !newFleet);
  const sheets = useSheetStack();
  const activeDoc = sheets.docs.find((d) => d.id === sheets.active)?.entry;
  useEscapeToPop(sheets);
  const top = sheets.shown;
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
  const [launchOf, setLaunchOf] = useState<{ reopen: string | null; closes: boolean }>({ reopen: null, closes: false });
  const [launchStep, resetLaunchStep] = useLaunchStep();
  const startedRef = useRef(false);
  startedRef.current = started;
  const [launchError, setLaunchError] = useState<string | null>(null);
  const inFlight = useRef(false);
  const [statuses, setStatuses] = useState<Record<PaneId, PaneStatus>>({});
  const [selectedPane, setSelectedPane] = useState<PaneId>(ORCH);
  const [unreadPanes, setUnreadPanes] = useState<Set<PaneId>>(() => new Set());
  const frame = useFrame();
  const [suspendAsk, setSuspendAsk] = useState<PaneId | null>(null);
  const [seatBusy, setSeatBusy] = useState(false);
  const [seatError, setSeatError] = useState<string | null>(null);
  const [seatDone, setSeatDone] = useState<string | null>(null);
  // The hub's refusal text is shown as it comes ("worker-3 is already suspended").
  const runSeatOp = (action: SeatAction) => {
    setSeatBusy(true);
    setSeatError(null);
    seatOp(action)
      .then((pane) => {
        setSuspendAsk(null);
        // seatOp answers with the pane id: the line names it (D-461).
        const done = `${pane} ${action.action === "suspend" ? "suspended" : "resumed"}`;
        setSeatDone(done);
        window.setTimeout(() => setSeatDone((d) => (d === done ? null : d)), RESULT_MS);
      })
      .catch((e) => {
        setSeatError(String(e));
        if (action.action === "resume") setSuspendAsk(null);
      })
      .finally(() => setSeatBusy(false));
  };
  const [docSlot, setDocSlot] = useState<HTMLElement | null>(null);
  const [panelTab, setPanelTab] = useState<PanelTabId>("overview");
  const [stripTab, setStripTab] = useState<StripTabId>("activity");
  const panelTabRef = useRef(panelTab);
  panelTabRef.current = panelTab;
  const stripTabRef = useRef(stripTab);
  stripTabRef.current = stripTab;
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
  const showTab = sheets.show;
  // The Fleet tab (D-499): a seat, a launch and anything in the right panel leave it.
  const [fleetTab, setFleetTab] = useState(false);
  // A seat is a tab (D-307): opening one shows it and keeps the document tabs open.
  const openSeat = useCallback(
    (pane: PaneId) => {
      setView("fleet");
      setFleetTab(false);
      selectPane(pane);
      showTab(null);
      // A worker's tab brings its files forward; orch's brings the overview back (D-483).
      setPanelTab(pane === ORCH ? "overview" : "files");
    },
    [selectPane, showTab],
  );
  const setFrame = frame.set;
  // A draft for orch waits in the strip's Feed composer, unsent (D-380, D-484).
  const draftForOrch = useCallback(
    (text: string, _pane?: PaneId, note?: string) => {
      setDraft(text, ORCH, note);
      setFleetTab(false);
      setStripTab("feed");
      // Continue leaves a past run's view, which would restore the strip's last tab over this one.
      if (beforeReview.current) beforeReview.current = { ...beforeReview.current, strip: "feed" };
      setFrame({ rpOff: false, rbFolded: false });
      window.setTimeout(() => document.querySelector<HTMLInputElement>(".bbody .composer__input")?.focus(), 0);
    },
    [setFrame],
  );
  // Cmd+1..5: that seat's tab, with keyboard focus in its terminal.
  const jumpToPane = useCallback(
    (pane: PaneId) => {
      openSeat(pane);
      window.setTimeout(() => paneFocusRegistry.current[pane]?.(), 0);
    },
    [openSeat],
  );
  usePaneJump(jumpToPane, roster);

  const onRail = useCallback(
    (next: View) => {
      if (next === "home" || next === "fleet") {
        setView(next);
        showTab(null);
      } else {
        pushSheet({ kind: "view", view: next });
      }
    },
    [pushSheet, showTab],
  );

  // A pane that moved between slots refits on the next resize (L8).
  useEffect(() => {
    const id = window.setTimeout(() => window.dispatchEvent(new Event("resize")), 0);
    return () => window.clearTimeout(id);
  }, [view, top, stripTab, selectedPane]);

  // The one way a fleet comes up, fresh or reopened (D-099). The panes remount and
  // the resets wait for the backend's "verdict passed", so a refused launch changes
  // nothing but the view.
  const launchFleet = fleet.launch;
  const launch = useCallback(
    async (source: LaunchSource) => {
      if (inFlight.current) return false;
      inFlight.current = true;
      setLaunching(true);
      setLaunchOf({ reopen: source.kind === "reopen" ? source.id : null, closes: startedRef.current });
      resetLaunchStep();
      setLaunchError(null);
      setView("fleet");
      setFleetTab(false);
      closeSheets();
      try {
        // The running fleet is closed first, and its files with it.
        const why = startedRef.current ? await unsavedReason() : null;
        if (why) throw { reason: `Not started: ${why}.` };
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
        setNewFleet(false);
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
    (id: string) => void continueRun(id, { open: (i) => launch({ kind: "reopen", id: i }), setDraft: draftForOrch }),
    [launch, draftForOrch],
  );
  const lastCard = useLastRunCard(runs.runs);
  const returning = lastCard !== null;
  // Home with no fleet up shows the last goal's Landing and Feed, as a past run does (D-483).
  const homeRun = (!started && !activeDoc && runs.runs.find((r) => r.state === "archived")?.id) || null;
  const reviewRun = activeDoc && "run" in activeDoc ? activeDoc.run : homeRun;
  const reviewData = useRunReview(reviewRun);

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
    }).then((how) => {
      if (how === "idle") void listRuns().then((rows) => rows.length === 0 && setNewFleet(true)).catch(() => {});
    });
  }, [fleet.listening, launch, reattach]);

  const restart = useCallback((pane: PaneId) => {
    // Kill only: the pane's own spawn effect brings it back with a fitted size.
    setStatuses((prev) => ({ ...prev, [pane]: "dead" }));
    return killPane(pane);
  }, []);
  const restartQuiet = useCallback((pane: PaneId) => void restart(pane).catch(() => {}), [restart]);

  const [stopAsk, setStopAsk] = useState(false);
  const [stopping, setStopping] = useState(false);
  // Stop and review opens the review once the stopped run is archived (D-405).
  const [reviewAfter, setReviewAfter] = useState<string | null | undefined>(undefined);
  const [stopError, setStopError] = useState<string | null>(null);
  const stop = useCallback(async () => {
    setStopping(true);
    setStopError(null);
    try {
      const why = await unsavedReason();
      if (why) throw new Error(why);
      setReviewAfter(runs.runs.find((r) => r.state === "archived")?.id ?? null);
      await stopFleet();
      setStopped(true);
      setStarted(false);
      closeSheets();
      refreshRuns();
      setStopAsk(false);
    } catch (e) {
      // The card stays with the reason, so the operator can try again (D-461).
      setStopError(reason(e));
    } finally {
      setStopping(false);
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
  const { items: needs, loaded: needsLoaded, error: needsError } = useNeedsYou(fleet.ready && started, attention.map, fleet.messages, fleet.marks, plans);
  // Each row's action state, and rows just resolved with their result (D-461).
  const [rowFeedback, setRowFeedback] = useState<Record<string, RowFeedback>>({});
  const [resolvedRows, setResolvedRows] = useState<{ item: NeedsYouItem; text: string }[]>([]);
  const feedRow = (key: string, f: RowFeedback | undefined) =>
    setRowFeedback(({ [key]: _old, ...rest }) => (f ? { ...rest, [key]: f } : rest));
  // A resolved row keeps its result until the operator's next action, so it is read, not flashed.
  const showResolved = (item: NeedsYouItem, text: string) => setResolvedRows([{ item, text }]);
  const activity = useActivity(started);
  const now = useNow();
  const taskRecords = useMemo(
    () => board.filter((r) => r.block.kind === "task" && r.status !== "dropped" && r.status !== "removed"),
    [board],
  );
  const acceptedCount = taskRecords.filter((r) => tileState(r, git) === "accepted").length;
  const hotSeats = useMemo(() => new Set(needs.flatMap((i) => (i.seat ? [i.seat] : []))), [needs]);
  useRowKeys((pane) => act.onReply(pane));
  const act: NeedsYouActions = {
    onOpenSeat: openSeat,
    onRestart: (pane: PaneId) => {
      const key = `pane:${pane}`;
      feedRow(key, { busy: "Restarting" });
      restart(pane)
        .then(() => feedRow(key, { ok: `${pane} is restarting; it comes back on its own.` }))
        .catch((e) => feedRow(key, { bad: `Restart failed: ${reason(e)}` }));
    },
    onReply: jumpToPane,
    onReadHandover: (pane: PaneId) => pushSheet({ kind: "handover", pane }),
    onAskMove: (item: NeedsYouItem) => {
      feedRow(item.key, { busy: "Asking orch" });
      sendAsOperator(ORCH, moveRequest(item.movable ?? []))
        .then((sent) =>
          feedRow(item.key, sent.outcome === "undelivered" ? { bad: `orch did not get it: ${sent.detail ?? "its terminal refused"}` } : { ok: "Sent to orch." }),
        )
        .catch((e) => feedRow(item.key, { bad: `Not sent: ${reason(e)}` }));
    },
    onOpenTask: openTask,
    onResolve: (item: NeedsYouItem, choice: string) => {
      const label = item.choices.find((c) => c.id === choice)?.label ?? "Got it";
      setResolvedRows([]);
      feedRow(item.key, { busy: label });
      // The hub answers with nothing but success or its refusal: the line says so.
      const ask = askNumber(item);
      (ask === null ? resolveNeedsYou(item.key, choice) : answerAsk(ask, choice))
        .then(() => {
          feedRow(item.key, undefined);
          showResolved(item, `${label} · recorded`);
          const draft = item.choices.find((c) => c.id === choice)?.draft;
          if (draft) draftForOrch(draft);
        })
        .catch((e) => feedRow(item.key, { bad: `${label} failed: ${reason(e)}` }));
    },
  };
  const fleetBoot = useMemo(() => roster.filter((s) => !off.has(s)), [roster, off]);
  const fleetData = useFleetData({
    chain: fleet.chain,
    lineage: fleet.taskStore?.lineage,
    messages: fleet.messages,
    marks: fleet.marks,
    activity,
    boot: fleetBoot,
    panes: fleet.panes,
    git,
  });
  const liveRead = useMemo(() => ({ attention: attention.map, statuses, suspended: fleet.suspended }), [attention.map, statuses, fleet.suspended]);
  act.onAnswered = (item, answer) => showResolved(item, `Answered: ${answer}`);
  const openFleet = () => {
    setView("fleet");
    setFleetTab(true);
    showTab(null);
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

  const running = runs.runs.find((r) => r.state === "running");
  const revealOrder = () => {
    setView("fleet");
    showTab(null);
    setFleetTab(false);
    setPanelTab("order");
    setFrame({ rpOff: false });
  };
  const orderState = useOrder(stop, running?.id, revealOrder);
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
  const shownDoc = sheets.docs.find((d) => d.id === sheets.active);
  // A past run's review or card is shown: the panel and strip follow that run (D-307).
  const docRun = shownDoc && "run" in shownDoc.entry ? shownDoc.entry.run : null;
  const pastRun = docRun ?? homeRun;
  const pastFeed = useRunMessages(pastRun);
  // Entering a past run's review opens Landing and the strip's Feed; leaving restores both.
  const beforeReview = useRef<{ panel: PanelTabId; strip: StripTabId } | null>(null);
  useEffect(() => {
    if (pastRun) {
      if (!beforeReview.current) beforeReview.current = { panel: panelTabRef.current, strip: stripTabRef.current };
      setPanelTab("landing");
      setStripTab("feed");
    } else if (beforeReview.current) {
      setPanelTab(beforeReview.current.panel);
      setStripTab(beforeReview.current.strip);
      beforeReview.current = null;
    }
  }, [pastRun]);
  // A document the seat in view has just written opens beside its chat (D-493).
  const [openDoc, setOpenDoc] = useState<OpenDoc | null>(null);
  const onFleetTab = fleetTab && view === "fleet" && started && !launching && !shownDoc;
  const docsPane = started && !launching && view === "fleet" && !shownDoc && !stopAsk && !onFleetTab && !off.has(selectedPane) ? selectedPane : null;
  const docs = useDocs(docsPane);
  // The order waits on the operator: its first draft, or a change orch proposes.
  const orderWaits =
    !started || order === null
      ? null
      : order.status === "drafting" && order.draft !== null
        ? "draft"
        : (order.amendments.find((a) => a.status === "pending")?.n ?? null);
  useNewDoc(running?.id, docsPane, docs.files, (doc) => {
    setOpenDoc(doc);
    // orch writes its draft to a file first; that file must not cover the order.
    if (orderWaits === null) setPanelTab("files");
    setFrame({ rpOff: false });
  });
  const runId = running?.id;
  useEffect(() => (runId === undefined ? undefined : closeFiles), [runId]);
  // Closing the app stopped at a file that could not be saved (D-502).
  useEffect(() => {
    show.file = (pane, path) => {
      openSeat(pane as PaneId);
      setPanelTab("files");
      setOpenDoc({ pane, path, nonce: Date.now() });
      setFrame({ rpOff: false });
    };
  }, [openSeat, setFrame]);
  const popOutDoc = (path: string) => openDocWindow(selectedPane, path, themeControls.theme === "dark");
  const runTitle = (running && goalTitle(running.label, running.target)) || order?.intent.purpose || "Running fleet";
  // The Order tab comes forward until the order is approved, then the overview; a pending amendment brings it back (D-350).
  useEffect(() => {
    setPanelTab((t) => (showOrder ? "order" : t === "order" ? "overview" : t));
  }, [showOrder]);
  // Each time it starts waiting, the order opens wherever the operator is, once (D-517).
  // Text half typed in another field keeps its place: only the panel turns to the order.
  useEffect(() => {
    if (orderWaits === null || pastRun) return;
    const field = document.activeElement;
    const typing = (field instanceof HTMLTextAreaElement || field instanceof HTMLInputElement) && !field.closest(".xterm") && field.value !== "";
    if (!typing) revealOrder();
    else {
      setPanelTab("order");
      setFrame({ rpOff: false });
    }
  }, [orderWaits, pastRun]);
  const askStop = () => {
    setStopAsk(true);
    setFleetTab(false);
    setPanelTab("overview");
    setFrame({ rpOff: false });
  };
  const ended = <p className="pbody__note">This run has ended.</p>;
  const noFleet = (what: string) => <p className="pbody__note">{what} once a fleet runs.</p>;
  const overview = pastRun ? (
    ended
  ) : stopped ? (
    <Panel title="Run stopped">
      <p className="panel__note">Every pane was stopped and the run is archived.</p>
      {lastArchived && (
        <button className="rv-btn" onClick={() => openSheet({ kind: "review", run: lastArchived.id, label: lastArchived.label })}>
          Read the review
        </button>
      )}
    </Panel>
  ) : !started ? (
    null
  ) : (
    <div className="panel overview">
      <NeedsYouStrip
        items={needs}
        act={act}
        feedback={rowFeedback}
        resolved={resolvedRows}
        loading={!needsLoaded}
        error={needsError}
        notice={
          stopAsk && (
            <StopConfirm
              stopping={stopping}
              error={stopError}
              openBlocks={goalTiles(board, git, order).tiles.filter((t) => t.state !== "accepted").length}
              onConfirm={() => void stop()}
              onCancel={() => setStopAsk(false)}
            />
          )
        }
      />
      <WorkLine
        accepted={acceptedCount}
        total={taskRecords.length}
        passed={taskRecords.filter((r) => r.chain.some((e) => e.entry.entry === "receipt" && e.entry.accepted === true)).length}
        merged={taskRecords.filter((r) => stageSteps(r, git).some((s) => s.key === "integration" && s.state !== "off")).length}
        onOpen={() => setPanelTab("work")}
      />
      <SeatRows
        seats={seats}
        panes={fleet.panes}
        statuses={statuses}
        attention={attention.map}
        board={board}
        lineage={fleet.taskStore?.lineage}
        gauges={gauges}
        suspensions={fleet.suspensions}
        moves={fleet.moves}
        onOpenSeat={openSeat}
        onOpenTask={openTask}
      />
    </div>
  );
  // Each owner mounts its tab here (D-307): S3 the order, S6 landing.
  const panelBodies: Record<PanelTabId, ReactNode> = {
    overview,
    work: pastRun ? ended : started ? <GoalTiles board={board} git={git} hotSeats={hotSeats} onOpenTask={openTask} order={order} /> : noFleet("The goal's blocks show here"),
    order: pastRun ? (
      ended
    ) : order && orderState.page ? (
      <OrderPanel
        order={order}
        page={orderState.page}
        seatCount={1 + seats.length}
        busy={orderState.busy}
        error={orderState.error}
        onApprove={orderState.approve}
        onShelve={orderState.shelve}
        readOnly={!started}
        onUseSuggestion={orderState.useSuggestion}
        onSaveAmendment={orderState.saveAmendment}
        onAccept={orderState.accept}
        onReject={orderState.reject}
      />
    ) : (
      <p className="pbody__note">No order yet. orch drafts it from your first message.</p>
    ),
    files: pastRun ? (
      ended
    ) : started && !off.has(selectedPane) ? (
        <WorktreeViewer pane={selectedPane} docs={docsPane === selectedPane ? docs : undefined} open={openDoc} onPopOut={popOutDoc} head={<DeclaredFiles board={board} lineage={fleet.taskStore?.lineage} seats={seats.filter((s) => !fleet.suspended.includes(s))} />} />
      ) : (
        <p className="pbody__note">A seat&apos;s documents show here.</p>
      ),
    // The shown run's path to the operator's branch (D-455); the live run's integration otherwise.
    landing: pastRun ? (
      <LandingPanel trace={reviewData.trace} land={reviewData.land} review={reviewData.review} error={reviewData.traceError} />
    ) : (
      <IntegrationView active={panelTab === "landing"} chain={fleet.chain} store={fleet.taskStore} panes={fleet.panes} />
    ),
  };
  const stripBodies: Record<StripTabId, ReactNode> = {
    activity: pastRun ? ended : started ? <ActivityLanes activity={activity} seats={seats} now={now} /> : noFleet("Each seat's activity shows here"),
    feed: pastRun ? (
      <MessageFeed messages={pastFeed.messages} commands={pastFeed.commands} roster={roster} readOnly />
    ) : started ? (
      <MessageFeed messages={fleet.messages} commands={fleet.commands} roster={roster} />
    ) : (
      noFleet("Messages between the seats show here")
    ),
  };

  const renderView = (v: SheetView): ReactNode => {
    switch (v) {
      case "feed":
        // Messages only: the strip's Activity tab carries the event lanes (D-307).
        return <MessageFeed messages={fleet.messages} commands={fleet.commands} roster={roster} />;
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
            project={fleet.config?.target_path}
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

  const docLabel = (doc: DocTab) => entryLabel(doc.entry);
  const docCount = (doc: DocTab): number | undefined =>
    doc.entry.kind === "view" && doc.entry.view === "feed" ? fleet.messages.length : undefined;
  const opener = shownDoc ? sheets.docs.find((d) => d.id === shownDoc.from) : undefined;
  const backLabel = opener ? docLabel(opener) : view === "fleet" && started ? selectedPane : "Home";
  const renderDoc = (entry: SheetEntry): ReactNode =>
    entry.kind === "review" ? (
      <RunReview
        run={entry.run}
        label={entry.label}
        backLabel={backLabel}
        onBack={sheets.pop}
        data={reviewData}
        headActions={
          <button type="button" className="btn" onClick={() => pushSheet({ ...entry, kind: "share" })}>
            <ShareIcon />
            Share card
          </button>
        }
      />
    ) : entry.kind === "share" ? (
      <Sheet title="Share card" meta={<span className="ctop__meta">{entry.label}</span>} backLabel={backLabel} onBack={sheets.pop}>
        <RunShareCard run={entry.run} />
      </Sheet>
    ) : entry.kind === "handover" ? (
      <Sheet title="Handover" meta={<span className="ctop__meta">{entry.pane}</span>} backLabel={backLabel} onBack={sheets.pop}>
        <Handover pane={entry.pane} />
      </Sheet>
    ) : (
      <Sheet title={SHEET_TITLE[entry.view]} backLabel={backLabel} onBack={sheets.pop}>
        {renderView(entry.view)}
      </Sheet>
    );

  const launchShown = launching && view === "fleet";
  const fleetShown = view === "fleet" && started && !launching;
  // Suspend and resume a worker from its tab's top bar, the seat named (D-458, D-466); nothing is typed into a pane (D-110).
  const shownWorker = fleetShown && !onFleetTab && !shownDoc && selectedPane !== ORCH && !off.has(selectedPane) ? selectedPane : null;
  const justResumed = fleet.resumed.filter((p) => attention.map[p]?.state !== "working");
  const seatControl =
    shownWorker && suspendAsk !== shownWorker ? (
      fleet.suspended.includes(shownWorker) ? (
        <button
          type="button"
          className="btn"
          aria-label={`Resume ${shownWorker}`}
          disabled={seatBusy}
          aria-busy={seatBusy || undefined}
          onClick={() => runSeatOp({ action: "resume", pane: shownWorker })}
        >
          {seatBusy ? "Resuming…" : <>Resume<span className="ctop__seat">{shownWorker}</span></>}
        </button>
      ) : (
        <button
          type="button"
          className="btn"
          aria-label={`Suspend ${shownWorker}`}
          onClick={() => {
            setSeatError(null);
            setSuspendAsk(shownWorker);
          }}
        >
          Suspend<span className="ctop__seat">{shownWorker}</span>
        </button>
      )
    ) : null;
  // Home is project scope: its own tab and the project's bar (D-307).
  const homeShown = !fleetShown && !shownDoc;
  const home = returning ? (
    <ReturningHome
      runs={runs}
      card={lastCard}
      launching={launching}
      error={launchError}
      onContinue={continueLineage}
      onNewGoal={() => setNewFleet(true)}
      onShowFleet={() => onRail("fleet")}
      onReview={(id) => pushSheet({ kind: "review", run: id, label: lastCard?.label || id })}
    />
  ) : (
    <Homepage
      runs={runs}
      launching={launching}
      onNewFleet={() => setNewFleet(true)}
      onOpen={continueLineage}
      onShowFleet={() => onRail("fleet")}
      fleet={started ? { ...cards, onOpen: jumpToPane } : null}
    />
  );
  const reopened = runs.runs.find((r) => r.id === launchOf.reopen);
  const launchTitle = (reopened && goalTitle(reopened.label, reopened.target)) || "the fleet";
  const zoomPercent = Math.round(zoom.zoom * 100);
  const centre = (
    <>
      {/* One rule (D-307): the live run's bar on every tab while a fleet runs, except a
          past run's review (that run) and Home (the project); with no fleet, the project's. */}
      <CentreTop
        title={started && !homeShown ? runTitle : (fleet.config?.target ?? "fleetor")}
        id={started && !homeShown ? (running?.started_ms ? `run ${hhmm(running.started_ms)}` : undefined) : homeMeta(fleet.config?.target_path, runs.runs)}
        docSlot={docRun ? setDocSlot : undefined}
        lead={frame.state.sbOff && <PanelIcon side="left" onClick={() => frame.toggle("sbOff")} label="Show sidebar (⌘B)" />}
        actions={
          <>
            {zoomPercent !== 100 && <span className="ctop__id mono">{zoomPercent}%</span>}
            {seatControl}
            {started && !stopAsk && !homeShown && (
              <button type="button" className="btn btn--danger" onClick={askStop}>
                Stop fleet
              </button>
            )}
          </>
        }
        trail={onFleetTab ? undefined : <PanelIcon side="right" onClick={() => frame.toggle("rpOff")} label={frame.state.rpOff ? "Show panel" : "Hide panel"} />}
      />
      <CentreTabs
        seats={
          fleetShown
            ? roster.map((pane) => ({
                pane,
                hint: fleet.suspended.includes(pane)
                  ? "suspended"
                  : justResumed.includes(pane)
                    ? "resumed · acts on its next message"
                    : harnessName(fleet.panes[pane]?.harness ?? ""),
                hot: hotSeats.has(pane),
                off: fleet.suspended.includes(pane),
              }))
            : []
        }
        selected={fleetShown && !onFleetTab ? selectedPane : null}
        fleet={fleetShown ? { on: onFleetTab, open: openFleet } : undefined}
        home={!fleetShown}
        onHome={() => onRail("home")}
        docs={sheets.docs}
        active={sheets.active}
        docLabel={docLabel}
        docCount={docCount}
        onSeat={openSeat}
        onDoc={sheets.show}
        onCloseDoc={sheets.closeTab}
      />
      <div className="cbody">
        {shownDoc ? (
          <DocHeadSlot.Provider value={docSlot}>{renderDoc(shownDoc.entry)}</DocHeadSlot.Provider>
        ) : onFleetTab ? (
          <FleetView
            data={fleetData}
            live={liveRead}
            needs={{
              items: needs,
              act,
              feedback: rowFeedback,
              resolved: resolvedRows,
              onDismiss: () => setResolvedRows([]),
              messages: fleet.messages,
              order,
              orderBusy: orderState.busy,
              onApprove: orderState.approve,
              onOpenOrder: () => {
                setFleetTab(false);
                setPanelTab("order");
                setFrame({ rpOff: false });
              },
              onOpenIntegration: () => pushSheet({ kind: "view", view: "integration" }),
            }}
          />
        ) : fleetShown ? (
          <>
            {seatError && suspendAsk === null && shownWorker === selectedPane && (
              <p className="suspend-ask__error act-result act-result--bad" role="alert">
                {seatError}
              </p>
            )}
            {seatDone && !seatError && shownWorker === selectedPane && (
              <p className="suspend-ask__error act-result act-result--ok" role="status">
                {seatDone}
              </p>
            )}
            {suspendAsk === selectedPane && (
              <SuspendAsk
                pane={selectedPane}
                busy={seatBusy}
                error={seatError}
                onSuspend={(reason) => runSeatOp({ action: "suspend", pane: selectedPane, reason })}
                onCancel={() => setSuspendAsk(null)}
              />
            )}
          <SeatView
            key={selectedPane}
            pane={selectedPane}
            off={off.has(selectedPane)}
            suspended={fleet.suspended.includes(selectedPane)}
          />
          </>
        ) : launchShown ? (
          <LaunchStepList
            title={launchOf.reopen ? `Reopening ${launchTitle}` : "Starting a new fleet"}
            reopen={launchOf.reopen !== null}
            closes={launchOf.closes}
            at={launchStep}
          />
        ) : (
          home
        )}
      </div>
    </>
  );

  return (
    <SheetsProvider value={sheets}>
      <div className="app">
        <ErrorBanner error={fleet.error} />
        {newFleet && (
          <NewFleet
            running={started ? seats.length : null}
            launching={launching}
            launchError={launchError}
            onStart={(label) => void launch({ kind: "fresh", label: label.trim() || undefined })}
            onClose={() => setNewFleet(false)}
            onTargetChanged={fleet.refreshConfig}
            onOpenScoreboard={() => {
              setNewFleet(false);
              openSheet({ kind: "view", view: "scoreboard" });
            }}
            onScoreboard={(key) => {
              setNewFleet(false);
              scoreboard.setFocus?.(key);
              openSheet({ kind: "view", view: "scoreboard" });
            }}
          />
        )}
        {palette && (
          <CommandPalette
            onClose={() => setPalette(false)}
            commands={paletteCommands({
              runs: runs.runs,
              roster: started ? roster : [],
              sbOff: frame.state.sbOff,
              rpOff: frame.state.rpOff,
              theme: themeControls.theme,
              go: onRail,
              openReview: (run) => pushSheet({ kind: "review", run: run.id, label: run.label }),
              openSeat,
              panelTab: (t) => {
                setFleetTab(false);
                setPanelTab(t);
                setFrame({ rpOff: false });
              },
              stripTab: (t) => {
                setFleetTab(false);
                setStripTab(t);
                setFrame({ rpOff: false, rbFolded: false });
              },
              newFleet: () => setNewFleet(true),
              askStop: started && !stopAsk ? askStop : undefined,
              toggleSidebar: () => frame.toggle("sbOff"),
              togglePanel: () => frame.toggle("rpOff"),
              toggleTheme: themeControls.toggle,
            })}
          />
        )}
        <Frame
          frame={frame}
          noPanel={onFleetTab}
          sidebar={
            <Sidebar
              view={sheetView ?? view}
              onSelect={onRail}
              messageCount={fleet.messages.length}
              attention={attention.map}
              needs={{
                count: needs.length,
                title: `${needs.length} waiting on you: ${needs.map((i) => (i.seat ? `${i.seat} ${i.kind}` : i.kind)).join(", ")}`,
              }}
              onHide={() => frame.toggle("sbOff")}
              onNewFleet={() => setNewFleet(true)}
              newFleetOpen={newFleet}
              project={fleet.config?.target}
              runs={runs.runs}
              liveTitle={runTitle}
              mini={started ? <FleetMini data={fleetData} live={liveRead} onOpen={openFleet} /> : undefined}
              shownRun={docRun ?? undefined}
              taskCount={started ? taskRecords.length : 0}
              onOpenRun={continueLineage}
              usage={usage.length > 0 ? usage.map((u) => <UsageRow key={u.harness} u={u} />) : undefined}
              totals={started ? totalsLine(seats.length, acceptedCount, taskRecords.length, running?.started_ms, now, fleet.suspended.length) : undefined}
            />
          }
          centre={centre}
          panel={
            <RightPanel
              status={
                pastRun || (stopped && !started) ? (
                  <span className="rtop__calm">Ended</span>
                ) : needs.length > 0 ? (
                  <span className="rtop__need">{needs.length} need you</span>
                ) : (
                  <span className="rtop__calm">{!started ? "Not started" : !needsLoaded ? "Checking…" : needsError ? "Couldn’t check" : "Nothing waiting on you"}</span>
                )
              }
              tab={panelTab}
              onTab={setPanelTab}
              counts={pastRun ? {} : { overview: { n: needs.length, hot: true } }}
              bodies={panelBodies}
            />
          }
          strip={
            <BottomStrip
              tab={stripTab}
              onTab={(t) => {
                setStripTab(t);
                setFrame({ rbFolded: false });
              }}
              folded={frame.state.rbFolded}
              onFold={() => frame.toggle("rbFolded")}
              bodies={stripBodies}
            />
          }
        />
        {/* The one place panes are allowed to unmount (building.md §7.5's
            exception): every launch remounts them. */}
        <FleetPanes
          key={`fleet-${generation}`}
          started={started}
          seats={seats}
          suspended={fleet.suspended}
          moves={fleet.moves}
          statuses={statuses}
          panes={fleet.panes}
          fontSize={zoom.terminalFontSize}
          theme={themeControls.theme}
          onStatus={onStatus}
          onRestart={restartQuiet}
          onRegisterFocus={registerPaneFocus}
          gauges={gauges}
          attention={attention.map}
        />
      </div>
    </SheetsProvider>
  );
}

const hhmm = (ms: number) => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

