// The overview's two pictures (D-382): activity lanes answer "is it moving",
// block tiles answer "how close is the goal". Ink only; coral means needs-you.

import { useEffect, useState } from "react";
import { fetchActivity, type Activity } from "../fleet/api";
import { stageSteps, type StageGit } from "../fleet/stages";
import type { TaskRecord } from "../fleet/board";
import { ORCH, type PaneId } from "../fleet/types";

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
}

/// One tile per task until the order's blocks exist (WP-42).
export function GoalTiles({ board, git, hotSeats, onOpenTask }: GoalTilesProps) {
  const tasks = board.filter((r) => r.block.kind === "task" && r.status !== "dropped" && r.status !== "removed");
  const goal = board.find((r) => r.block.kind === "goal" && r.status !== "removed");
  const states = tasks.map((r) => tileState(r, git));
  const accepted = states.filter((s) => s === "accepted").length;
  return (
    <section className="ov-section" aria-label="Goal">
      <header className="ov-head">
        <h2 className="ov-title">Goal</h2>
        <span className="ov-count mono">
          {accepted} of {tasks.length} accepted
        </span>
      </header>
      {goal && <p className="goal__intent">{goal.block.outcome}</p>}
      {tasks.length === 0 ? (
        <p className="needs__calm">No tasks yet.</p>
      ) : (
        <ul className="tiles">
          {tasks.map((r, i) => {
            const state = states[i];
            const owner = r.owner?.pane;
            const hot = owner !== undefined && hotSeats.has(owner);
            return (
              <li key={r.number}>
                <button
                  type="button"
                  className={`tile tile--${state}${hot ? " tile--hot" : ""}`}
                  onClick={() => onOpenTask(r.number)}
                >
                  <span className="tile__name">{r.block.outcome}</span>
                  <span className="tile__meta mono">
                    <span>{owner ?? "unclaimed"}</span>
                    <span>{state === "accepted" ? "accepted" : `#${r.number}`}</span>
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
