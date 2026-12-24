// The overview (D-254, D-382): am I needed, is it moving, how close is the goal.
// Only needs-you takes colour and motion (D-258).

import type { ReactNode } from "react";
import { currentTask, ownedBy } from "../components/MissionControl";
import { paneWord, quietFor } from "../lib/attention";
import { stageSteps, type StageGit } from "../fleet/stages";
import type { TaskRecord } from "../fleet/board";
import { overlaps } from "../fleet/overlap";
import { seatLabel } from "../lib/names";
import type { NeedsYouItem } from "../fleet/needsYou";
import {
  OPERATOR,
  type Attention,
  type AttentionMap,
  type MessageEvent,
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

function kindLabel(item: NeedsYouItem): string {
  if (item.kind === "prompt") return `${item.seat ?? "a seat"} asks`;
  return item.kind;
}

function itemActions(item: NeedsYouItem, act: NeedsYouActions): ReactNode {
  const seat = item.seat;
  if (item.kind === "pane" && seat) {
    return (
      <>
        <button type="button" className="btn" onClick={() => act.onOpenSeat(seat)}>
          Open
        </button>
        {item.text === "exited" && (
          <button type="button" className="btn" onClick={() => act.onRestart(seat)}>
            Restart
          </button>
        )}
      </>
    );
  }
  if (item.kind === "prompt" && seat && item.choices.length === 0) {
    return (
      <button type="button" className="btn" onClick={() => act.onReply(seat)}>
        Reply
      </button>
    );
  }
  const link = item.link;
  if (item.source === "derived") {
    return seat ? (
      <button type="button" className="btn" onClick={() => act.onOpenSeat(seat)}>
        Open
      </button>
    ) : null;
  }
  return (
    <>
      {item.choices.length === 0 ? (
        <button type="button" className="btn" onClick={() => act.onResolve(item, "ack")}>
          Got it
        </button>
      ) : (
        item.choices.map((c) => (
          <button key={c.id} type="button" className="btn" onClick={() => act.onResolve(item, c.id)}>
            {c.label}
          </button>
        ))
      )}
      {link?.to === "task" && (
        <button type="button" className="btn btn--quiet" onClick={() => act.onOpenTask(link.number)}>
          Open #{link.number}
        </button>
      )}
      {link?.to === "terminal" && (
        <button type="button" className="btn btn--quiet" onClick={() => act.onOpenSeat(link.seat)}>
          Open terminal
        </button>
      )}
    </>
  );
}

function itemWhy(item: NeedsYouItem): string | undefined {
  if (item.kind === "pane" || item.source === "derived") return item.detail;
  if (item.kind === "prompt") return item.seat ?? undefined;
  return item.ask ?? (item.seat ? item.seat : undefined);
}

export function NeedsYouStrip({ items, actions, notice, act }: { items: NeedsYouItem[]; actions?: ReactNode; notice?: ReactNode; act: NeedsYouActions }) {
  return (
    <section className="ov-section" aria-label="Needs you">
      <header className="ov-head">
        <h2 className="ov-title">Needs you</h2>
        <span className="ov-count mono">{items.length}</span>
        <span className="ov-grow" />
        {actions}
      </header>
      {notice}
      {items.length === 0 ? (
        !notice && <p className="needs__calm">Nothing is waiting on you.</p>
      ) : (
        <ul className="needs">
          {items.map((item, i) => (
            <li key={item.key} className={`need${i === 0 ? " need--fresh" : ""}`}>
              <span className="need__what">
                <span className="need__kind mono">{kindLabel(item)}</span>
                {item.kind === "pane" ? (
                  <>
                    {item.seat} is {item.text}
                  </>
                ) : (
                  item.text
                )}
              </span>
              {itemWhy(item) && <span className="need__why">{itemWhy(item)}</span>}
              <span className="need__acts">{itemActions(item, act)}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/// Who a seat exchanged messages with this run, most first; the operator is not a partner.
export function talksWith(seat: PaneId, messages: MessageEvent[]): [PaneId, number][] {
  const counts = new Map<PaneId, number>();
  for (const m of messages) {
    const other = m.from === seat ? m.to : m.to === seat ? m.from : null;
    if (!other || other === seat || other === OPERATOR) continue;
    counts.set(other, (counts.get(other) ?? 0) + 1);
  }
  return [...counts.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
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

function Strip({ record, git }: { record: TaskRecord; git: StageGit }) {
  const steps = stageSteps(record, git);
  const failed = steps.find((s) => (s.state as string) === "bad" || (s.state as string) === "failed");
  return (
    <span className="seat__strip" aria-label={steps.map((s) => `${s.label} ${s.state}`).join(", ")}>
      {steps.map((s) => (
        <i key={s.key} className={`step${s.state === "off" ? "" : " step--on"}${s.cur ? " step--cur" : ""}`} title={s.label} />
      ))}
      {failed && <span className="seat__failed mono">{failed.label}</span>}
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
  git: StageGit;
  messages: MessageEvent[];
  onOpenSeat: (pane: PaneId) => void;
  onOpenTask: (number: number) => void;
}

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

export function SeatRows({ seats, panes, statuses, attention, board, lineage, git, messages, onOpenSeat, onOpenTask }: SeatRowsProps) {
  const overlapsOf = overlapTags(board, lineage);
  return (
    <section className="ov-section" aria-label="Seats">
      <header className="ov-head">
        <h2 className="ov-title">Seats</h2>
        <span className="ov-count mono">orch + {seats.length}</span>
      </header>
      <ul className="seats">
        <li className="seat seat--head" aria-hidden="true">
          <span>seat</span>
          <span>state</span>
          <span>task</span>
          <span>stage</span>
        </li>
        {seats.map((seat) => {
          const identity = panes[seat];
          const task = currentTask(ownedBy(board, seat, lineage));
          const partners = talksWith(seat, messages);
          return (
            <li key={seat} className="seat" onClick={() => onOpenSeat(seat)}>
              <span className="seat__who">
                <span>{seat}</span>
                {identity && (
                  <span className="seat__harness">{seatLabel(identity.harness, identity.model)}</span>
                )}
              </span>
              <Word status={statuses[seat] ?? "idle"} attention={attention[seat]} />
              {task ? (
                <button
                  type="button"
                  className="seat__task"
                  onClick={(e) => {
                    e.stopPropagation();
                    onOpenTask(task.number);
                  }}
                >
                  <span className="mono seat__id">#{task.number}</span> {task.block.outcome}
                </button>
              ) : (
                <span className="seat__task seat__task--none">no task held</span>
              )}
              {task ? <Strip record={task} git={git} /> : <span />}
              {(partners.length > 0 || overlapsOf.has(seat)) && (
                <span className="seat__sub">
                  {partners.length > 0 && `talks with ${partners.map(([p, n]) => `${p} ${n}`).join(" · ")}`}
                  {(overlapsOf.get(seat) ?? []).map((tag) => (
                    <span key={tag} className="seat__overlap">
                      overlaps {tag}
                    </span>
                  ))}
                </span>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
