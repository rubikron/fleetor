// The render probe behind `tests/pictures_renders.rs` (WP-44): the activity lanes
// and goal tiles from data only, plus the lane and tile rules they draw from.

import { renderToStaticMarkup } from "react-dom/server";
import { ActivityLanes, GoalTiles, goalTiles, laneSegments, tileState } from "../../../ui/src/shell/Pictures";
import type { TaskRecord } from "../../../ui/src/fleet/board";
import type { ChainEntry, ChainEvent, StageFact } from "../../../ui/src/fleet/types";

const NOW = 10_000_000;
const min = (n: number) => NOW - n * 60_000;
const ch = (n: number, pane: string, word: string | null) => ({ ts: min(n), pane, word });

const ATTENTION = [
  ch(120, "worker-1", "working"),
  ch(30, "worker-1", "idle"),
  ch(60, "worker-2", "quiet"),
  ch(10, "worker-2", "rate-limited"),
  ch(50, "worker-3", null),
];
const MESSAGES = [
  { seq: 1, at: min(40), from: "orch", to: "worker-1" },
  { seq: 2, at: min(20), from: "worker-1", to: "operator" },
  { seq: 3, at: min(200), from: "orch", to: "worker-2" },
];

const ev = (task: number, entry: ChainEntry): ChainEvent => ({ seq: 0, type: "chain", task, from: "worker-1", at: 0, run: "r", lineage: "l", entry });
const receipt = (task: number, commit: string, accepted: boolean) =>
  ev(task, { entry: "receipt", check: "cargo test", status: accepted ? "exit 0" : "exit 1", commit, accepted });
const task = (number: number, status: TaskRecord["status"], owner: string | null, chain: ChainEvent[] = []): TaskRecord => ({
  number,
  block: { kind: "task", outcome: `Task ${number} outcome`, vision: [] },
  creator: "orch",
  status,
  owner: owner ? ({ pane: owner, lineage: "l" } as TaskRecord["owner"]) : null,
  chain,
});
const BOARD: TaskRecord[] = [
  { ...task(1, "done", null), block: { kind: "goal", outcome: "The parser reads config v2", vision: [] } },
  task(2, "done", "worker-1", [receipt(2, "aaaa1111", true)]),
  task(3, "done", "worker-2", [receipt(3, "bbbb2222", false)]),
  task(4, "in-progress", "worker-2"),
  task(5, "planned", null),
  task(6, "dropped", "worker-3"),
];
const FACTS: StageFact[] = [
  { commit: "aaaa1111", known: true, in_integration: true, in_trunk: false },
  { commit: "bbbb2222", known: true, in_integration: true, in_trunk: false },
];
const GIT = new Map(FACTS.map((f) => [f.commit, f]));
const seats = ["worker-1", "worker-2", "worker-3"];

console.log(
  JSON.stringify(
    {
      segments: Object.fromEntries(laneSegments(ATTENTION, seats, NOW)),
      tile_states: BOARD.map((r) => [r.number, tileState(r, GIT)]),
      lanes: renderToStaticMarkup(<ActivityLanes activity={{ attention: ATTENTION, messages: MESSAGES }} seats={seats} now={NOW} />),
      tiles: renderToStaticMarkup(<GoalTiles board={BOARD} git={GIT} hotSeats={new Set(["worker-2"])} onOpenTask={() => {}} />),
      order_tiles: goalTiles(BOARD, GIT, {
        status: "approved",
        draft: 2,
        drafted_at: 0,
        approved: { draft: 2, at: 0 },
        intent: { purpose: "p", end_state: "e" },
        body: { blocks: [{ outcome: "Task 2 outcome" }, { outcome: "Task 4" }, { outcome: "Never claimed" }] },
        standing_orders: [],
        amendments: [],
      }),
      draft_tiles: goalTiles(BOARD, GIT, {
        status: "drafting",
        draft: 1,
        drafted_at: 0,
        approved: null,
        intent: { purpose: null, end_state: null },
        body: { blocks: [{ outcome: "x" }] },
        standing_orders: [],
        amendments: [],
      }).fromOrder,
      tiles_empty: renderToStaticMarkup(<GoalTiles board={[]} git={new Map()} hotSeats={new Set()} onOpenTask={() => {}} />),
    },
    null,
    2,
  ),
);
