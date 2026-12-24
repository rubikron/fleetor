// The Tasks view: goals, the tasks cut from them, and each one's chain (D-100).
//
// Folded from the task store's chain entries in `fleet/board.ts`. A status is
// what someone said, so nothing here renders a tick or a progress bar; a goal's
// tasks are counted by status as text. The list, a task page and the new task
// form each take the whole view (D-121).

import { useEffect, useMemo, useState } from "react";
import { fetchTaskTimeline } from "../fleet/api";
import { byGoal, flaggers, replayBoard, type TaskRecord } from "../fleet/board";
import { NEVER_TAKEN_UP_MS, assignedAt, elapsed, evidence, monitorFlags } from "../fleet/flags";
import { ago, inFlight, isStale, landedThisRun, lastActivity, nowList, staleText } from "../fleet/now";
import { declaredFiles, overlapsFor } from "../fleet/overlap";
import { useStageGit, type StageGit } from "../fleet/stages";
import { paneSlot, workerPane, type ChainEvent, type PaneId, type PaneIdentityMap, type StageFact, type TaskStatus, type TimelineExtra } from "../fleet/types";
import type { TaskStoreInfo } from "../fleet/useFleet";
import { NewForm } from "./TaskForm";
import { TaskPage, type Mode } from "./TaskPage";
import { Chips, NEEDS_FLEET, StageStrip, Status, carriedFrom, clock, earlier, isOpen, runStarts, summary, tagged, useNow, type TaskOps } from "./taskKit";

export { summary, useNow, type TaskOps };

function useTimelineExtras(task: number | null, entries: number, on: boolean, active: boolean, initial: TimelineExtra[]): TimelineExtra[] {
  const [extras, setExtras] = useState<TimelineExtra[]>(initial);
  useEffect(() => {
    if (task === null || !on) return setExtras([]);
    if (!active) return;
    let stale = false;
    let busy = false;
    const load = () => {
      if (busy) return;
      busy = true;
      fetchTaskTimeline(task)
        .then(
          (found) => !stale && setExtras(found),
          () => !stale && setExtras([]),
        )
        .finally(() => (busy = false));
    };
    load();
    const timer = setInterval(load, 5000);
    return () => {
      stale = true;
      clearInterval(timer);
    };
  }, [task, entries, on, active]);
  return extras;
}

/// The list's tabs. `all` leaves out removed tasks, which show only under `removed`.
export type TaskFilter = "open" | "closed" | "all" | "removed";
const IN_TAB: Record<TaskFilter, (status: TaskStatus) => boolean> = {
  open: (s) => s === "planned" || s === "in-progress",
  closed: (s) => s === "done" || s === "dropped",
  all: (s) => s !== "removed",
  removed: (s) => s === "removed",
};
const TABS: [TaskFilter, string][] = [
  ["open", "Open"],
  ["closed", "Closed"],
  ["all", "All"],
  ["removed", "Removed"],
];

/// `any`, `unowned`, or a pane.
export type OwnerFilter = "any" | "unowned" | PaneId;
/// One chip per worker that owns a task here, so any seat count fits (D-247).
/// The selected worker keeps its chip after its last task moves on.
function ownerOptions(board: TaskRecord[], selected: OwnerFilter): [OwnerFilter, string][] {
  const slots = new Set<number>();
  for (const pane of [...board.map((r) => r.owner?.pane), selected]) {
    const slot = pane ? paneSlot(pane as PaneId) : null;
    if (slot !== null) slots.add(slot);
  }
  const workers = [...slots].sort((a, b) => a - b).map(workerPane);
  return [
    ["any", "anyone"],
    ["unowned", "unowned"],
    ["orch", "orch"],
    ...workers.map((p): [OwnerFilter, string] => [p, p]),
    ["operator", "operator"],
  ];
}

/// `this` keeps what has an entry from the live run.
export type RunFilter = "any" | "this";

const STATUSES: TaskStatus[] = ["planned", "in-progress", "done", "dropped"];

function counts(tasks: TaskRecord[], goal: boolean): string {
  const live = tasks.filter((t) => t.status !== "removed");
  const noun = goal ? "sub-task" : "task";
  const head = `${live.length} ${noun}${live.length === 1 ? "" : "s"}`;
  if (!goal || live.length === 0) return head;
  return [
    head,
    ...STATUSES.map((status) => [live.filter((t) => t.status === status).length, status] as const)
      .filter(([n]) => n > 0)
      .map(([n, status]) => `${n} ${status}`),
  ].join(" · ");
}

/// The row's second line: the latest entry, and an earlier release while it matters.
function Latest({ record }: { record: TaskRecord }) {
  const { chain } = record;
  const latest = chain[chain.length - 1];
  const release = [...chain].reverse().find((e) => e.entry.entry === "released");
  const clip = (text: string) => (text.length > 80 ? `${text.slice(0, 79)}…` : text);
  const quote = (e: ChainEvent) => (e.entry.entry === "released" ? `: "${clip(e.entry.why)}"` : "");
  const what = latest.entry.entry === "commented" ? `commented: "${clip(tagged(latest.entry.text, latest.entry.tags))}"` : summary(latest) + quote(latest);
  return (
    <span className="task-row__latest">
      {latest.from} {what} · {clock(latest.at)}
      {release && release !== latest && isOpen(record) && (
        <>
          {"  ·  "}earlier, {release.from} released it{quote(release)}
        </>
      )}
    </span>
  );
}

type Tone = "wait";
type Signal = { key: string; text: string; cls: string; tone?: Tone };

const WAIT = "pill pill--wait";

/// The last tag on the latest tagged comment.
function latestTag(record: TaskRecord): string | null {
  for (let i = record.chain.length - 1; i >= 0; i--) {
    const { entry } = record.chain[i];
    if (entry.entry === "commented" && entry.tags?.length) return entry.tags[entry.tags.length - 1];
  }
  return null;
}

/// Who else's open claim meets this task's declared files.
function overlapText(record: TaskRecord, board: TaskRecord[], store: TaskStoreInfo | null): string | null {
  const { owner, status } = record;
  if (status !== "in-progress" || !owner || owner.lineage !== store?.lineage) return null;
  const hits = overlapsFor(board, owner.pane, store.lineage, declaredFiles(record));
  return hits.length === 0 ? null : `overlaps ${hits.map((o) => `#${o.task} ${o.owner}`).join(", ")}`;
}

function Files({ record }: { record: TaskRecord }) {
  const files = declaredFiles(record);
  return files.length === 0 ? null : <span className="task-row__files mono">{files.join(" · ")}</span>;
}

/// What a row says about its task; gold needs awareness, the rest is ink.
function signalsOf(record: TaskRecord, board: TaskRecord[], now: number, store: TaskStoreInfo | null): Signal[] {
  const comments = record.chain.filter((e) => e.entry.entry === "commented").length;
  const { receipt } = evidence(record);
  const flagged = flaggers(record);
  const assigned = assignedAt(record, store?.lineage);
  const waited = assigned === null ? null : now - assigned;
  const late = waited !== null && waited >= NEVER_TAKEN_UP_MS;
  // The elapsed time on the row is how "never taken up" shows.
  const flags = monitorFlags(record, board, now, store?.lineage).filter((flag) => flag.kind !== "never-taken-up");
  const out: Signal[] = [];
  const overlap = overlapText(record, board, store);
  if (overlap) out.push({ key: "overlap", cls: "task-row__sig task-row__overlap", text: overlap });
  if (comments > 0) out.push({ key: "comments", cls: "task-row__sig", text: `${comments} comment${comments === 1 ? "" : "s"}` });
  if (waited !== null) {
    const tone = late ? ("wait" as const) : undefined;
    out.push({
      key: "waiting",
      cls: `task-row__sig${late ? ` ${WAIT}` : ""} task-row__waiting ${late ? "is-late" : ""}`,
      text: `assigned ${elapsed(waited)} ago, not taken up`,
      tone,
    });
  }
  if (receipt) {
    const failed = receipt.status === "exit 0" ? "" : " is-failed";
    out.push({ key: "receipt", cls: `task-row__sig task-row__receipt${failed}`, text: receipt.status });
  } else if (record.block.kind === "task" && record.status === "in-progress") {
    out.push({ key: "no-receipt", cls: "task-row__sig", text: "no receipt" });
  }
  if (flagged > 0) {
    out.push({ key: "flagged", cls: `task-row__sig ${WAIT} task-row__flagged`, text: `flagged by ${flagged}`, tone: "wait" });
  }
  for (const flag of flags) out.push({ key: flag.kind, cls: `${WAIT} task-flag`, text: flag.text, tone: "wait" });
  const tag = latestTag(record);
  if (tag) out.push({ key: "tag", cls: "task-row__sig task-row__tag", text: tag });
  // awareness reads first, then the receipt, then the rest
  const aware = (s: Signal) => s.tone === "wait" || s.key === "overlap";
  return [...out.filter(aware), ...out.filter((s) => !aware(s))];
}

/// The row's left edge: gold for awareness.
const edgeOf = (signals: Signal[]): string => (signals.some((s) => s.tone === "wait") ? "rowedge rowedge--warm" : "");

function Signals({ signals }: { signals: Signal[] }) {
  return (
    <span className="task-row__signals">
      {signals.map(({ key, cls, text }) => (
        <span key={key} className={cls}>
          {text}
        </span>
      ))}
    </span>
  );
}

type RowProps = {
  record: TaskRecord;
  store: TaskStoreInfo | null;
  board: TaskRecord[];
  now: number;
  starts: Map<string, number>;
  git: StageGit;
  onOpen: (number: number) => void;
};

function Row({ record, store, board, now, starts, git, onOpen }: RowProps) {
  const carried = carriedFrom(record, store, starts);
  const signals = signalsOf(record, board, now, store);
  const edge = edgeOf(signals);
  return (
    <button type="button" className={edge ? `task-row ${edge}` : "task-row"} onClick={() => onOpen(record.number)}>
      <span className="mono task-row__number">#{record.number}</span>
      <span className="task-row__main">
        <span className="task-row__outcome">{record.block.outcome}</span>
        {carried && <span className="task-carried"> · {carried}</span>}
        <Latest record={record} />
      </span>
      <span className="task-row__owner">
        {record.owner ? <span className="task-row__who">{record.owner.pane}</span> : <span className="task-owner--none">unowned</span>}
      </span>
      <Signals signals={signals} />
      <Files record={record} />
      <span className="task-row__stage">
        {record.status === "removed" ? <Status status="removed" /> : <StageStrip record={record} git={git} />}
      </span>
    </button>
  );
}

/// The last entry as a sentence, for a Now row.
function sentence(event: ChainEvent): string {
  const { entry } = event;
  const clip = (text: string) => (text.length > 80 ? `${text.slice(0, 79)}…` : text);
  if (entry.entry === "receipt") return "sent a receipt";
  if (entry.entry === "commented") return `commented: "${clip(tagged(entry.text, entry.tags))}"`;
  return summary(event);
}

/// What a Now row's right column shows: the alert pills, then the facts in ink.
function nowSignals(record: TaskRecord, board: TaskRecord[], now: number, store: TaskStoreInfo | null): Signal[] {
  const all = signalsOf(record, board, now, store);
  const alerts: Signal[] = [
    ...(isStale(record, now) ? [{ key: "stale", cls: WAIT, text: staleText(record, now), tone: "wait" as const }] : []),
    ...all.filter((s) => s.tone),
  ];
  return [...alerts, ...["overlap", "receipt", "tag"].flatMap((k) => all.filter((s) => s.key === k))];
}

function NowRow({ record, store, board, now, git, panes, onOpen }: RowProps & { panes: PaneIdentityMap }) {
  const signals = nowSignals(record, board, now, store);
  const edge = edgeOf(signals);
  const latest = record.chain[record.chain.length - 1];
  const goal = board.find((r) => r.number === record.block.parent && r.block.kind === "goal");
  const seat = record.owner?.pane;
  const identity = seat ? panes[seat] : undefined;
  return (
    <button type="button" className={`task-row task-row--now${edge ? ` ${edge}` : ""}`} onClick={() => onOpen(record.number)}>
      <span className="mono task-row__number">#{record.number}</span>
      <span className="task-row__main">
        <span className="task-row__outcome">{record.block.outcome}</span>
        <span className="task-row__latest">
          {goal && `#${goal.number} ${goal.block.outcome} · `}
          {latest.from} {sentence(latest)} · {ago(now - lastActivity(record))}
        </span>
      </span>
      <span className="task-row__owner">
        {seat ? <span className="task-row__who">{seat}</span> : <span className="task-owner--none">unowned</span>}
        {identity && <small className="task-row__seat">{[identity.harness, identity.model].filter(Boolean).join(" · ")}</small>}
      </span>
      <Signals signals={signals} />
      <Files record={record} />
      <span className="task-row__stage">
        <StageStrip record={record} git={git} />
      </span>
    </button>
  );
}

/// A goal as its group's header, still a way into its page.
function GoalHead({ record, tasks, ...rest }: RowProps & { tasks: TaskRecord[] }) {
  const { store, board, now, onOpen } = rest;
  return (
    <button type="button" className="task-row task-row--goal" onClick={() => onOpen(record.number)}>
      <span className="mono task-row__number">#{record.number}</span>
      <span className="task-row__goal">
        <strong>Goal: {record.block.outcome}</strong>
        <span className="task-row__counts">{counts(tasks, true)}</span>
        {record.status !== "planned" && <Status status={record.status} />}
      </span>
      <Signals signals={signalsOf(record, board, now, store)} />
    </button>
  );
}

export function TaskBoard({
  chain,
  store,
  ops = null,
  initialOpen = null,
  initialForm = null,
  initialEdit = false,
  initialRelease = false,
  initialFilter = "open",
  initialOwner = "any",
  initialExtras = [],
  initialRun = "any",
  initialMode = null,
  now: fixedNow,
  stageFacts,
  panes = {},
  initialTab = "now",
  openRequest = null,
  active = true,
}: {
  chain: ChainEvent[];
  store: TaskStoreInfo | null;
  ops?: TaskOps | null;
  /// What starts open; the render probe uses these.
  initialOpen?: number | null;
  initialForm?: "goal" | "task" | null;
  initialEdit?: boolean;
  initialRelease?: boolean;
  initialFilter?: TaskFilter;
  initialOwner?: OwnerFilter;
  initialRun?: RunFilter;
  initialExtras?: TimelineExtra[];
  initialMode?: "flag" | "remove" | null;
  /// The clock, fixed; the render probe passes one.
  now?: number;
  /// The receipt commits' git facts, given; the render probe passes them.
  stageFacts?: StageFact[];
  /// What each pane was placed as, for a Now row's harness and model.
  panes?: PaneIdentityMap;
  initialTab?: "now" | "goal";
  /// Whether Tasks is the view on screen; its polls pause while it is hidden.
  active?: boolean;
  /// A task another view asked to open; the nonce lets the same task be asked twice.
  openRequest?: { number: number; nonce: number } | null;
}) {
  const now = useNow(fixedNow);
  // With no fleet running, no tasks are shown (D-117).
  const idle = !!store && !store.live;
  const events = useMemo(() => (idle ? [] : chain), [idle, chain]);
  const board = useMemo(() => replayBoard(events), [events]);
  const starts = useMemo(() => runStarts(events), [events]);
  const groups = useMemo(() => byGoal(board), [board]);
  const git = useStageGit(board, stageFacts, active);
  const [open, setOpen] = useState<number | null>(initialOpen);
  useEffect(() => {
    if (openRequest) setOpen(openRequest.number);
  }, [openRequest]);
  const shown = board.find((r) => r.number === open);
  const extras = useTimelineExtras(shown?.number ?? null, shown?.chain.length ?? 0, !!store?.live, active, initialExtras);
  const [form, setForm] = useState<"goal" | "task" | null>(initialForm);
  const [filter, setFilter] = useState<TaskFilter>(initialFilter);
  const [owner, setOwner] = useState<OwnerFilter>(initialOwner);
  const [tab, setTab] = useState<"now" | "goal">(initialTab);
  const [nowOwner, setNowOwner] = useState<OwnerFilter>("any");
  const thisRun = store?.live ? store.run : null;
  const [runFilter, setRunFilter] = useState<RunFilter>(initialRun);
  const byRun = runFilter === "this" && !!thisRun;

  const tasks = board.filter((r) => r.block.kind === "task");
  const tally = (tab: TaskFilter) => tasks.filter((t) => IN_TAB[tab](t.status)).length;
  const touched = (r: TaskRecord) => !byRun || r.chain.some((e) => e.run === thisRun);
  const matches = (r: TaskRecord) =>
    IN_TAB[filter](r.status) &&
    touched(r) &&
    (owner === "any" || (owner === "unowned" ? !r.owner : r.owner?.pane === owner));
  // A goal heads its group while any of its tasks is shown, and its counts
  // still cover all of them; a goal with no tasks stands on its own status.
  const visible = groups
    .map((group) => ({ ...group, shown: group.tasks.filter(matches) }))
    .filter(({ goal, tasks, shown }) =>
      shown.length > 0 ||
      (!!goal && owner === "any" && touched(goal) && IN_TAB[filter](goal.status) &&
        (filter === "removed" || tasks.every((t) => t.status === "removed"))),
    );
  // Writes go only through the hub, so with no fleet every control is off.
  const writable = !!store?.live && !!ops;
  const why = writable ? undefined : NEEDS_FLEET;
  const goals = board.filter((r) => r.block.kind === "goal");
  const carried = board.filter((r) => isOpen(r) && earlier(r, store)).length;
  const narrowed = owner !== "any" || byRun;
  const rowProps = { store, board, now, starts, git, onOpen: setOpen };
  const flying = nowList(board, nowOwner);
  const landed = landedThisRun(board, thisRun);
  const openLanded = () => {
    setTab("goal");
    setFilter("closed");
    setOwner("any");
    setRunFilter("this");
  };

  if (form && ops && writable) {
    return (
      <div className="events-view tasks-view">
        <NewForm
          key={form}
          kind={form}
          goals={goals.filter((g) => g.status !== "removed")}
          ops={ops}
          onCancel={() => setForm(null)}
          onDone={(number) => {
            setForm(null);
            setOpen(number);
          }}
        />
      </div>
    );
  }

  if (shown) {
    return (
      <div className="events-view tasks-view">
        <TaskPage
          key={shown.number}
          record={shown}
          extras={extras}
          panes={panes}
          store={store}
          board={board}
          now={now}
          starts={starts}
          git={git}
          ops={ops}
          writable={writable}
          start={(initialEdit ? "edit" : initialRelease ? "release" : initialMode) as Mode}
          onNavigate={setOpen}
        />
      </div>
    );
  }

  return (
    <div className="events-view tasks-view tasks-view--list">
      <div className="tasks__head">
        {board.length > 0 && (
          <span className="task-tabs task-tabs--view" role="group" aria-label="Tasks view">
            {(
              [
                ["now", "Now", inFlight(board).length],
                ["goal", "By goal", tally("all")],
              ] as const
            ).map(([key, label, n]) => (
              <button key={key} type="button" className={`task-tab ${tab === key ? "is-on" : ""}`} aria-pressed={tab === key} onClick={() => setTab(key)}>
                {label}
                <span className="mono task-tab__n">{n}</span>
              </button>
            ))}
          </span>
        )}
        {board.length > 0 && tab === "goal" && (
          <span className="task-tabs" role="group" aria-label="filter tasks by status">
            {TABS.filter(([tab]) => tab !== "removed" || tally("removed") > 0).map(([tab, label]) => (
              <button
                key={tab}
                type="button"
                className={`task-tab ${filter === tab ? "is-on" : ""}`}
                aria-pressed={filter === tab}
                onClick={() => setFilter(tab)}
              >
                {`${label} ${tally(tab)}`}
              </button>
            ))}
          </span>
        )}
        <span className="tasks__acts">
          <button type="button" className="task-btn" disabled={!writable} title={why} onClick={() => setForm("goal")}>
            New goal
          </button>
          <button type="button" className="task-btn" disabled={!writable} title={why} onClick={() => setForm("task")}>
            New task
          </button>
        </span>
      </div>
      {idle ? (
        <div className="tasks__empty">no fleet running · start one to see this repo's tasks</div>
      ) : board.length === 0 ? (
        <div className="tasks__empty">
          No goals or tasks for this repository yet. Once the vision is confirmed, the orchestrator records it with{" "}
          <span className="mono">fleet task post --goal</span> and cuts tasks under it.
        </div>
      ) : tab === "now" ? (
        <div className="tasks">
          <div className="tasks__filters">
            <span className="tasks__filter">
              <span className="tasks__filter-label">Owner</span>
              <Chips label="filter tasks by owner" options={ownerOptions(board, nowOwner)} value={nowOwner} onChange={setNowOwner} dashed="unowned" />
            </span>
          </div>
          {flying.length === 0 ? (
            inFlight(board).length === 0 ? (
              <div className="tasks__none">
                <strong>nothing in flight</strong>
                every task is closed or not yet taken up
              </div>
            ) : (
              <div className="tasks__empty">No matching tasks.</div>
            )
          ) : (
            <div className="tasks__now">
              {flying.map((task) => (
                <NowRow key={task.number} record={task} panes={panes} {...rowProps} />
              ))}
            </div>
          )}
          {!!thisRun && (
            <button type="button" className="tasks__landed" onClick={openLanded}>
              landed this run ({landed}) ›
            </button>
          )}
        </div>
      ) : (
        <div className="tasks">
          <div className="tasks__filters">
            <span className="tasks__filter">
              <span className="tasks__filter-label">Owner</span>
              <Chips label="filter tasks by owner" options={ownerOptions(board, owner)} value={owner} onChange={setOwner} dashed="unowned" />
            </span>
            {thisRun && (
              <span className="tasks__filter">
                <span className="tasks__filter-label">Run</span>
                <Chips
                  label="filter tasks by run"
                  options={[
                    ["any", "any run"],
                    ["this", "this run"],
                  ]}
                  value={runFilter}
                  onChange={setRunFilter}
                />
              </span>
            )}
          </div>
          {carried > 0 && (
            <div className="tasks__carried">
              <strong>Carried over</strong> {carried} open task{carried === 1 ? "" : "s"} owned by an earlier run.
              Their owners are gone, so they are available to take up.
            </div>
          )}
          {visible.length === 0 && (
            <div className="tasks__empty">No {narrowed ? "matching" : TABS.find(([t]) => t === filter)![1].toLowerCase()} tasks.</div>
          )}
          {visible.map(({ goal, tasks, shown: matching }) => (
            <section key={goal?.number ?? "none"} className="tasks__group">
              {goal ? (
                <GoalHead record={goal} tasks={tasks} {...rowProps} />
              ) : (
                <div className="tasks__no-goal">
                  <strong>No goal</strong>
                  <span className="task-row__counts">{counts(tasks, false)}</span>
                </div>
              )}
              {matching.map((task) => (
                <Row key={task.number} record={task} {...rowProps} />
              ))}
            </section>
          ))}
        </div>
      )}
    </div>
  );
}
