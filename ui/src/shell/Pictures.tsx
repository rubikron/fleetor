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

const LABEL_W = 80;
const PLOT_W = 480;
const LANE_H = 32;

export function ActivityLanes({ activity, seats, now }: { activity: Activity; seats: PaneId[]; now: number }) {
  const lanes = [ORCH, ...seats];
  const segments = laneSegments(activity.attention, lanes, now);
  const start = now - WINDOW_MS;
  const x = (t: number) => LABEL_W + ((t - start) / WINDOW_MS) * PLOT_W;
  const y = (seat: PaneId) => 10 + lanes.indexOf(seat) * LANE_H + 9;
  const stems = activity.messages.filter((m) => m.at >= start && m.at <= now && lanes.includes(m.from) && lanes.includes(m.to) && m.from !== m.to);
  const height = 10 + lanes.length * LANE_H + 30;
  const ticks = [90, 60, 30, 0];
  return (
    <section className="ov-section" aria-label="Activity">
      <header className="ov-head">
        <h2 className="ov-title">Activity</h2>
        <span className="ov-count mono">last 90 m</span>
      </header>
      <svg className="lanes" viewBox={`0 0 ${LABEL_W + PLOT_W + 20} ${height}`} role="img" aria-label="Activity lanes">
        <defs>
          <pattern id="lane-hatch" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <line x1="0" y1="0" x2="0" y2="5" className="lanes__hatch" />
          </pattern>
        </defs>
        {ticks.map((m) => (
          <line key={m} className="lanes__grid" x1={x(now - m * 60_000)} x2={x(now - m * 60_000)} y1={6} y2={height - 26} />
        ))}
        {lanes.map((seat) => (
          <g key={seat} className="lanes__lane" data-seat={seat}>
            <text className="lanes__label" x={0} y={y(seat) + 4}>
              {seat}
            </text>
            {segments.get(seat)!.map((s, i) => (
              <rect
                key={i}
                className={`lanes__band lanes__band--${s.band}`}
                x={x(s.from)}
                y={y(seat) - 7}
                width={Math.max(1, x(s.to) - x(s.from))}
                height={14}
                rx={2}
                fill={s.band === "quiet" ? "url(#lane-hatch)" : undefined}
              />
            ))}
          </g>
        ))}
        {stems.map((m) => (
          <g key={m.seq} className="lanes__stem">
            <line x1={x(m.at)} x2={x(m.at)} y1={y(m.from)} y2={y(m.to)} />
            <circle cx={x(m.at)} cy={y(m.to)} r={2.2} />
          </g>
        ))}
        {ticks.map((m) => (
          <text key={m} className="lanes__axis" x={x(now - m * 60_000)} y={height - 12} textAnchor={m === 0 ? "middle" : "start"}>
            {m === 0 ? "now" : `−${m} m`}
          </text>
        ))}
      </svg>
      <p className="lanes__legend">dark is working · light is idle · hatched is quiet · coral needs you · a stem is a message, the dot on its receiver</p>
    </section>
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
