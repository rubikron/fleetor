// The render probe behind `tests/shell_renders.rs` (WP-44). It renders the real
// rail, sheet, seat sheet and Stop fleet with data only and prints the markup as JSON.

import { renderToStaticMarkup } from "react-dom/server";
import { Sidebar } from "../../../ui/src/components/Sidebar";
import { Sheet } from "../../../ui/src/shell/sheets";
import { Panel, SeatSheet, StopConfirm } from "../../../ui/src/shell/Canvas";
import { bootFleet, reattachFleet } from "../../../ui/src/fleet/reattach";
import { seatLabel } from "../../../ui/src/lib/names";
import type { FleetEvent, Reattach } from "../../../ui/src/fleet/types";
import type { RunRecord } from "../../../ui/src/fleet/types";
import { liveSeats } from "../../../ui/src/fleet/seats";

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

const rail = (view: Parameters<typeof Sidebar>[0]["view"], runs = RUNS) =>
  renderToStaticMarkup(
    <Sidebar
      view={view}
      onSelect={() => {}}
      messageCount={3}
      collapsed={false}
      onToggleCollapse={() => {}}
      project="parser-config"
      runs={runs}
      onOpenRun={() => {}}
    />,
  );

const noop = () => {};
const modes = { mode: () => "terminal" as const, setMode: noop, permission: () => undefined, now: 0 };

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
      rail_needs: renderToStaticMarkup(
        <Sidebar
          view="fleet"
          onSelect={() => {}}
          messageCount={0}
          needs={{ count: 3, title: "3 waiting on you: limit, orch prompt, worker-2 pane" }}
          collapsed
          onToggleCollapse={() => {}}
          runs={RUNS}
          onOpenRun={() => {}}
        />,
      ),
      seats_grown: liveSeats(["orch", "worker-1", "worker-2", "worker-4"], ["worker-6", "worker-5", "worker-6"], new Set()),
      seats_old_backend: liveSeats([], [], new Set(["worker-3"])),
      seats_eight: liveSeats(["orch", "worker-1"], ["worker-2", "worker-3", "worker-4", "worker-5", "worker-6", "worker-7", "worker-8"], new Set()),
      sheet_wide: renderToStaticMarkup(
        <Sheet width="wide" title="Tasks" backLabel="Overview" onBack={noop}>
          <p>board</p>
        </Sheet>,
      ),
      seat_sheet: renderToStaticMarkup(
        <SeatSheet pane="worker-2" identity={{ harness: "codex", model: "gpt-5" }} off={false} backLabel="Tasks" onBack={noop} modes={modes} />,
      ),
      seat_sheet_off: renderToStaticMarkup(<SeatSheet pane="worker-4" off backLabel="Overview" onBack={noop} modes={modes} />),
      stop_confirming: renderToStaticMarkup(<StopConfirm stopping={false} openBlocks={2} onConfirm={noop} onCancel={noop} />),
      stop_all_accepted: renderToStaticMarkup(<StopConfirm stopping={false} openBlocks={0} onConfirm={noop} onCancel={noop} />),
      stop_stopping: renderToStaticMarkup(<StopConfirm stopping openBlocks={1} onConfirm={noop} onCancel={noop} />),
      seat_sheet_claude: renderToStaticMarkup(
        <SeatSheet pane="worker-1" identity={{ harness: "claude", model: "claude-sonnet-4-6" }} off={false} backLabel="Overview" onBack={noop} modes={modes} />,
      ),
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
