// TS mirrors of the Rust wire types (fleetor-core::event / ::pane / ::message).
// These must match the serde output: the event tag is `type` in kebab-case, enums
// are kebab-case, and the backend adds `seq` to every streamed event. Kept in one
// place so a contract drift shows up as a type error, not a silent UI bug.

export type NoticeLevel = "info" | "warn" | "error";

/// A pane's name, exactly as `fleetor_core::pane::PaneId` serializes it — a bare
/// string, so the CLI argument, the DB payload, the event field and this type are
/// all the same thing with no second spelling to keep in sync.
export type PaneId = string;

export const ORCH: PaneId = "orch";

/// The human (WP-07). A participant in the record with **no terminal** — which
/// is the one fact everything else about them follows from: nothing spawns it,
/// nothing kills it, and a message addressed to it is `recorded` rather than
/// `accepted`. See `hasPty`.
export const OPERATOR: PaneId = "operator";

export const WORKER_SLOTS = [1, 2, 3, 4] as const;

export function workerPane(slot: number): PaneId {
  return `worker-${slot}`;
}

/// Every pane — what spawns, what a broadcast reaches, what has a tab. The
/// operator is deliberately not here: it is addressable, not runnable.
export const ROSTER: PaneId[] = [ORCH, ...WORKER_SLOTS.map(workerPane)];

/// Whether there is a terminal behind this name, mirroring
/// `fleetor_core::pane::PaneId::has_pty`.
///
/// **This is the derivation that decides `recorded` vs `accepted`.** It is not
/// stored on the event, because it cannot disagree with itself: a message whose
/// addressee has no pty was never written to one, so `accepted: false` on such
/// a row is the literal truth of that field and not a failure. Rendering it as
/// "undelivered" would report a delivery that was never attempted.
export function hasPty(pane: PaneId): boolean {
  return pane !== OPERATOR;
}

/// The suffix in a pane's event channel names (`pty://output/orch`,
/// `pty://output/2`). Single-sourced here because
/// listening on the wrong name renders nothing and reports no error — there is
/// no failure signal for it.
///
/// The Rust half is `pty.rs::channel_key`, and the two are pinned against each
/// other by `pty.rs`'s own uniqueness test. A worker's key is its bare slot
/// number; every other name is itself.
export function paneKey(pane: PaneId): string {
  const slot = paneSlot(pane);
  return slot === null ? pane : String(slot);
}

export function paneSlot(pane: PaneId): number | null {
  const m = /^worker-(\d+)$/.exec(pane);
  return m ? Number(m[1]) : null;
}

// --- the start gate's harness and model pickers (WP-25 #35) -------------------

/// **Which of four states a harness is in on this machine**, mirroring the words
/// `HarnessOffer::from` in `src-tauri/src/fleet.rs` decides.
///
/// The two lists are pinned against each other by `src-tauri/tests/gate_pickers.rs`,
/// for the reason `views.rs` pins its two: a fifth state added on one side and not
/// the other renders as nothing at all, exactly the way a view missing from the
/// restore list was silently unreachable.
///
/// `unreadable` is deliberately **not** a refusal. A vendor that changed its report
/// format is a working installation the gate could not parse, and disabling a seat
/// on the strength of a parse error is the failure the narrow refusal exists to
/// avoid.
export type HarnessStatus = "logged-in" | "no-credential" | "not-installed" | "unreadable";

/// The two states in which a harness may not take a seat.
///
/// **Disabled, never hidden** — a supported feature must never look unimplemented,
/// so the option stays in the list carrying `reason` beside it.
export const CANNOT_TAKE_A_SEAT: readonly HarnessStatus[] = ["no-credential", "not-installed"];

export function canTakeASeat(harness: HarnessOffer): boolean {
  return !CANNOT_TAKE_A_SEAT.includes(harness.status);
}

/// **The way out of a harness that cannot take a seat** (WP-25 #51).
///
/// Every field is the backend's answer, computed from `HarnessSpec::login` — this
/// file names no command, no variable and no vendor. The card lays out whichever
/// slots are present and switches on nothing, which is what makes a third harness
/// registered tomorrow arrive with its own guidance and no edit here.
///
/// **There is no field for a credential, and there is no control that would fill
/// one.** Each vendor's login writes where that vendor reads — a keychain entry for
/// one, a file inside its own configuration directory for another — so a token
/// pasted into fleetor would land somewhere nobody reads. The operator runs the
/// command; the vendor writes its own credential; Re-check logins picks it up.
export interface LoginHelp {
  /// Why the operator rather than fleetor is the one who has to act.
  sentence: string;
  /// What to type. Null when no command would help — the shape whose fix is a
  /// variable, and the one that is already working.
  command: string | null;
  /// A second step, for a harness whose login is a command inside what `command`
  /// starts rather than a subcommand of it.
  then: string | null;
  /// The environment variable to set, for the shape no command fixes.
  variable: string | null;
}

/// One model a harness would accept, as the vendor names it. The slug goes on the
/// argv; the display name is what a person recognises.
export interface ModelOffer {
  slug: string;
  display_name: string;
}

/// One harness as the gate offers it — the facts that sit beside the model.
export interface HarnessOffer {
  name: string;
  /// Whether this harness may run the orchestrator seat; one that writes into its
  /// checkout may not, since that checkout is the operator's own repository.
  orchestrator: boolean;
  invoked: string;
  status: HarnessStatus;
  /// The account *shape*, never a plan tier — `doctor` reports the shape and the
  /// tier lives inside the stored token (C14 as narrowed by C58).
  account: string | null;
  /// Why this harness cannot take a seat, in the vendor's own words.
  reason: string | null;
  /// **What a passing check does not prove.** Present exactly when this machine
  /// looks logged in, which is the only state where an unqualified green misleads.
  caveat: string | null;
  /// **What to do about it**, where there is something to do. Null when the harness
  /// is logged in, and when it is not installed — there `reason` already carries the
  /// only actionable sentence there is.
  guidance: LoginHelp | null;
  version: string | null;
  /// The provider the vendor resolved — a fact, never a control. There is no
  /// provider picker anywhere.
  provider: string | null;
  /// The vendor's own catalog, in the vendor's order. Empty is an answer: the gate
  /// offers no list and the operator types a name.
  models: ModelOffer[];
  /// Whether the PATH name and the vendor binary behind it agreed.
  readings_agree: boolean;
  resolved: string | null;
}

/// One seat's choice — a harness and the model it *starts* with.
///
/// `model: null` is the seat's own default, the `default (your login)` sentinel.
export interface SeatChoice {
  harness: string;
  model: string | null;
}

/// What the operator picked, for every seat that may carry a choice.
///
/// Five seats. **The two judges are absent and there is no field for them** — a
/// judge running the same harness as the judged is a variable this arc does not
/// introduce, and the absence is structural on both sides of the wire.
/// The gate's pre-fill for one seat and why (D-248).
export interface SeatPick {
  harness: string;
  model: string | null;
  why: string;
}

export interface FleetSeats {
  orch: SeatChoice;
  /// `null` is an `off` seat (D-222), set only by a launch spec.
  workers: (SeatChoice | null)[];
}

// --- what a click will cost, and what would refuse it (WP-25 #36) -------------
//
// Every type below is computed in Rust (`src-tauri/src/fleet.rs`) and rendered
// here. Nothing in this interface re-derives them, and that is the point: the rule
// that disables the button and the rule `fleet_bootstrap` enforces have to be one
// rule, or the fleet refuses a start the gate said was fine — or the reverse, which
// is worse.

/// One seat the fleet will not start with, and why (story 11).
export interface StartRefusal {
  seat: string;
  harness: string;
  /// The vendor's own sentence about this machine — the operator's actionable line.
  reason: string;
}

/// What one harness will actually spend, in one role (story 12, C9).
export interface CostLine {
  /// `orchestrator`, `all 4 worker seats`, `worker seats 1 and 3`.
  seats: string;
  harness: string;
  sentence: string;
}

/// A model the harness's own catalog does not list, and what the seat fell back to
/// (story 14).
export interface ModelFallback {
  seat: string;
  harness: string;
  asked: string;
  fell_back_to: string;
}

/// **What a click will do**, read off the seats that will place.
export interface StartVerdict {
  /// Empty exactly when the fleet may start.
  refusals: StartRefusal[];
  cost: CostLine[];
  fallbacks: ModelFallback[];
  /// **How many seats are about to spend the operator's plan** (C75), as one
  /// sentence, or `null` when none are. A count rather than a flag: fleetor
  /// applies no per-pane budget, so the number is the thing to weigh.
  plan_seats: string | null;
}

/// **The whole of what the start gate renders from.**
///
/// One value, so the pickers and the summary cannot be reading two things: the
/// summary is generated from `seats`, and `seats` is what the backend places
/// against. Since #36 `fleet_set_seats` answers with this same type rather than
/// with the seats alone, so a pick replaces the whole screen with what the backend
/// stored instead of splicing a new selection into an older verdict.
export interface GateState {
  harnesses: HarnessOffer[];
  seats: FleetSeats;
  verdict: StartVerdict;
  /// Which harnesses this machine has a readable operator login for.
  harnesses_with_a_login: string[];
  /// The seats came from `--launch` (D-221): `restore` leaves them alone.
  from_spec: boolean;
}

/// The orchestrator's sentinel, and the one label it wears (M2).
///
/// It is a *seat* default rather than a model name — `null` on the wire — so it
/// keeps reachable exactly the command the orchestrator ran before this picker
/// existed: the operator's own login, naming no model at all.
export const DEFAULT_YOUR_LOGIN = "default (your login)";

/// What the shell knows about a pane. Deliberately not the Rust `PaneState`:
/// the shell learns liveness from its own pty channels (first output → live,
/// exit → dead), and "idle" means it has not been started, which the backend has
/// no name for because an unspawned pane simply is not in its registry.
export type PaneStatus = "idle" | "live" | "dead";

/// `attention::PaneAttention` (WP-35). A pane with no entry has no signal.
export type AttentionState = "working" | "idle" | "quiet" | "rate-limited" | "permission" | "dialog" | "errored" | "exited";

export interface Attention {
  pane: PaneId;
  state: AttentionState;
  /// Quiet only: ms since the last paint, as of the read.
  quiet_ms?: number;
  /// Rate-limited and errored only: the transcript's own error value and text.
  error?: string;
  text?: string;
}

export type AttentionMap = Partial<Record<PaneId, Attention>>;

/// `fleetor_core::task::TaskStatus`. A status is what someone said, never a
/// verified fact, so nothing renders `done` as a tick.
/// `removed` is set by a removal only, never typed as a status.
export type TaskStatus = "planned" | "in-progress" | "done" | "dropped" | "removed";

/// What a goal or task says (`fleetor_core::task::TaskBlock`).
export interface TaskBlock {
  kind: "goal" | "task";
  outcome: string;
  technical?: string[];
  vision?: string[];
  /// Old runs only; an owner now comes from a claim.
  owner?: PaneId | null;
  instructions?: string | null;
  /// The goal this task belongs to, by number.
  parent?: number | null;
  converges_on?: number | null;
  /// When to stop working on it.
  kill?: string;
}

/// One thing that happened to a task (`fleetor_core::task::ChainEntry`).
export type ChainEntry =
  | { entry: "opened"; block: TaskBlock }
  | { entry: "taken-up"; note?: string | null; files?: string[]; approach?: string; out?: string }
  | { entry: "status"; status: TaskStatus; note?: string | null }
  | { entry: "commented"; text: string; tags?: string[] }
  | { entry: "edited"; field: "outcome" | "technical" | "vision"; old: string[]; new: string[] }
  | {
      entry: "released";
      why: string;
      done: string;
      left: string;
      where: string;
      on_behalf_of?: PaneId | null;
      killed?: boolean;
    }
  | {
      entry: "receipt";
      check: string;
      /// `exit 0`, `exit 101`, `killed by a signal`.
      status: string;
      branch?: string | null;
      commit?: string | null;
      uncommitted?: boolean;
      accepted: boolean;
      /// The last lines of the check's output; absent on older receipts.
      tail?: string | null;
    }
  // `reviewer-set` and `reviewed` are history from old runs.
  | { entry: "reviewer-set"; old?: PaneId | null; new: PaneId }
  | { entry: "reviewed"; met: boolean; reason?: string | null; requested: boolean }
  | { entry: "flagged"; reason: string }
  | { entry: "removed"; reason: string }
  | { entry: "restored"; reason?: string | null }
  | { entry: "attached"; old?: number | null; new: number }
  | { entry: "handoff"; built: string; evidence: string[]; open?: string[]; open_tasks?: number[] };

/// A chain entry as it arrives on `fleet://task`: who, when, and in which run
/// and lineage. `seq` is the task store's own, not the run log's.
export type ChainEvent = {
  seq: number;
  type: "chain";
  task: number;
  from: PaneId;
  at: number;
  run: string;
  lineage: string;
  entry: ChainEntry;
};

/// A task operation as the hub takes it (`fleetor_core::wire::TaskAction`),
/// limited to what the operator's controls send.
export type TaskAction =
  | {
      action: "post";
      goal: boolean;
      outcome: string;
      technical: string[];
      vision: string[];
      instructions?: string | null;
      parent?: number | null;
      converges_on?: number | null;
      kill?: string | null;
    }
  | { action: "update"; task: number; status: TaskStatus; note?: string | null }
  | { action: "comment"; task: number; text: string }
  | {
      action: "edit";
      task: number;
      outcome?: string | null;
      technical: string[];
      vision: string[];
      parent?: number | null;
    }
  | { action: "flag"; task: number; reason: string }
  | { action: "remove"; task: number; reason: string }
  | { action: "restore"; task: number; reason?: string | null }
  | { action: "release"; task: number; why: string; done: string; left: string; place: string };

/// The run-log task event as it was before D-100. Nothing writes it; a reopened
/// old run still replays it.
export type LegacyTaskStatus = "planned" | "claimed" | "done" | "dropped";

export interface LegacyTaskBlock {
  outcome: string;
  technical: string[];
  semantic: string[];
  worker: PaneId;
  instructions?: string | null;
  parent?: string | null;
  converges_on?: string | null;
}

export type TaskChange =
  | { change: "posted"; block: LegacyTaskBlock }
  | { change: "updated"; status?: LegacyTaskStatus | null; note?: string | null };

/// The append-only event, discriminated on `type`, each carrying its `seq`.
///
/// Six variants. Three are what `fleetor_core::FleetEvent` had after Phase 5 —
/// the ten that described the headless supervisor went with it — `command` is
/// D-045's, `task` is WP-05's and `handoff` is WP-13's. **The frontend renders an unknown `type` as
/// nothing at all**, so a backend variant that is not mirrored here is invisible
/// rather than broken, which is why this file moves in the same commit as
/// `event.rs`.
export type FleetEvent =
  | {
      seq: number;
      type: "message";
      id: string;
      from: PaneId;
      to: PaneId;
      body: string;
      group?: string | null;
      /// The bytes reached a live pty. **Never** render this as "delivered" —
      /// nothing on this side knows whether the agent read them (L3).
      ///
      /// It is `false` for two entirely different situations, and a renderer
      /// must tell them apart with `hasPty(to)`: a pane that refused (which is
      /// *undelivered*, and carries a `detail`), and the operator, who has no
      /// pty to accept anything (which is *recorded*, and carries none).
      accepted: boolean;
      detail?: string | null;
    }
  | {
      seq: number;
      type: "command";
      id: string;
      from: PaneId;
      to: PaneId;
      /// The slash command as it was typed into the terminal — `/clear`, or
      /// `/compact <what to keep>`. Always one of `ALLOWED_COMMANDS`.
      command: string;
      /// Why the sender decided to send it. Never empty, and never hidden: this
      /// is the reasoning chain the verb exists to keep.
      why: string;
      /// The bytes reached a live pty. **Never** render this as "executed" — the
      /// command may have been queued behind a turn, or landed after unsubmitted
      /// text and been swallowed as prose (`docs/notes/command-channel-notes.md`).
      accepted: boolean;
      detail?: string | null;
    }
  | {
      seq: number;
      type: "task";
      /// The **block's** id, shared by its post and every later update — the key
      /// the board replay folds on.
      task: string;
      /// Who made this claim. The board has no permission system; this field is
      /// the whole of the accountability, so it is never hidden.
      from: PaneId;
      /// When, in epoch ms. On the payload rather than only the DB row, because
      /// this UI replays the board from the event stream and never sees the row.
      at: number;
      change: TaskChange;
    }
  | {
      seq: number;
      type: "handoff";
      id: string;
      /// Who declared it. `orch` in practice — the CLI refuses the verb to
      /// anyone else — but the field is the accountability, not a decoration,
      /// so it is rendered rather than assumed.
      from: PaneId;
      /// What the fleet built, in the operator's own terms.
      built: string;
      /// How anyone could check it. Never empty, and never truncated: this is
      /// the half of the claim the operator can actually act on.
      evidence: string[];
      /// What is unfinished or uncertain. Absent when nothing was named — which
      /// means exactly that, never that nothing is open.
      open?: string[];
    }
  /// A pane moved through its lifecycle. `harness` and `model` are carried on the
  /// spawn and absent on every other transition (WP-25, M24): a run's manifest
  /// records which vendor ran in each seat, and a feed that could not say the same
  /// would be poorer than the archive of itself. `model` stays absent on an
  /// attended seat, which runs the operator's own login.
  | {
      seq: number;
      type: "pane-state";
      pane: PaneId;
      from: string;
      to: string;
      harness?: string;
      /// The harness's own monogram for the rail (#50), off `HarnessSpec::mark`.
      /// **Nothing here derives it**: a mark computed from `harness` would be a
      /// branch written for the registered harnesses, and the third one would
      /// render as nothing on the day it was registered.
      mark?: string;
      model?: string;
    }
  /// orch added a worker seat mid-run (D-247).
  | {
      seq: number;
      type: "seat-added";
      pane: PaneId;
      requested_by: PaneId;
      asked_by?: PaneId;
      reason: string;
      harness: string;
      model?: string;
    }
  /// orch or the operator stopped a worker's process; its seat stays (D-335).
  | { seq: number; type: "seat-suspended"; pane: PaneId; by: PaneId; reason: string }
  /// A suspended seat was let back up; it acts on its next message (D-335).
  | { seq: number; type: "seat-resumed"; pane: PaneId; by: PaneId }
  /// A worker at its usage limit went on as something else, `harness/model` (D-508).
  | { seq: number; type: "seat-moved"; pane: PaneId; by: PaneId; reason: string; from: string; to: string }
  /// Orch's numbered question to the operator, and what became of it (D-516).
  | {
      seq: number;
      type: "ask-opened";
      n: number;
      at: number;
      question: string;
      order: string;
      holds?: number[];
      options?: string[];
      recommend?: string;
    }
  | { seq: number; type: "ask-answered"; n: number; at: number; answer: string; accepted: boolean; detail?: string }
  | { seq: number; type: "ask-done"; n: number; at: number; by: PaneId; settled?: string }
  | { seq: number; type: "ask-dismissed"; n: number; at: number }
  | { seq: number; type: "ask-refused"; from: PaneId; at: number; text: string }
  | { seq: number; type: "pop-up-opened"; n: number; at: number; pane: PaneId; harness: string; dialog: string; subject?: string }
  | { seq: number; type: "pop-up-closed"; n: number; at: number; pane: PaneId; subject?: string }
  | {
      seq: number;
      type: "plan-usage";
      harness: string;
      plan: string | null;
      windows: { label: string; used_percent: number; resets_at_ms: number | null }[];
      reached: boolean;
    }
  | { seq: number; type: "notice"; level: NoticeLevel; text: string };

/// **What a pane was actually placed as**, folded out of its spawn event (#50,
/// M24, C56).
///
/// Every field arrives on the wire. There is no vendor name and no vendor artwork
/// anywhere in this interface, and that is structural rather than a convention kept
/// by hand: `src-tauri/tests/gate_pickers.rs` asserts the pane chrome spells no
/// registered harness's name or program, so a rail that told two harnesses apart
/// with a branch would fail a test rather than reach a screenshot.
///
/// **Absent means unknown, never a default.** A pane that has not spawned has no
/// identity, and the head renders neither a harness nor a mark rather than
/// inventing one — the same rule `GaugeReading` keeps about a figure.
export interface PaneIdentity {
  /// The harness's name, exactly as its `HarnessSpec` spells it.
  harness: string;
  /// Its monogram, for the mission control cards. Absent when the spawn event carried none —
  /// an older run replayed, or a harness that supplies no mark.
  mark?: string;
  /// The model it was pointed at. Absent on an attended seat, which runs the
  /// operator's own login and names no model (M2).
  model?: string;
}

/// What every pane was placed as, by pane. A pane with no entry has not spawned.
export type PaneIdentityMap = Partial<Record<PaneId, PaneIdentity>>;

export type MessageEvent = Extract<FleetEvent, { type: "message" }>;
export type CommandEvent = Extract<FleetEvent, { type: "command" }>;
/// The legacy run-log task event (pre-D-100).
export type TaskEvent = Extract<FleetEvent, { type: "task" }>;

/// What `fleet_tasks` answers: the whole task store and whether it is writable.
export interface TaskSnapshot {
  live: boolean;
  target: string;
  run?: string | null;
  lineage?: string | null;
  events: ChainEvent[];
}

/// What `fleet_task_timeline` answers (WP-38): the entries beside a task's chain.
export type TimelineExtra =
  | { kind: "message"; seq: number; at: number; from: PaneId; to: PaneId; body: string; accepted: boolean }
  | { kind: "commit"; at: number; by: PaneId; hash: string; subject: string; added: number; removed: number }
  | { kind: "actions"; at: number; by: PaneId; harness: string; calls: ActionCall[] | null };

/// One tool call from the owner's transcript; `calls: null` on an entry means the harness's transcript is unreadable.
export interface ActionCall {
  at: number;
  tool: string;
  what: string;
}

/// What `fleet_integration` answers (WP-36): git facts per worker branch.
export interface IntegrationCounts {
  ahead: number;
  behind: number;
}

export type IntegrationPrediction =
  | { state: "clean" }
  | { state: "conflict"; paths: string[] }
  | { state: "unmeasured"; why: string };

export interface IntegrationReceiptFact {
  commit: string;
  known: boolean;
  at_tip: boolean | null;
  in_integration: boolean | null;
}

export interface IntegrationBranch {
  slot: number;
  branch: string;
  exists: boolean;
  tip: string | null;
  vs_trunk: IntegrationCounts | null;
  vs_integration: IntegrationCounts | null;
  in_integration: boolean | null;
  receipt: IntegrationReceiptFact | null;
  prediction: IntegrationPrediction | null;
}

export interface IntegrationRef {
  name: string;
  tip: string;
}

export interface IntegrationRead {
  session: string;
  worktree: string;
  git: boolean;
  trunk: IntegrationRef | null;
  detached: boolean;
  trunk_fallback: boolean;
  integration: IntegrationRef | null;
  integration_vs_trunk: IntegrationCounts | null;
  trunk_merge: IntegrationPrediction | null;
  rows: IntegrationBranch[];
}

/// What `fleet_stage_git` answers per receipt commit (D-201).
export interface StageFact {
  commit: string;
  known: boolean;
  in_integration: boolean | null;
  in_trunk: boolean | null;
  integration_at?: number | null;
  trunk_at?: number | null;
}

export function isMessage(event: FleetEvent): event is MessageEvent {
  return event.type === "message";
}

export function isCommand(event: FleetEvent): event is CommandEvent {
  return event.type === "command";
}

export function isTask(event: FleetEvent): event is TaskEvent {
  return event.type === "task";
}

export interface BootSnapshot {
  latest_seq: number;
  /// Worker slots with no live seat (D-222): never spawned.
  off: PaneId[];
  /// orch, then every live worker in slot order.
  seats: string[];
  /// Live seats suspended now (D-335): mounted, never spawned.
  suspended?: PaneId[];
}

/// The live fleet after a webview reload: its seats and its log so far, oldest first.
export interface Reattach extends BootSnapshot {
  events: FleetEvent[];
}

/// One archived run, mirroring `src-tauri::runs::RunRecord` (WP-11, D-058).
///
/// Every field except `label` is derived from the run's own log and would come
/// back identically if the index were deleted; `label` is the only thing a human
/// authored, which is the whole reason the index file exists.
///
/// `started_ms` / `ended_ms` are the log's first and last timestamps, so they
/// are absent for a run whose log is empty — a start-then-quit. Rendering
/// `null` as an epoch date would date every empty run to 1970.
export interface RunRecord {
  id: string;
  /// fleetor's clone the run's fleet lived in (D-362); absent before it (D-447).
  clone?: string;
  label: string;
  target?: string;
  started_ms?: number;
  ended_ms?: number;
  events: number;
  messages: number;
  tasks: number;
  bytes: number;
  /// Worker session transcripts archived with the run. `orch` contributes one
  /// too, since WP-14 gave it a fleet-owned config dir.
  transcripts: number;
  /// Which `pane-config/<id>/` this run's seats live in (WP-27, R4) — its own id
  /// for a fresh run, the lineage root's for a reopened one. Absent on a run
  /// archived before WP-27, which is one reason it cannot be reopened.
  sessions?: string;
  /// The run this one was reopened from (R1).
  parent?: string;
  /// How many times this lineage has been reopened. Derived from `parent` links
  /// at list time, never stored — so it cannot drift from the archives.
  ///
  /// It is also what explains the row's totals: `messages` spans the whole
  /// lineage, because a reopened run's log opens as a copy of its parent's (R1).
  reopened: number;
  /// Why this run cannot be reopened, if it cannot (R8, R10) — a sentence naming
  /// the seat or the harness responsible. Absent means it opens.
  cannot_reopen?: string;
  /// Where the run is on its way into History (D-099). One row keeps its id
  /// through all three.
  state: RunState;
  /// The operator's Land of this run, when there was one (D-456).
  landed?: Landed;
}

/// What a Land merged, from the run's `landed.json` (D-456).
export type Landed = { into: string; before: string; after: string; commits: number; at_ms: number };

export type RunState = "running" | "archiving" | "archived";

/// The live fleet configuration: what a click will actually run, and where.
export interface FleetConfig {
  target: string;
  target_path: string;
  branch: string;
  lead_model: string;
  gate: string;
  /// Uncommitted changes the fleet's clone will not carry (D-362).
  dirty: number;
  head: string | null;
  /// Whether Start must first make a repository or a commit there (D-504).
  repo: "ready" | "none" | "empty";
  /// The folder picked, when the fleet works on the whole repository around it (D-504).
  part: string | null;
}

/// A read-only estimate of how much of a pane's context window is in use,
/// mirroring `fleetor_core::pane::ContextGauge` (WP-04). Present only when
/// something has actually sampled the pane's transcript — see `PaneEntry`.
export interface ContextGauge {
  used_tokens: number;
  window_tokens: number;
  /// Pre-divided on the Rust side so this UI and the `fleet` CLI never round
  /// a percent differently.
  pct: number;
}

/// What this pane's rail has to say about its context, as four distinct
/// answers rather than a gauge-or-nothing (#48).
///
/// **Absence was three different facts wearing one costume.** Before this,
/// the map held `ContextGauge | undefined` and every consumer guarded on bare
/// truthiness, so a pane whose usage *could not be read* rendered exactly what
/// a pane nobody had asked about yet rendered, which is exactly what the
/// orchestrator — which has no gauge by construction — rendered: nothing. The
/// rule that predates this arc is that an unavailable gauge **says**
/// unavailable (D-054, M22, C12), and silence does not say it: it is
/// indistinguishable from "nothing to report", which is what a healthy idle
/// pane looks like too.
///
/// Nothing here is synthesized. `unavailable` carries no number and none is
/// computed for it — `Option::None` on the Rust side still means unavailable,
/// never zero (C24, C65).
export type GaugeReading =
  /// The backend answered with a figure it read off the pane's own vendor.
  | { kind: "sampled"; gauge: ContextGauge }
  /// The backend answered *about this pane* and had no figure: `context: None`
  /// on its roster row. The same state the CLI renders as `—`.
  | { kind: "unavailable" }
  /// Nothing has answered about this pane yet — the fleet is not polling, or
  /// the first poll has not landed. Distinct from `unavailable`, because
  /// "not asked yet" and "asked, no reading" are different facts and the
  /// operator can act on only one of them (wait vs. don't trust the rail).
  | { kind: "pending" }
  /// This pane has no gauge to be unavailable — the orchestrator, whose
  /// transcript is the operator's own and deliberately out of scope (WP-04).
  /// Renders nothing at all, which is the one place silence is honest.
  | { kind: "out-of-scope" };

/// The reading for a pane nothing has answered about yet. Exported so a
/// consumer holding `undefined` resolves it through one shared constant
/// instead of each deciding for itself what absence meant.
export const PENDING: GaugeReading = { kind: "pending" };

/// The orchestrator's reading, which is not a reading. Held here beside the
/// others so the one pane that legitimately shows nothing says so in the same
/// vocabulary as the panes that show something.
export const OUT_OF_SCOPE: GaugeReading = { kind: "out-of-scope" };

/// The backend's own lifecycle state for a pane, exactly as
/// `fleetor_core::pane::PaneState` serializes it — **not** the same set as
/// `PaneStatus` above, which the shell derives from its own pty channels and
/// which has an `"idle"` this one does not. `fleet roster`'s payload only, so
/// far; the band still gets liveness from the pty stream, not this.
///
/// `"present"` is the operator's, and only ever the operator's (WP-07): there
/// is no process, so none of the other three can be true of them. A borrowed
/// `"live"` would be the roster's version of rendering `accepted` for a message
/// no pty received.
export type RosterPaneState = "spawning" | "live" | "dead" | "present";

/// One `fleet roster` row, mirroring `fleetor_core::pane::PaneEntry`.
/// `context` is `undefined` whenever the backend's JSON omitted the key —
/// **never render a missing field as zero.** An unsampled pane (every pane at
/// spawn; the orchestrator, always) means *unknown*, not "definitely empty."
export interface PaneEntry {
  pane: PaneId;
  state: RosterPaneState;
  context?: ContextGauge;
}

/// One seat's tokens in the live run, on one harness (D-495). Mirrors `SeatTokens`.
export interface SeatTokens {
  pane: PaneId;
  harness: string;
  model: string | null;
  tokens: { input: number; cached: number; output: number };
  unread: string | null;
}

// --- Scoreboard · Setups (WP-38, D-204, D-205) --------------------------------
//
// Mirrors `src-tauri::scoreboard::SetupsView`. Intervals are Wilson 95%, in percent,
// present only from n = 5.

export interface SetupInterval {
  pct: number;
  lo: number;
  hi: number;
}

export interface SetupMeasure {
  k: number;
  n: number;
  interval: SetupInterval | null;
}

export interface SetupRow {
  role: "orch" | "worker";
  harness: string | null;
  model: string | null;
  n: number;
  /// Runs the setup was credited a task or goal in.
  runs: number;
  /// n has reached the small-sample threshold.
  enough: boolean;
  /// Orch rows: goals met over goals opened.
  confirmed: SetupMeasure;
  /// `null` on an orch row.
  rework: SetupMeasure | null;
  interventions: SetupInterventions;
  cost: SetupCost;
  /// Median milliseconds from taken up to accepted; null when nothing was confirmed.
  median_ms: number | null;
}

/// The operator's messages, comments and flags at a setup's seats or tasks; `k` of
/// `n` tasks (goals for orch) were touched.
export interface SetupInterventions {
  total: number;
  per_task: number;
  k: number;
  n: number;
}

export type SetupCost =
  | { state: "priced"; usd: number }
  | { state: "tokens-only" }
  | { state: "not-comparable" }
  | { state: "not-available" };

export interface SetupsView {
  rows: SetupRow[];
  /// Every repo any run was against, whatever the filter.
  repos: string[];
  /// Worker tasks across all rows.
  tasks: number;
  /// Set only when every worker row with enough tasks overlaps on confirmed.
  overlap: { setups: number; lo: number; hi: number } | null;
  lineages: number;
  errors: { run: string; what: string }[];
}

// --- Scoreboard · Teams (WP-38, D-204) ------------------------------------------
//
// Mirrors `src-tauri::scoreboard::TeamsView`: one row per fleet composition.

export interface TeamRow {
  name: string;
  seats: number;
  runs: number;
  n: number;
  enough: boolean;
  confirmed: SetupMeasure;
  rework: SetupMeasure;
  interventions: SetupInterventions;
  cost: SetupCost;
}

export interface TeamsView {
  rows: TeamRow[];
  tasks: number;
  repos: string[];
  lineages: number;
  errors: { run: string; what: string }[];
}

// --- Scoreboard · a setup's drill-in (WP-38, D-204, D-205) --------------------
//
// Mirrors `fleetor_core::scoreboard::SetupDetail`.

export type SetupTaskOutcome =
  | "confirmed"
  | "confirmed-after-rework"
  | "needed-rework"
  | "dropped"
  | "goal-met"
  | "open";

export interface SetupTaskLine {
  task: number;
  title: string;
  outcome: SetupTaskOutcome;
  run: string;
  /// A task of the live fleet, which the Tasks view can open.
  open_in_app: boolean;
}

export type SetupSurvival = { state: "collecting" } | { state: "reached"; k: number; n: number };

export interface SetupContext {
  tasks: number;
  messages: number;
  messages_per_task: number;
  clears_compacts: number;
  clears_compacts_per_task: number;
  survival: SetupSurvival;
}

export type SetupGuardrail =
  | { state: "not-available" }
  | {
      state: "read";
      blocks: number;
      tasks: number;
      latest: { task: number | null; what: string; at_ms: number } | null;
    };

export type SetupAvailability =
  | { state: "collecting" }
  | {
      state: "read";
      rate_limited_ms: number;
      errored_ms: number;
      exited: number;
      runs: number;
      share: number | null;
    };

export interface SetupPairing {
  task: number;
  title: string;
  this: string;
  other: string;
  this_what: string;
  other_what: string;
}

export interface SetupDetail {
  n: number;
  /// Newest first.
  tasks: SetupTaskLine[];
  context: SetupContext;
  guardrail: SetupGuardrail;
  availability: SetupAvailability;
  head_to_head: SetupPairing[];
}

export interface RunCounts {
  done: number;
  open: number;
  dropped: number;
  receipts_passed: number;
}

/// Home's last-run card and Continue's seed, mirroring `continuing::RunCard` (D-445).
export interface RunCard {
  id: string;
  label: string;
  goal?: string | null;
  target?: string | null;
  started_ms?: number | null;
  ended_ms?: number | null;
  reopened: number;
  handoff?: string | null;
  counts: RunCounts;
  open_tasks: {
    number: number;
    outcome: string;
    status: string;
    owner?: string | null;
    last_receipt?: string | null;
  }[];
  seats: { pane: string; harness: string; model?: string | null }[];
  findings: string[];
  cannot_reopen?: string | null;
  /// Oldest first.
  sittings?: Sitting[];
}

/// One sitting of a lineage, mirroring `continuing::Sitting`.
export interface Sitting {
  id: string;
  started_ms?: number | null;
  ended_ms?: number | null;
  seats: string[];
  accepted: string[];
  left_open: string[];
  /// Commits its Land merged (D-456).
  landed?: number | null;
}

/// What deleting a row removes and keeps, mirroring `lineage::DeletePlan` (D-446).
export interface DeletePlan {
  sittings: number;
  worktrees: number;
  branches: number;
  repo?: string | null;
  kept: { name: string; why: string }[];
}
