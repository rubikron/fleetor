// The overview's two pictures (D-382): activity lanes answer "is it moving",
// block tiles answer "how close is the goal". Ink only; coral means needs-you.

import { useEffect, useState } from "react";
import { fetchActivity, type Activity } from "../fleet/api";
import { stageSteps, type StageGit } from "../fleet/stages";
import type { TaskRecord } from "../fleet/board";
import { ORCH, type PaneId } from "../fleet/types";
import type { OrderView } from "../order/types";

const POLL_MS = 15_000;
export const WINDOW_MS = 90 * 60_000;

export function useActivity(active: boolean): Activity {
  const [activity, setActivity] = useState<Activity>({ attention: [], messages: [] });
  useEffect(() => {
    if (!active) return;
    let live = true;
    const read = () =>
      fetchActivity()
        .then((a) => live && setActivity(a))
        .catch(() => {});
    void read();
    const timer = window.setInterval(read, POLL_MS);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
  }, [active]);
  return activity;
}

export type Band = "work" | "idle" | "quiet" | "hot";

const BAND: Record<string, Band> = {
  working: "work",
  idle: "idle",
  quiet: "quiet",
  "rate-limited": "hot",
  permission: "hot",
  errored: "hot",
  exited: "hot",
};

export interface Segment {
  from: number;
  to: number;
  band: Band;
}

/// Each seat's attention as segments clipped to [now - window, now]; a word with no band is a gap.
export function laneSegments(changes: Activity["attention"], seats: PaneId[], now: number, windowMs = WINDOW_MS) {
  const start = now - windowMs;
  const out = new Map<PaneId, Segment[]>(seats.map((s) => [s, []]));
  const sorted = [...changes].sort((a, b) => a.ts - b.ts);
  for (const seat of seats) {
    const mine = sorted.filter((c) => c.pane === seat);
    mine.forEach((c, i) => {
      const band = c.word ? BAND[c.word] : undefined;
      const to = Math.min(i + 1 < mine.length ? mine[i + 1].ts : now, now);
      const from = Math.max(c.ts, start);
      if (band && to > from) out.get(seat)!.push({ from, to, band });
    });
  }
  return out;
}

const pct = (n: number) => `${Math.max(0, Math.min(100, n)).toFixed(2)}%`;
/// Lane rows are 0.67rem tall with a 0.34rem gap; stems are placed in those units.
const ROW_REM = 1.01;

export function ActivityLanes({ activity, seats, now }: { activity: Activity; seats: PaneId[]; now: number }) {
  const lanes = [ORCH, ...seats];
  const segments = laneSegments(activity.attention, lanes, now);
  const start = now - WINDOW_MS;
  const x = (t: number) => ((t - start) / WINDOW_MS) * 100;
  const stems = activity.messages.filter(
    (m) => m.at >= start && m.at <= now && lanes.includes(m.from) && lanes.includes(m.to) && m.from !== m.to,
  );
  return (
    <section className="ov-section" aria-label="Activity">
      <header className="ov-head">
        <h2 className="ov-title">Activity</h2>
        <span className="ov-count mono">last 90 m</span>
      </header>
      <div className="lanes" role="img" aria-label="Activity lanes">
        {lanes.map((seat) => (
          <LaneRow key={seat} seat={seat} segments={segments.get(seat)!} x={x} />
        ))}
        <div className="lanes__plot" style={{ height: `${lanes.length * ROW_REM - 0.34}rem` }}>
          {stems.map((m) => {
            const a = lanes.indexOf(m.from);
            const b = lanes.indexOf(m.to);
            const top = Math.min(a, b) * ROW_REM + 0.34;
            return (
              <i
                key={m.seq}
                className={`lanes__stem ${b > a ? "lanes__stem--down" : "lanes__stem--up"}`}
                style={{ left: pct(x(m.at)), top: `${top}rem`, height: `${Math.abs(b - a) * ROW_REM}rem` }}
              />
            );
          })}
        </div>
        <div className="lanes__axis">
          <span>−90 m</span>
          <span>−60 m</span>
          <span>−30 m</span>
          <span>now</span>
        </div>
      </div>
    </section>
  );
}

function LaneRow({ seat, segments, x }: { seat: PaneId; segments: Segment[]; x: (t: number) => number }) {
  return (
    <>
      <span className="lanes__label">{seat}</span>
      <div className="lanes__lane" data-seat={seat}>
        {segments.map((s, i) => (
          <i key={i} className={`lanes__band lanes__band--${s.band}`} style={{ left: pct(x(s.from)), width: pct(x(s.to) - x(s.from)) }} />
        ))}
      </div>
    </>
  );
}

export type TileState = "accepted" | "progress" | "todo";

/// Accepted means the latest receipt passed and its commit reached integration or trunk (D-253).
export function tileState(record: TaskRecord, git: StageGit): TileState {
  if (record.status === "planned") return "todo";
  const receipts = record.chain.flatMap((e) => (e.entry.entry === "receipt" ? [e.entry] : []));
  const passed = receipts[receipts.length - 1]?.accepted === true;
  const steps = stageSteps(record, git);
  const merged = steps.some((s) => (s.key === "integration" || s.key === "trunk") && s.state !== "off");
  return record.status === "done" && passed && merged ? "accepted" : "progress";
}

interface GoalTilesProps {
  board: TaskRecord[];
  git: StageGit;
  /// Seats in needs-you: their tiles take the coral edge.
  hotSeats: Set<PaneId>;
  onOpenTask: (number: number) => void;
  /// Once approved, the order's blocks are the tiles (D-382).
  order?: OrderView | null;
}

interface Tile {
  key: string;
  name: string;
  state: TileState;
  owner?: PaneId;
  number?: number;
}

const norm = (s: string) => s.trim().toLowerCase();

/// One tile per order block once the order is approved, its state from the board
/// task with the same outcome; before that, one tile per task.
export function goalTiles(board: TaskRecord[], git: StageGit, order?: OrderView | null): { tiles: Tile[]; fromOrder: boolean } {
  const tasks = board.filter((r) => r.block.kind === "task" && r.status !== "dropped" && r.status !== "removed");
  const blocks = order?.status === "approved" ? (order.body.blocks ?? []) : [];
  if (blocks.length > 0) {
    return {
      fromOrder: true,
      tiles: blocks.map((b, i) => {
        const want = norm(b.outcome);
        const task = tasks.find((r) => {
          const have = norm(r.block.outcome);
          return have === want || have.startsWith(want) || want.startsWith(have);
        });
        return task
          ? { key: `b${i}`, name: b.outcome, state: tileState(task, git), owner: task.owner?.pane, number: task.number }
          : { key: `b${i}`, name: b.outcome, state: "todo" as const };
      }),
    };
  }
  return {
    fromOrder: false,
    tiles: tasks.map((r) => ({ key: `t${r.number}`, name: r.block.outcome, state: tileState(r, git), owner: r.owner?.pane, number: r.number })),
  };
}

const hhmm = (ms: number) => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

export function GoalTiles({ board, git, hotSeats, onOpenTask, order }: GoalTilesProps) {
  const { tiles, fromOrder } = goalTiles(board, git, order);
  const goal = board.find((r) => r.block.kind === "goal" && r.status !== "removed");
  const intent = fromOrder ? (order?.intent.end_state ?? order?.intent.purpose) : goal?.block.outcome;
  const accepted = tiles.filter((t) => t.state === "accepted").length;
  const approvedAt = fromOrder && order?.approved ? ` · approved ${hhmm(order.approved.at)}` : "";
  return (
    <section className="ov-section" aria-label="Goal">
      <header className="ov-head">
        <h2 className="ov-title">Goal</h2>
        <span className="ov-count mono">
          {accepted} of {tiles.length} {fromOrder ? "blocks " : ""}accepted{approvedAt}
        </span>
      </header>
      {intent && <p className="goal__intent">{intent}</p>}
      {tiles.length === 0 ? (
        <p className="needs__calm">No tasks yet.</p>
      ) : (
        <ul className="tiles">
          {tiles.map((t) => {
            const hot = t.owner !== undefined && hotSeats.has(t.owner);
            return (
              <li key={t.key}>
                <button
                  type="button"
                  className={`tile tile--${t.state}${hot ? " tile--hot" : ""}`}
                  onClick={() => t.number !== undefined && onOpenTask(t.number)}
                >
                  <span className="tile__name">{t.name}</span>
                  <span className="tile__meta mono">
                    <span>{t.owner ?? "unclaimed"}</span>
                    <span>{t.state === "accepted" ? "accepted" : t.number !== undefined ? `#${t.number}` : ""}</span>
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
