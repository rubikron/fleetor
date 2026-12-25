// The overview (D-254, D-382): am I needed, is it moving, how close is the goal.
// Only needs-you takes colour and motion (D-258).

import { currentTask, ownedBy } from "../components/MissionControl";
import { paneWord, quietFor } from "../lib/attention";
import type { TaskRecord } from "../fleet/board";
import { declaredFiles, overlaps } from "../fleet/overlap";
import type { ContextGaugeMap } from "../fleet/useContextGauge";
import { seatLabel } from "../lib/names";
import type { NeedsYouItem } from "../fleet/needsYou";
import {
  type Attention,
  type AttentionMap,
  type PaneId,
  type PaneIdentityMap,
  type PaneStatus,
} from "../fleet/types";

const NEEDS_YOU_STATES = new Set(["rate-limited", "permission", "errored", "exited"]);

export interface NeedsYouActions {
  onOpenSeat: (pane: PaneId) => void;
  onRestart: (pane: PaneId) => void;
  onReply: (pane: PaneId) => void;
  onOpenTask: (number: number) => void;
  onResolve: (item: NeedsYouItem, choice: string) => void;
}

function Word({ status, attention }: { status: PaneStatus; attention?: Attention }) {
  const hot = attention !== undefined && NEEDS_YOU_STATES.has(attention.state);
  return (
    <span className={`seat__word${hot ? " seat__word--hot" : ""}`}>
      {paneWord(status, attention)}
      {attention?.state === "quiet" && attention.quiet_ms !== undefined && <small> {quietFor(attention.quiet_ms)}</small>}
    </span>
  );
}

interface SeatRowsProps {
  seats: PaneId[];
  panes: PaneIdentityMap;
  statuses: Record<PaneId, PaneStatus>;
  attention: AttentionMap;
  board: TaskRecord[];
  lineage?: string | null;
  /// Each seat's context gauge, read as "context 62%".
  gauges?: ContextGaugeMap;
  /// Seats suspended now, with who did it (D-335).
  suspensions?: Partial<Record<PaneId, { by: PaneId; reason: string; at?: number }>>;
  onOpenSeat: (pane: PaneId) => void;
  onOpenTask: (number: number) => void;
}

const contextOf = (gauges: ContextGaugeMap | undefined, seat: PaneId): string | undefined => {
  const reading = gauges?.[seat];
  if (reading?.kind !== "sampled" || !reading.gauge.window_tokens) return undefined;
  return `context ${Math.round((reading.gauge.used_tokens / reading.gauge.window_tokens) * 100)}%`;
};

/// Each seat's overlaps in declared files with other seats' open claims (D-265), as "worker-3 · src/x.rs".
export function overlapTags(board: TaskRecord[], lineage: string | null | undefined): Map<PaneId, string[]> {
  const tags = new Map<PaneId, string[]>();
  for (const { a, b, paths } of overlaps(board, lineage)) {
    const where = paths.length > 1 ? `${paths[0]} +${paths.length - 1}` : paths[0];
    for (const [me, other] of [
      [a.owner, b.owner],
      [b.owner, a.owner],
    ]) {
      tags.set(me, [...(tags.get(me) ?? []), `${other} · ${where}`]);
    }
  }
  return tags;
}

/// Seats as the spec draws them (D-307): three two-line columns, no header row.
const clock = (ms: number) => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

/// The seats' count as the sidebar's foot words it (D-458).
export const seatCount = (workers: number, suspended: number) =>
  `orch + ${workers - suspended} live${suspended ? ` · ${suspended} suspended` : ""}`;

export function SeatRows({ seats, panes, statuses, attention, board, lineage, gauges, suspensions = {}, onOpenSeat, onOpenTask }: SeatRowsProps) {
  const overlapsOf = overlapTags(board, lineage);
  return (
    <section className="ov-section" aria-label="Seats">
      <header className="ov-head">
        <h2 className="ov-title">Seats</h2>
        <span className="ov-count mono">{seatCount(seats.length, seats.filter((s) => suspensions[s]).length)}</span>
      </header>
      <ul className="seats">
        {seats.map((seat) => {
          const identity = panes[seat];
          const task = currentTask(ownedBy(board, seat, lineage));
          const file = task ? declaredFiles(task)[0] : undefined;
          const meets = overlapsOf.get(seat) ?? [];
          const context = contextOf(gauges, seat);
          const off = suspensions[seat];
          return (
            <li key={seat} className={`seat${off ? " seat--off" : ""}`} onClick={() => onOpenSeat(seat)}>
              <span className="seat__col">
                <span className="seat__name">{seat}</span>
                {identity && <span className="seat__sub mono">{seatLabel(identity.harness, identity.model)}</span>}
              </span>
              {off ? (
                <span className="seat__col" title={off.reason}>
                  <span className="seat__word">suspended</span>
                  <span className="seat__sub mono">
                    by {off.by}
                    {off.at ? ` ${clock(off.at)}` : ""}
                  </span>
                </span>
              ) : (
                <span className="seat__col">
                  <Word status={statuses[seat] ?? "idle"} attention={attention[seat]} />
                  {context && <span className="seat__sub mono">{context}</span>}
                </span>
              )}
              <span className="seat__col">
                {task ? (
                  <button
                    type="button"
                    className="seat__task"
                    onClick={(e) => {
                      e.stopPropagation();
                      onOpenTask(task.number);
                    }}
                  >
                    {task.block.outcome}
                  </button>
                ) : (
                  <span className="seat__task seat__task--none">no task held</span>
                )}
                {meets.length > 0 ? (
                  <span className="seat__sub mono">
                    {meets.map((tag, i) => (
                      <span key={tag} className="seat__overlap">
                        {i > 0 ? " · " : ""}overlaps {tag}
                      </span>
                    ))}
                  </span>
                ) : (
                  file && <span className="seat__sub mono">{file}</span>
                )}
              </span>
            </li>
          );
        })}
      </ul>
      <p className="seats__note">orch adds seats as the work needs them and suspends them when it is done, up to 8.</p>
    </section>
  );
}

interface WorkLineProps {
  accepted: number;
  total: number;
  /// Blocks whose latest receipt passed, and blocks merged into integration.
  passed: number;
  merged: number;
  onOpen: () => void;
}

/// The overview's Work summary, between Needs you and Seats (D-307).
export function WorkLine({ accepted, total, passed, merged, onOpen }: WorkLineProps) {
  return (
    <section className="ov-section" aria-label="Work">
      <header className="ov-head">
        <h2 className="ov-title">Work</h2>
        <span className="ov-count mono">
          {accepted} of {total} blocks accepted
        </span>
        <span className="ov-grow" />
        <button type="button" className="ov-link" onClick={onOpen}>
          Open Work
        </button>
      </header>
      <p className="work-line">
        {passed} receipt{passed === 1 ? "" : "s"} passed · {merged} in integration
      </p>
    </section>
  );
}
