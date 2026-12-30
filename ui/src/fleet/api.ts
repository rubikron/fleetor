// The thin Tauri boundary: `invoke` for actions, event listeners for the live
// feed and the pty streams. Every backend command is wrapped here once so no
// component ever holds a raw channel name or an argument spelling.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { NeedsYouItem } from "./needsYou";
import type { LandingTrace, LandSeen, LandState, Review, StandingOrderEntry, StandingOrdersView } from "./review";
import {
  paneKey,
  type Attention,
  type SeatTokens,
  type BootSnapshot,
  type Reattach,
  type ChainEvent,
  type FleetConfig,
  type FleetEvent,
  type FleetSeats,
  type GateState,
  type PaneEntry,
  type PaneId,
  type RunRecord,
  type RunCard,
  type RunCounts,
  type DeletePlan,
  type SetupDetail,
  type SetupsView,
  type TaskAction,
  type TeamsView,
  type IntegrationRead,
  type StageFact,
  type TaskSnapshot,
  type TimelineExtra,
  type SeatPick,
} from "./types";

const FLEET_EVENT = "fleet://event";
const FLEET_LAUNCHING = "fleet://launching";
const FLEET_LAUNCH_STEP = "fleet://launch-step";
const FLEET_ARCHIVED = "fleet://archived";
const FLEET_TASK = "fleet://task";

/// What a launch brings up: a new fleet on the gate's picks, or a past run on
/// the seats and target it recorded (D-099).
export type LaunchSource = { kind: "fresh"; label?: string } | { kind: "reopen"; id: string };

/// Why a launch brought no fleet up. `torn_down` is false when it was refused
/// before anything was touched, so whatever was running still is.
export interface LaunchFailure {
  reason: string;
  torn_down: boolean;
}

/// The one way a fleet comes up: the running fleet is torn down and archived,
/// then the new one is built. Rejects with a `LaunchFailure`.
export function launchFleet(source: LaunchSource): Promise<BootSnapshot> {
  return invoke<BootSnapshot>("fleet_launch", { source });
}

/// `true` once, when `--launch <spec>` asked for a fleet at startup (D-221).
/// The running fleet, or null before a launch and after a stop.
export function currentFleet(): Promise<Reattach | null> {
  return invoke<Reattach | null>("fleet_current");
}

export function takePendingLaunch(): Promise<LaunchSource | null> {
  return invoke<LaunchSource | null>("fleet_take_pending_launch");
}

/// The live fleet configuration — what a click will run, and where.
export function fetchConfig(): Promise<FleetConfig> {
  return invoke<FleetConfig>("fleet_config");
}

/// What the next new fleet will run on: the gate's target, whatever is running.
export function fetchNextConfig(): Promise<FleetConfig> {
  return invoke<FleetConfig>("fleet_next_config");
}

/// Ask the operator for a repo to point the next fleet at. Resolves to `null` if the
/// picker was dismissed.
/// Read, or with `hosts` replace, the next fleet's extra worker hosts (D-263).
export function gateHosts(hosts?: string[]): Promise<string[]> {
  return invoke<string[]>("fleet_gate_hosts", { hosts: hosts ?? null });
}

/// How many package-registry hosts every worker may reach by default (D-233).
export function workerHosts(): Promise<number> {
  return invoke<number>("fleet_worker_hosts");
}

/// The D-248 pre-fill, keyed by pane name.
export function seatPicks(): Promise<Record<string, SeatPick>> {
  return invoke<Record<string, SeatPick>>("fleet_seat_picks");
}

export function newTarget(): Promise<string | null> {
  return invoke<string | null>("fleet_new_target");
}

export function pickTarget(): Promise<string | null> {
  return invoke<string | null>("fleet_pick_target");
}

/// Record a typed target folder. Rejects with a message the operator can act on
/// when the path is empty, missing, or not a directory; resolves with the
/// canonical path actually written, which may differ from what was typed
/// (`~` expanded, `..` and symlinks resolved).
export function setTarget(path: string): Promise<string> {
  return invoke<string>("fleet_set_target", { path });
}

// --- the start gate's harness and model pickers (WP-25 #35) -------------------

/// Everything the start gate renders: what each harness reports about this machine,
/// what is currently picked, and the model a worker runs when nobody names one.
///
/// **`refresh` is the re-check button and it is a different question.** `false`
/// answers from the reading the backend holds, probing only if there is none;
/// `true` probes again whatever is held, because an operator who just logged in
/// from another terminal has changed a fact no cached answer contains. It is not
/// the default: the probe costs a subprocess per harness and about 1.4 s, and
/// paying that on every render would put it on an interaction the operator repeats.
export function fetchGate(refresh = false): Promise<GateState> {
  return invoke<GateState>("fleet_gate", { refresh });
}

/// Record what the operator picked, and resolve with **the whole gate**, read back.
///
/// The resolved value is the backend's, read back — not the argument echoed. The
/// gate's summary renders from it, and a summary rendered from what the interface
/// asked for rather than from what took effect is a gate promising a fleet that is
/// not the one that will spawn. Rejects with a message the operator can act on when
/// a harness named is not one this build can place.
///
/// **It resolves with `GateState` rather than the seats alone** (#36). The refusal,
/// the cost lines and the model fallbacks are all functions of the selection *and*
/// the live readings — so a pick that changed the seats here and left this side to
/// re-derive the rest would be two implementations of one rule, and the one that is
/// wrong would be the one the operator reads.
export function setSeats(seats: FleetSeats): Promise<GateState> {
  return invoke<GateState>("fleet_set_seats", { seats });
}

/// Every pane and its state, each worker's context gauge attached when one
/// could be sampled (WP-04). The same `AppCommand::Roster` a `fleet roster`
/// from inside a pane reaches over the socket — this is the UI's on-demand
/// poll of it, not a second source of truth. Read-only: nothing here can fail
/// a `fleet send`, and a rejected call renders as "figures unavailable," not
/// a crash — see `useContextGauge`.
export function fetchRoster(): Promise<PaneEntry[]> {
  return invoke<PaneEntry[]>("fleet_roster");
}

/// What each pane's attention word is right now (WP-35). Observation only.
export function fetchAttention(): Promise<Attention[]> {
  return invoke<Attention[]>("fleet_attention");
}

// --- the operator's own messages (WP-07) --------------------------------------

/// What one composed message did, in the fleet's own three words.
export interface OperatorSend {
  /// `accepted` — the bytes reached a live pty, which is **not** a claim the
  /// agent read them (L3). `undelivered` — they did not, and `detail` says
  /// which pane and why. `recorded` — it entered the log and no pty exists.
  /// There is no fourth word, and none of them is "delivered".
  outcome: "accepted" | "undelivered" | "recorded";
  /// The message id, or a broadcast's shared group id.
  id: string;
  detail?: string;
}

/// Send a message **as the operator**, through the hub every pane uses.
///
/// `target` is a pane name, `"all"` for a broadcast, or `"reply"` for whoever
/// last messaged the operator — the fleet's three message verbs and no fourth
/// thing. Rejects with a sentence the operator can act on (an empty body, a
/// name that is not a participant, nobody to reply to).
export function sendAsOperator(target: PaneId | "all" | "reply", text: string): Promise<OperatorSend> {
  return invoke<OperatorSend>("fleet_send", { target, text });
}

// --- panes --------------------------------------------------------------------

/// Spawn one pane's `claude` under a pty. Spends tokens — every caller is behind
/// the explicit start gate.
export function spawnPane(pane: PaneId, rows: number, cols: number): Promise<void> {
  return invoke("pty_spawn", { pane, rows, cols });
}

/// The terminal theme's default colours, which the backend answers a pane's
/// colour query with (D-097).
export function setTerminalColors(fg: string, bg: string): Promise<void> {
  return invoke("pty_colors", { fg, bg });
}

/// Relay operator keystrokes to a pane.
export function writePane(pane: PaneId, data: string): Promise<void> {
  return invoke("pty_write", { pane, data });
}

export function resizePane(pane: PaneId, rows: number, cols: number): Promise<void> {
  return invoke("pty_resize", { pane, rows, cols });
}

/// Stop one pane, leaving its tab in place — the escape hatch when a pane wedges.
export function killPane(pane: PaneId): Promise<void> {
  return invoke("pty_kill", { pane });
}

export interface Activity {
  attention: { ts: number; pane: PaneId; word: string | null }[];
  messages: { seq: number; at: number; from: PaneId; to: PaneId }[];
  /// When every other run-log entry was written (D-499).
  stamps?: { seq: number; at: number }[];
}

/// The live run's attention changes and message times, for the activity lanes (D-382).
export function fetchActivity(): Promise<Activity> {
  return invoke<Activity>("fleet_activity");
}

export interface PlanUsage {
  harness: string;
  plan: string | null;
  windows: { label: string; used_percent: number; resets_at_ms: number | null }[];
  reached: boolean;
}

/// Each live harness's remaining plan usage, as its CLI reports it (D-304); a harness with no reading is absent.
export function fetchPlanUsage(): Promise<PlanUsage[]> {
  return invoke<PlanUsage[]>("fleet_plan_usage");
}

/// The live run's open logged needs-you items (D-380).
export function fetchNeedsYou(): Promise<NeedsYouItem[]> {
  return invoke<NeedsYouItem[]>("needs_you_open");
}

/// The operator's pick on a logged item; the producer applies it.
export function resolveNeedsYou(key: string, choice: string, note?: string): Promise<void> {
  return invoke("needs_you_resolve", { key, choice, note: note ?? null });
}

/// The operator's answer to orch's numbered ask (D-516). Rejects when orch's terminal refused it.
export function answerAsk(n: number, text: string): Promise<void> {
  return invoke("fleet_ask", { action: { action: "answer", n, text } });
}

/// The full open list after every change.
export function onNeedsYou(handler: (open: NeedsYouItem[]) => void): Promise<UnlistenFn> {
  return listen<NeedsYouItem[]>("fleet://needs-you", (e) => handler(e.payload));
}

/// Kill every pane and archive the run, the same teardown as quitting (D-381).
export function stopFleet(): Promise<void> {
  return invoke("fleet_stop");
}

// --- past runs (WP-11) --------------------------------------------------------
//
// Read-or-relabel only. There is deliberately no "resume this run" call: the
// panes that made it are gone and their context went with them.

/// History, newest first: the live run, runs still archiving, and archived
/// ones. Works before the fleet is started.
export function listRuns(): Promise<RunRecord[]> {
  return invoke<RunRecord[]>("runs_list");
}

/// One archived run's whole log. Takes the same `after` cursor the live replay
/// does, so the History views can be fed by the identical splitting logic.
export function runEvents(id: string, after = 0): Promise<FleetEvent[]> {
  return invoke<FleetEvent[]>("run_events", { id, after });
}

/// The after-run review of one archived run (WP-45): counts and facts, written by no agent.
export function runReview(id: string): Promise<Review> {
  return invoke<Review>("run_review", { id });
}

/// What Land would do for an archived run (D-401). Reads only.
export function landPreview(id: string): Promise<LandState> {
  return invoke<LandState>("land_preview", { id });
}

/// The Landing tab's read-only trace of a run's branches.
export function landingTrace(id: string): Promise<LandingTrace> {
  return invoke<LandingTrace>("landing_trace", { id });
}

/// The operator's Land press: the one write to their trunk (D-400).
export function landRun(id: string, seen: LandSeen): Promise<LandState> {
  return invoke<LandState>("land_run", { id, seen });
}

/// The standing orders of the project run `id` was against (D-404).
export function standingOrders(id: string): Promise<StandingOrdersView> {
  return invoke<StandingOrdersView>("standing_orders_list", { id });
}

export function addStandingOrder(id: string, text: string, check: string | null): Promise<StandingOrderEntry> {
  return invoke<StandingOrderEntry>("standing_order_add", { id, text, check });
}

export function retireStandingOrder(id: string, order: string): Promise<void> {
  return invoke("standing_order_retire", { id, order });
}

/// Give a run a name that means something. The only mutable thing about an archive.
export function renameRun(id: string, label: string): Promise<void> {
  return invoke("run_rename", { id, label });
}

/// Delete a run and its directory. There is no undo — the caller confirms.
export function deleteRun(id: string, takeUnlanded = false): Promise<void> {
  return invoke("run_delete", { id, takeUnlanded });
}

export function deletePlan(id: string): Promise<DeletePlan> {
  return invoke("run_delete_plan", { id });
}

export function runCard(id: string): Promise<RunCard> {
  return invoke("run_card", { id });
}

export function runCounts(ids: string[]): Promise<Record<string, RunCounts>> {
  return invoke("run_counts", { ids });
}

/// Save a run's JSON export. Opens a native save dialog on the Rust side, so no
/// dialog plugin is needed here. Resolves to `null` when the operator dismissed
/// it — a cancel, not a failure, and it must not be shown as one.
export function exportRun(id: string): Promise<string | null> {
  return invoke<string | null>("run_export", { id });
}

/// The Scoreboard's setup rows across every archived lineage and the live run, kept
/// by repo name and by the last `days` days.
export function scoreboardSetups(repo: string | null, days: number | null): Promise<SetupsView> {
  return invoke<SetupsView>("scoreboard_setups", { repo, days });
}

/// The evidence behind one Setups row, under the table's own filters. Read-only.
export function scoreboardSetupDetail(
  setup: { role: string; harness: string | null; model: string | null },
  repo: string | null,
  days: number | null,
): Promise<SetupDetail> {
  return invoke<SetupDetail>("scoreboard_setup_detail", { ...setup, repo, days });
}

/// The live run's tokens by seat (D-495); null with no fleet up.
export function scoreboardRunTokens(): Promise<SeatTokens[] | null> {
  return invoke<SeatTokens[] | null>("scoreboard_run_tokens");
}

/// The Scoreboard's Teams rows: worker tasks by the fleet composition their run launched
/// with, under the same filters as the Setups rows.
export function scoreboardTeams(repo: string | null, days: number | null): Promise<TeamsView> {
  return invoke<TeamsView>("scoreboard_teams", { repo, days });
}

// --- streams ------------------------------------------------------------------

/// Subscribe to "a launch's verdict passed": the old fleet is down and every
/// fleet event after this belongs to the new run. A refused launch never fires it.
export function onFleetLaunching(handler: () => void): Promise<UnlistenFn> {
  return listen(FLEET_LAUNCHING, () => handler());
}

/// What a launch is doing right now, in order; `closing` only when a fleet was running (D-491).
export type LaunchStep = "checking" | "closing" | "opening";

export function onLaunchStep(handler: (step: LaunchStep) => void): Promise<UnlistenFn> {
  return listen<LaunchStep>(FLEET_LAUNCH_STEP, (e) => handler(e.payload));
}

/// Subscribe to the fleet target's task store: one chain entry per event.
export function onTaskEvent(handler: (event: ChainEvent) => void): Promise<UnlistenFn> {
  return listen<ChainEvent>(FLEET_TASK, (e) => handler(e.payload));
}

/// The whole task store: the live fleet's, or the gate target's read-only.
export function fetchTasks(): Promise<TaskSnapshot> {
  return invoke<TaskSnapshot>("fleet_tasks");
}

/// Messages quoting a task and commits on its owner's branch in its window (WP-38).
export function fetchTaskTimeline(task: number): Promise<TimelineExtra[]> {
  return invoke<TimelineExtra[]>("fleet_task_timeline", { task });
}

/// How the live fleet's worker branches stand (WP-36); `null` with no fleet.
/// Reads git only. `predict` adds the conflict prediction, the slow part.
export function fetchIntegration(
  receipts: { branch: string; commit: string }[],
  predict: boolean,
): Promise<IntegrationRead | null> {
  return invoke<IntegrationRead | null>("fleet_integration", { receipts, predict });
}

/// Where each receipt commit stands against the integration branch and trunk (D-201); one read per view.
export function fetchStageGit(commits: string[]): Promise<StageFact[]> {
  return invoke<StageFact[]>("fleet_stage_git", { commits });
}

/// One task change as `operator`. Resolves to the task's number; rejects with
/// the hub's refusal, which says what to do instead.
export function taskOp(action: TaskAction): Promise<string> {
  return invoke<string>("fleet_task", { action });
}

/// The operator suspends or resumes a worker (D-335). A suspend needs a non-empty
/// reason. Resolves to the pane; rejects with the hub's refusal.
export type SeatAction = { action: "suspend"; pane: PaneId; reason: string } | { action: "resume"; pane: PaneId };
export function seatOp(action: SeatAction): Promise<string> {
  return invoke<string>("fleet_seat", { action });
}

/// The handover a moved worker's session started from, as Markdown (D-508).
export function fetchHandover(pane: PaneId): Promise<string> {
  return invoke<string>("fleet_handover", { pane });
}

/// "Finish remaining tasks upon startup", as stored in `~/.fleetor/config.json`.
export function getStartupTasks(): Promise<boolean> {
  return invoke<boolean>("startup_tasks_get");
}

/// Resolves to what is now stored, which is what the switch should show.
export function setStartupTasks(on: boolean): Promise<boolean> {
  return invoke<boolean>("startup_tasks_set", { on });
}

/// Subscribe to "the run the last launch left is now in History".
export function onFleetArchived(handler: () => void): Promise<UnlistenFn> {
  return listen(FLEET_ARCHIVED, () => handler());
}

/// Subscribe to the live event stream. Returns an unlisten fn for cleanup.
export function onFleetEvent(handler: (event: FleetEvent) => void): Promise<UnlistenFn> {
  return listen<FleetEvent>(FLEET_EVENT, (e) => handler(e.payload));
}

/// Subscribe to one pane's output. Per-pane channels are a correctness boundary
/// before a performance one: this listener *cannot* be woken by another pane's
/// bytes, because it never hears that name.
export function onPaneOutput(pane: PaneId, handler: (base64: string) => void): Promise<UnlistenFn> {
  return listen<string>(`pty://output/${paneKey(pane)}`, (e) => handler(e.payload));
}

/// Subscribe to one pane's exit.
export function onPaneExit(pane: PaneId, handler: () => void): Promise<UnlistenFn> {
  return listen(`pty://exit/${paneKey(pane)}`, () => handler());
}
