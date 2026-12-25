// The render probe behind `tests/shell_renders.rs` (WP-44, D-307). It renders the
// real rail, frame, tabs, panel, strip, seat view and Stop fleet with data only and
// prints the markup as JSON.

import { renderToStaticMarkup } from "react-dom/server";
import { Sidebar } from "../../../ui/src/components/Sidebar";
import { Sheet } from "../../../ui/src/shell/sheets";
import { Panel, SeatView, StopConfirm, SuspendAsk } from "../../../ui/src/shell/Canvas";
import { Frame, FRAME_DEFAULTS, clampSize, type FrameControls, type FrameState } from "../../../ui/src/shell/Frame";
import { CentreTabs, CentreTop, homeMeta } from "../../../ui/src/shell/Centre";
import { BottomStrip, RightPanel } from "../../../ui/src/shell/RightPanel";
import { NO_TABS, closing, pushing } from "../../../ui/src/shell/sheets";
import { bootFleet, reattachFleet } from "../../../ui/src/fleet/reattach";
import { seatLabel } from "../../../ui/src/lib/names";
import type { FleetEvent, Reattach } from "../../../ui/src/fleet/types";
import type { RunRecord } from "../../../ui/src/fleet/types";
import { liveSeats } from "../../../ui/src/fleet/seats";
import { UsageRow, totalsLine } from "../../../ui/src/shell/usage";
import { LimitsLine } from "../../../ui/src/shell/LimitsLine";

const run = (id: string, label: string, rest: Partial<RunRecord> = {}): RunRecord => ({
  id,
  label,
  events: 0,
  messages: 0,
  tasks: 0,
  bytes: 0,
  transcripts: 0,
  reopened: 0,
  state: "archived",
  ...rest,
});

const RUNS: RunRecord[] = [
  run("r9", "Now", { state: "running", started_ms: Date.UTC(2026, 11, 23, 20, 56) }),
  run("r8", "Config v1 cleanup"),
  run("r7", "Lexer speedup", { cannot_reopen: "worker-2's codex session was not archived" }),
];

const rail = (view: Parameters<typeof Sidebar>[0]["view"], runs = RUNS, extra: Partial<Parameters<typeof Sidebar>[0]> = {}) =>
  renderToStaticMarkup(
    <Sidebar
      view={view}
      onSelect={() => {}}
      messageCount={3}
      onHide={() => {}}
      onNewFleet={() => {}}
      project="parser-config"
      runs={runs}
      onOpenRun={() => {}}
      {...extra}
    />,
  );

const USAGE = [
  { harness: "claude", plan: "Claude Max", reached: false, windows: [{ label: "week", used_percent: 82 }] },
  { harness: "codex", plan: "ChatGPT Pro", reached: true, windows: [{ label: "5 h", used_percent: 100, resets_at_ms: Date.UTC(2026, 11, 24, 22, 30) }] },
];

const noop = () => {};
const modes = { permission: () => undefined, now: 0, onTerminal: noop };

const frame = (patch: Partial<FrameState> = {}): FrameControls => ({
  state: { ...FRAME_DEFAULTS, ...patch },
  resize: noop,
  reset: noop,
  toggle: noop,
  set: noop,
});
const framed = (patch?: Partial<FrameState>) =>
  renderToStaticMarkup(<Frame frame={frame(patch)} sidebar={<i>rail</i>} centre={<i>chat</i>} panel={<i>tabs</i>} strip={<i>strip</i>} />);

// Opening Tasks from orch, a task's review from Tasks, then closing the review.
const tabs = (() => {
  const tasks = pushing(NO_TABS, { kind: "view", view: "tasks" });
  const review = pushing(tasks, { kind: "review", run: "r8", label: "Config v1 cleanup" });
  const again = pushing(review, { kind: "view", view: "tasks" });
  const back = closing(review, review.active!);
  const closedUnder = closing(review, tasks.active!);
  return { tasks, review, again, back, closedUnder };
})();

const DOCS = tabs.review.docs;
const docLabel = (d: (typeof DOCS)[number]) => (d.entry.kind === "view" ? "Tasks" : "Review");

const LIVE: Reattach = {
  latest_seq: 7,
  off: ["worker-4"],
  seats: ["orch", "worker-1", "worker-2", "worker-3"],
  events: [
    { seq: 3, type: "pane-state", pane: "worker-1", from: "spawning", to: "live", harness: "claude", model: "claude-sonnet-4-6" },
    { seq: 7, type: "seat-added", pane: "worker-3", requested_by: "orch", reason: "r", harness: "codex", model: "gpt-5" },
  ] as unknown as FleetEvent[],
};

async function booted(running: boolean) {
  const steps: string[] = [];
  const outcome = await bootFleet({
    reattach: async () => (running ? { off: LIVE.off, seats: LIVE.seats } : null),
    attached: (live) => steps.push(`attached ${live.seats.join(",")}`),
    pending: async () => "spec",
    launch: (s) => steps.push(`launch ${s}`),
  });
  return { outcome, steps };
}

async function replayed() {
  const seen: number[] = [];
  const attached = await reattachFleet(async () => LIVE, (e) => seen.push(e.seq));
  const none = await reattachFleet(async () => null, (e) => seen.push(e.seq));
  return { seen, attached, none };
}

void Promise.all([booted(true), booted(false), replayed()]).then(([running, fresh, replay]) =>
console.log(
  JSON.stringify(
    {
      boot_running: running,
      boot_fresh: fresh,
      replay,
      rail_fleet: rail("fleet"),
      rail_tasks: rail("tasks"),
      rail_empty: rail("home", []),
      home_meta: [homeMeta("/Users/someone/code/analytics", [...RUNS, run("r6", "again", { sessions: "r8" })]), homeMeta(undefined, [])],
      rail_review: rail("fleet", RUNS, { shownRun: "r8" }),
      rail_lineage: rail("home", [run("r6", "Config v1, second sitting", { sessions: "r5" }), run("r5", "Config v1", { sessions: "r5" }), run("r4", "Lexer")]),
      rail_untitled: rail("fleet", [run("r9", "", { state: "running", started_ms: Date.UTC(2026, 11, 23, 20, 56) })], { liveTitle: "CSV export for reports" }),
      rail_foot: rail("fleet", RUNS, {
        usage: USAGE.map((u) => <UsageRow key={u.harness} u={u as never} />),
        totals: totalsLine(3, 2, 5, Date.UTC(2026, 11, 24, 12, 0), Date.UTC(2026, 11, 24, 12, 50)),
      }),
      limits: renderToStaticMarkup(
        <LimitsLine limits={{ spend_usd: 25, time_min: 240, attempts: 3 }} startedMs={Date.UTC(2026, 11, 24, 12, 0)} now={Date.UTC(2026, 11, 24, 12, 50)} />,
      ),
      rail_needs: renderToStaticMarkup(
        <Sidebar
          view="fleet"
          onSelect={() => {}}
          messageCount={0}
          needs={{ count: 3, title: "3 waiting on you: limit, orch prompt, worker-2 pane" }}
          onHide={() => {}}
          runs={RUNS}
          onOpenRun={() => {}}
        />,
      ),
      seats_grown: liveSeats(["orch", "worker-1", "worker-2", "worker-4"], ["worker-6", "worker-5", "worker-6"], new Set()),
      seats_old_backend: liveSeats([], [], new Set(["worker-3"])),
      seats_eight: liveSeats(["orch", "worker-1"], ["worker-2", "worker-3", "worker-4", "worker-5", "worker-6", "worker-7", "worker-8"], new Set()),
      sheet_wide: renderToStaticMarkup(
        <Sheet title="Tasks">
          <p>board</p>
        </Sheet>,
      ),
      seat_view: renderToStaticMarkup(<SeatView pane="worker-2" off={false} modes={modes} />),
      seat_view_off: renderToStaticMarkup(<SeatView pane="worker-4" off modes={modes} />),
      seat_view_suspended: renderToStaticMarkup(<SeatView pane="worker-3" off={false} suspended modes={modes} />),
      frame: framed(),
      frame_hidden: framed({ sbOff: true, rpOff: true, rbFolded: true }),
      frame_clamped: [clampSize("sb", 40), clampSize("rp", 5000), clampSize("rb", 300.4)],
      tabs,
      centre_top: renderToStaticMarkup(<CentreTop title="Invoice PDF export" id="run 09:40" actions={<button className="btn">Stop fleet</button>} />),
      centre_tabs: renderToStaticMarkup(
        <CentreTabs
          seats={[{ pane: "orch", hint: "Claude Code" }, { pane: "worker-1", hint: "Claude Code" }, { pane: "worker-2", hint: "codex", hot: true }]}
          selected="worker-1"
          home={false}
          onHome={noop}
          docs={DOCS}
          active={null}
          docLabel={docLabel}
          onSeat={noop}
          onDoc={noop}
          onCloseDoc={noop}
        />,
      ),
      centre_tabs_doc: renderToStaticMarkup(
        <CentreTabs seats={[]} selected={null} home onHome={noop} docs={DOCS} active={DOCS[1].id} docLabel={docLabel} onSeat={noop} onDoc={noop} onCloseDoc={noop} />,
      ),
      centre_tabs_home_running: renderToStaticMarkup(
        <CentreTabs
          seats={[]}
          selected={null}
          home
          onHome={noop}
          docs={DOCS}
          active={null}
          docLabel={docLabel}
          docCount={(d) => (d.entry.kind === "view" ? 6 : undefined)}
          onSeat={noop}
          onDoc={noop}
          onCloseDoc={noop}
        />,
      ),
      right_panel: renderToStaticMarkup(
        <RightPanel
          status={<span className="rtop__need">2 need you</span>}
          tab="order"
          onTab={noop}
          counts={{ overview: { n: 2, hot: true } }}
          bodies={{ overview: <i>ov</i>, work: <i>wk</i>, order: <i>the order</i>, files: <i>fl</i>, landing: <i>ld</i> }}
        />,
      ),
      strip_folded: renderToStaticMarkup(
        <BottomStrip tab="terminal" onTab={noop} folded onFold={noop} who="worker-2" bodies={{ terminal: <i>term</i>, activity: <i>lanes</i>, feed: <i>feed</i> }} />,
      ),
      suspend_ask: renderToStaticMarkup(<SuspendAsk pane="worker-3" busy={false} error="worker-3 is already suspended" onSuspend={noop} onCancel={noop} />),
      tabs_suspended: renderToStaticMarkup(
        <CentreTabs
          seats={[{ pane: "orch" }, { pane: "worker-3", hint: "suspended", off: true }, { pane: "worker-4", hint: "resumed · acts on its next message" }]}
          selected="orch"
          home={false}
          onHome={noop}
          docs={[]}
          active={null}
          docLabel={() => ""}
          onSeat={noop}
          onDoc={noop}
          onCloseDoc={noop}
        />,
      ),
      totals_suspended: totalsLine(4, 2, 5, undefined, 0, 1),
      stop_confirming: renderToStaticMarkup(<StopConfirm stopping={false} openBlocks={2} onConfirm={noop} onCancel={noop} />),
      stop_all_accepted: renderToStaticMarkup(<StopConfirm stopping={false} openBlocks={0} onConfirm={noop} onCancel={noop} />),
      stop_failed: renderToStaticMarkup(<StopConfirm stopping={false} error="the hub did not answer the stop" openBlocks={1} onConfirm={noop} onCancel={noop} />),
      stop_stopping: renderToStaticMarkup(<StopConfirm stopping openBlocks={1} onConfirm={noop} onCancel={noop} />),
      labels: [seatLabel("claude", "claude-opus-4-7"), seatLabel("claude-code", null), seatLabel("codex", "gpt-5.1-codex"), seatLabel("opencode", "kimi-k2")],
      panel: renderToStaticMarkup(
        <Panel title="Seats" actions={<i>act</i>}>
          <p>cards</p>
        </Panel>,
      ),
    },
    null,
    2,
  ),
),
);
