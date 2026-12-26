// The panel's two pictures (D-382): activity lanes answer "is it moving", the Work
// tab's blocks answer "how close is the goal" (D-310).

import { Tip } from "./Tip";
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
  dialog: "hot",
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

/// The strip's Activity tab (D-307): a lane per seat, with no heading (the tab names it) and no stems.
export function ActivityLanes({ activity, seats, now }: { activity: Activity; seats: PaneId[]; now: number }) {
  const lanes = [ORCH, ...seats];
  const segments = laneSegments(activity.attention, lanes, now);
  const start = now - WINDOW_MS;
  const x = (t: number) => ((t - start) / WINDOW_MS) * 100;
  return (
    <section className="ov-section lanes-section" aria-label="Activity">
      <div className="lanes" role="img" aria-label="Activity lanes">
        {lanes.map((seat) => (
          <LaneRow key={seat} seat={seat} segments={segments.get(seat)!} x={x} />
        ))}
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

const BAND_WORD: Record<string, string> = { work: "working", idle: "idle", quiet: "quiet", hot: "needs you" };
const clock = (ms: number) => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

function LaneRow({ seat, segments, x }: { seat: PaneId; segments: Segment[]; x: (t: number) => number }) {
  return (
    <>
      <span className="lanes__label">{seat}</span>
      <div className="lanes__lane" data-seat={seat}>
        {segments.map((s, i) => (
          <Tip key={i} text={`${seat} · ${BAND_WORD[s.band] ?? s.band} · ${clock(s.from)}–${clock(s.to)}`} always>
            <i className={`lanes__band lanes__band--${s.band}`} style={{ left: pct(x(s.from)), width: pct(x(s.to) - x(s.from)) }} />
          </Tip>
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
  task?: TaskRecord;
  /// The order block's kill criterion.
  kill?: string;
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
          ? { key: `b${i}`, name: b.outcome, state: tileState(task, git), owner: task.owner?.pane, number: task.number, task, kill: b.kill }
          : { key: `b${i}`, name: b.outcome, state: "todo" as const, kill: b.kill };
      }),
    };
  }
  return {
    fromOrder: false,
    tiles: tasks.map((r) => ({ key: `t${r.number}`, name: r.block.outcome, state: tileState(r, git), owner: r.owner?.pane, number: r.number, task: r })),
  };
}

/// A task's receipts so far: the latest one, and how many failed.
function receiptsOf(task?: TaskRecord) {
  const all = (task?.chain ?? []).flatMap((e) => (e.entry.entry === "receipt" ? [e.entry] : []));
  return { last: all[all.length - 1], failed: all.filter((r) => !r.accepted).length };
}

const None = () => <td className="wboard__wait">—</td>;

/// The Work tab (D-310): each block against its owner, receipt, integration and trunk.
export function GoalTiles({ board, git, hotSeats, onOpenTask, order }: GoalTilesProps) {
  const { tiles, fromOrder } = goalTiles(board, git, order);
  const goal = board.find((r) => r.block.kind === "goal" && r.status !== "removed");
  const intent = fromOrder ? (order?.intent.end_state ?? order?.intent.purpose) : goal?.block.outcome;
  const rows = tiles.map((t) => {
    const steps = t.task ? stageSteps(t.task, git) : [];
    const lit = (key: string) => steps.some((s) => s.key === key && s.state !== "off");
    return { ...t, ...receiptsOf(t.task), merged: lit("integration") || lit("trunk"), landed: lit("trunk") };
  });
  const count = (is: (r: (typeof rows)[number]) => boolean) => rows.filter(is).length;
  const attempts = fromOrder ? order?.body.limits?.attempts : undefined;
  const check = fromOrder ? order?.body.check : undefined;
  if (rows.length === 0) return <p className="pbody__note">No tasks yet.</p>;
  return (
    <section className="work" aria-label="Goal">
      {intent && <p className="vh">{intent}</p>}
      <p className="work__sum">
        <b>
          {count((r) => r.state === "accepted")} of {rows.length}
        </b>{" "}
        {fromOrder ? "blocks " : ""}accepted · <b>{count((r) => r.last?.accepted === true)}</b> receipts passed · <b>{count((r) => r.merged)}</b> in integration
        {count((r) => r.landed) === 0 && " · your main unchanged until you land"}
      </p>
      <table className="wboard">
        <thead>
          <tr>
            <th>Block</th>
            <th>Owner</th>
            <th>Receipt</th>
            <th>Integration</th>
            <th>Trunk</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => {
            const { number, last } = r;
            const hot = r.owner !== undefined && hotSeats.has(r.owner);
            return (
              <tr key={r.key} className={`wblock wblock--${r.state}${hot ? " wblock--hot" : ""}`}>
                <td>
                  {number === undefined ? (
                    <span className="wblock__name">{r.name}</span>
                  ) : (
                    <button type="button" className="wblock__name" onClick={() => onOpenTask(number)}>
                      {r.name}
                    </button>
                  )}
                  {r.kill && <span className="wboard__sub">kill: {r.kill}</span>}
                </td>
                {r.owner ? <td className="wboard__owner">{r.owner}</td> : <td className="wboard__wait">unclaimed</td>}
                {last ? (
                  <td className={last.accepted ? undefined : "wboard__bad"}>
                    {last.status}
                    {last.accepted
                      ? last.commit && <span className="wboard__sub">{last.commit.slice(0, 7)}</span>
                      : attempts !== undefined && (
                          <span className="wboard__sub">
                            attempt {r.failed} of {attempts}
                          </span>
                        )}
                  </td>
                ) : (
                  <None />
                )}
                {r.merged ? <td>merged</td> : <None />}
                {r.landed ? <td>landed</td> : r.merged ? <td className="wboard__wait">on Land</td> : <None />}
              </tr>
            );
          })}
        </tbody>
      </table>
      {check && (
        <p className="work__note">
          The order&apos;s own check, <code>{check}</code>, runs on the integration branch before you land.
        </p>
      )}
    </section>
  );
}
