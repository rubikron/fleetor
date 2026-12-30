// The overview (D-254, D-382): am I needed, is it moving, how close is the goal.
// Only needs-you takes colour and motion (D-258).

import type { ReactNode } from "react";
import { currentTask, ownedBy } from "../components/MissionControl";
import { paneWord, quietFor } from "../lib/attention";
import type { TaskRecord } from "../fleet/board";
import { declaredFiles, overlaps } from "../fleet/overlap";
import type { ContextGaugeMap } from "../fleet/useContextGauge";
import type { Move } from "../fleet/useFleet";
import { seatLabel } from "../lib/names";
import { Tip } from "./Tip";
import { askNumber, type NeedsYouItem } from "../fleet/needsYou";
import { isQuestion } from "../fleet/answers";
import { QuestionAnswer } from "../components/QuestionAnswer";
import {
  OPERATOR,
  type Attention,
  type AttentionMap,
  type MessageEvent,
  type PaneId,
  type PaneIdentityMap,
  type PaneStatus,
} from "../fleet/types";

const NEEDS_YOU_STATES = new Set(["rate-limited", "permission", "dialog", "errored", "exited"]);

/// An action's state on its row (D-461): busy while it runs, then what it returned.
export interface RowFeedback {
  busy?: string;
  ok?: string;
  bad?: string;
}

export interface NeedsYouActions {
  onOpenSeat: (pane: PaneId) => void;
  onRestart: (pane: PaneId) => void;
  onReply: (pane: PaneId) => void;
  onOpenTask: (number: number) => void;
  onResolve: (item: NeedsYouItem, choice: string) => void;
  /// Sends orch the operator's request to move the item's workers (D-508).
  onAskMove: (item: NeedsYouItem) => void;
  onReadHandover: (pane: PaneId) => void;
  /// A typed answer went to the seat that asked (D-499, D-516).
  onAnswered?: (item: NeedsYouItem, answer: string) => void;
}

/// The row's kind, in the prototype's words (D-483).
const kindLabel = (item: NeedsYouItem): string =>
  item.kind === "prompt" || (item.kind === "pane" && (item.text === "waiting for permission" || item.text === "showing a dialog")) ? "ask" : item.kind;

export const titleOf = (item: NeedsYouItem) => (item.kind === "pane" ? `${item.seat} is ${item.text}` : item.text);

/// A choice that stops or discards work reads as destructive.
const destructive = (id: string) => /^(stop|kill|shelve|discard|delete)/.test(id);

export function itemActions(item: NeedsYouItem, act: NeedsYouActions, busy?: string): ReactNode {
  const seat = item.seat;
  // The pressed button says it is working; CSS draws its ellipsis inside the button's own width.
  const working = (label: string) => busy === label || undefined;
  const askMove = item.movable && (
    <button type="button" className="btn" data-main data-busy={working("Asking orch")} onClick={() => act.onAskMove(item)}>
      Ask orch to move {item.movable.length > 1 ? "them" : "it"}
    </button>
  );
  if (item.kind === "pane" && seat) {
    return (
      <>
        <button type="button" className="btn" onClick={() => act.onOpenSeat(seat)}>
          Open terminal
        </button>
        {item.text === "exited" && (
          <button type="button" className="btn" onClick={() => act.onRestart(seat)}>
            {busy === "Restarting" ? "Restarting…" : "Restart"}
          </button>
        )}
        {askMove}
      </>
    );
  }
  // An ask is answered by number, here or in its field; a plain reply would leave it open.
  // Its options are equals, so none is the one Enter presses.
  if (askNumber(item) !== null)
    return item.choices.map((c) => (
      <button key={c.id} type="button" className="btn" data-busy={working(c.label)} onClick={() => act.onResolve(item, c.id)}>
        {c.label}
      </button>
    ));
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
      <>
        <button type="button" className="btn" onClick={() => act.onOpenSeat(seat)}>
          Open terminal
        </button>
        {askMove}
      </>
    ) : null;
  }
  return (
    <>
      {link?.to === "task" && (
        <button type="button" className="btn" onClick={() => act.onOpenTask(link.number)}>
          Open #{link.number}
        </button>
      )}
      {link?.to === "terminal" && (
        <button type="button" className="btn" onClick={() => act.onOpenSeat(link.seat)}>
          Open terminal
        </button>
      )}
      {link?.to === "handover" && (
        <button type="button" className="btn" onClick={() => act.onReadHandover(link.seat)}>
          Read handover
        </button>
      )}
      {item.choices.length === 0 ? (
        <button type="button" className="btn" data-main data-busy={working("Got it")} onClick={() => act.onResolve(item, "ack")}>
          Got it
        </button>
      ) : (
        // The first choice is the main action: filled, at the right edge (D-307).
        [...item.choices.slice(1), item.choices[0]].map((c) => (
          <button
            key={c.id}
            type="button"
            // A destructive choice is bordered with error text even when it comes first (D-312).
            className={destructive(c.id) ? "btn btn--danger" : c === item.choices[0] ? "btn btn--primary" : "btn"}
            data-main={c === item.choices[0] || undefined}
            data-destructive={destructive(c.id) || undefined}
            data-busy={working(c.label)}
            onClick={() => act.onResolve(item, c.id)}
          >
            {c.label}
          </button>
        ))
      )}
    </>
  );
}

function itemWhy(item: NeedsYouItem): string | undefined {
  if (item.kind === "prompt") return item.seat ? `${item.seat} asks` : undefined;
  if (item.kind === "pane" || item.source === "derived") return item.detail;
  return item.ask ?? (item.seat ? item.seat : undefined);
}

function Result({ f }: { f?: RowFeedback }) {
  if (!f) return null;
  if (f.busy) return <span className="vh need__busy" role="status">{f.busy}…</span>;
  if (f.bad) return <span className="act-result act-result--bad" role="alert">{f.bad}</span>;
  if (f.ok) return <span className="act-result act-result--ok" role="status">{f.ok}</span>;
  return null;
}

interface NeedsYouStripProps {
  items: NeedsYouItem[];
  actions?: ReactNode;
  notice?: ReactNode;
  act: NeedsYouActions;
  /// Each row's action state, by item key.
  feedback?: Record<string, RowFeedback>;
  /// Rows the hub just resolved, kept a moment with their result.
  resolved?: { item: NeedsYouItem; text: string }[];
  /// The first fetch has not answered yet: no "nothing waiting" before it does.
  loading?: boolean;
  /// The last action's failure that belongs to no row.
  error?: string | null;
}

export function NeedsYouStrip({ items, actions, notice, act, feedback = {}, resolved = [], loading = false, error }: NeedsYouStripProps) {
  return (
    <section className="ov-section" aria-label="Needs you">
      <header className="ov-head">
        <h2 className="ov-title">Needs you</h2>
        {items.length > 0 && <span className="ov-count">{items.length}</span>}
        <span className="ov-grow" />
        {actions}
      </header>
      {notice}
      {error && (
        <p className="needs__error act-result act-result--bad" role="alert">
          {error}
        </p>
      )}
      {items.length === 0 && resolved.length === 0 ? (
        !notice &&
        !error &&
        (loading ? <p className="needs__calm">Checking what needs you…</p> : <p className="needs__calm">Nothing is waiting on you.</p>)
      ) : (
        <ul className="needs">
          {resolved
            .filter((r) => !items.some((i) => i.key === r.item.key))
            .map(({ item, text }) => (
              <li key={`done:${item.key}`} className="need need--done">
                <span className="need__body">
                  <span className="need__what">
                    <span className="need__kind">{kindLabel(item)}</span>
                    {titleOf(item)}
                  </span>
                  <span className="act-result act-result--ok" role="status">
                    {text}
                  </span>
                </span>
                <span className="need__acts" />
              </li>
            ))}
          {items.map((item, i) => {
            const f = feedback[item.key];
            // R writes to the seat; an ask is answered in its own field.
            const seat = askNumber(item) === null ? item.seat : null;
            return (
              <li
                key={item.key}
                className={`need${i === 0 ? " need--fresh" : ""}`}
                tabIndex={-1}
                data-seat={seat ?? undefined}
                aria-keyshortcuts={seat ? "J K Enter R" : "J K Enter"}
              >
                <span className="need__body">
                  <Tip text={titleOf(item)}>
                    <span className="need__what">
                      <span className="need__kind">{kindLabel(item)}</span>
                      {titleOf(item)}
                    </span>
                  </Tip>
                  {itemWhy(item) && <span className="need__why">{itemWhy(item)}</span>}
                  <Result f={f} />
                </span>
                <span className="need__acts" aria-busy={f?.busy ? true : undefined}>
                  {f?.busy ? <fieldset className="need__hold" disabled>{itemActions(item, act, f.busy)}</fieldset> : itemActions(item, act)}
                </span>
                {isQuestion(item) && <QuestionAnswer item={item} onAnswered={(a) => act.onAnswered?.(item, a)} />}
              </li>
            );
          })}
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
  /// Workers moved at a usage limit, with what they ran before (D-508).
  moves?: Partial<Record<PaneId, Move>>;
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

/// The harness a moved worker left, or the model when the harness stayed (D-508).
const movedFrom = (was: string, now?: string) => {
  const [harness, ...model] = was.split("/");
  return harness === now && model.length > 0 ? model.join("/") : seatLabel(harness, undefined);
};

export function SeatRows({ seats, panes, statuses, attention, board, lineage, gauges, suspensions = {}, moves = {}, onOpenSeat, onOpenTask }: SeatRowsProps) {
  const overlapsOf = overlapTags(board, lineage);
  return (
    <section className="ov-section" aria-label="Seats">
      <header className="ov-head">
        <h2 className="ov-title">Seats</h2>
        <span className="ov-count">{seatCount(seats.length, seats.filter((s) => suspensions[s]).length)}</span>
      </header>
      <ul className="seats">
        {seats.map((seat) => {
          const identity = panes[seat];
          const task = currentTask(ownedBy(board, seat, lineage));
          const file = task ? declaredFiles(task)[0] : undefined;
          const meets = overlapsOf.get(seat) ?? [];
          const context = contextOf(gauges, seat);
          const off = suspensions[seat];
          const moved = moves[seat];
          return (
            <li
              key={seat}
              className={`seat${off ? " seat--off" : ""}`}
              onClick={() => onOpenSeat(seat)}
              tabIndex={-1}
              data-seat={seat}
              aria-keyshortcuts="J K Enter R"
            >
              <span className="seat__col">
                <span className="seat__name">{seat}</span>
                {identity && <span className="seat__sub">{seatLabel(identity.harness, identity.model)}</span>}
                {moved && (
                  <span className="seat__sub" title={`It ran ${moved.from} until its usage limit.`}>
                    moved from {movedFrom(moved.from, identity?.harness)}
                    {moved.at ? ` ${clock(moved.at)}` : ""}
                  </span>
                )}
              </span>
              {off ? (
                <span className="seat__col" title={off.reason}>
                  <span className="seat__word">suspended</span>
                  <span className="seat__sub">
                    by {off.by}
                    {off.at ? ` ${clock(off.at)}` : ""}
                  </span>
                </span>
              ) : (
                <span className="seat__col">
                  <Word status={statuses[seat] ?? "idle"} attention={attention[seat]} />
                  {context && <span className="seat__sub">{context}</span>}
                </span>
              )}
              <span className="seat__col">
                {task ? (
                  <Tip text={`#${task.number} ${task.block.outcome}`}>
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
                  </Tip>
                ) : (
                  <span className="seat__task seat__task--none">no task held</span>
                )}
                {meets.length > 0 ? (
                  <Tip text={meets.map((tag) => `overlaps ${tag}`).join(" · ")}>
                    <span className="seat__sub">
                      {meets.map((tag, i) => (
                        <span key={tag} className="seat__overlap">
                          {i > 0 ? " · " : ""}overlaps {tag}
                        </span>
                      ))}
                    </span>
                  </Tip>
                ) : (
                  file && (
                    <Tip text={file}>
                      <span className="seat__sub">{file}</span>
                    </Tip>
                  )
                )}
              </span>
            </li>
          );
        })}
      </ul>
      <p className="seats__note">orch adds and suspends seats as the work needs. Each seat writes only in its own worktree and reaches only your allowed hosts.</p>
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
        <span className="ov-count">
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
