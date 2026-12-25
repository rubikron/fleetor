// The overview (D-254, D-382): am I needed, is it moving, how close is the goal.
// Only needs-you takes colour and motion (D-258).

import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { currentTask, ownedBy } from "../components/MissionControl";
import { duration, useNow } from "../components/taskKit";
import { paneWord, quietFor } from "../lib/attention";
import type { TaskRecord } from "../fleet/board";
import { declaredFiles, overlaps } from "../fleet/overlap";
import type { ContextGaugeMap } from "../fleet/useContextGauge";
import { seatLabel } from "../lib/names";
import { Tip } from "./Tip";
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
}

/// An item that stops work until the operator answers (D-310): its kind reads "Blocked", outlined.
const urgent = (item: NeedsYouItem) => item.kind === "limit" || (item.kind === "pane" && item.text === "waiting for permission");

function kindLabel(item: NeedsYouItem): string {
  if (urgent(item)) return "Blocked";
  return item.kind === "prompt" ? "Question" : "Notice";
}

/// Where the item comes from. A limit with no seat halts every seat.
function sourceOf(item: NeedsYouItem): string | undefined {
  if (item.seat) return item.seat;
  if (item.link?.to === "task") return `block ${item.link.number}`;
  return item.kind === "limit" ? "all seats" : undefined;
}

const titleOf = (item: NeedsYouItem) => (item.kind === "pane" ? `${item.seat} is ${item.text}` : item.text);

const EnterHint = () => <kbd aria-hidden="true">↵</kbd>;

/// A choice that stops or discards work reads as destructive.
const destructive = (id: string) => /^(stop|kill|shelve|discard|delete)/.test(id);

function itemActions(item: NeedsYouItem, act: NeedsYouActions, busy?: string): ReactNode {
  const seat = item.seat;
  // The pressed button says it is working; CSS draws its ellipsis inside the button's own width.
  const working = (label: string) => busy === label || undefined;
  if (item.kind === "pane" && seat) {
    return (
      <>
        <button type="button" className="btn btn--primary" onClick={() => act.onOpenSeat(seat)}>
          Open terminal
          <EnterHint />
        </button>
        {item.text === "exited" && (
          <button type="button" className="btn" onClick={() => act.onRestart(seat)}>
            {busy === "Restarting" ? "Restarting…" : "Restart"}
          </button>
        )}
      </>
    );
  }
  if (item.kind === "prompt" && seat && item.choices.length === 0) {
    return (
      <button type="button" className="btn btn--primary" onClick={() => act.onReply(seat)}>
        Reply
        <EnterHint />
      </button>
    );
  }
  const link = item.link;
  if (item.source === "derived") {
    return seat ? (
      <button type="button" className="btn btn--primary" onClick={() => act.onOpenSeat(seat)}>
        Open terminal
        <EnterHint />
      </button>
    ) : null;
  }
  return (
    <>
      {item.choices.length === 0 ? (
        <button type="button" className="btn btn--primary" data-busy={working("Got it")} onClick={() => act.onResolve(item, "ack")}>
          Got it
          <EnterHint />
        </button>
      ) : (
        // The first choice is the main action: filled, and first (D-310).
        item.choices.map((c) => (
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
            {c === item.choices[0] && !destructive(c.id) && <EnterHint />}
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
  /// Items the hub just resolved, kept as one line with their result.
  resolved?: { item: NeedsYouItem; text: string }[];
  /// The first fetch has not answered yet: no "nothing waiting" before it does.
  loading?: boolean;
  /// The last action's failure that belongs to no row.
  error?: string | null;
}

/// The first fetches land within this; what they bring is not "new".
const SETTLE_MS = 2000;
/// Queue lines shown before "N more".
const QUEUE_MAX = 4;

/// The open item (D-310) changes only when the operator acts, steps or picks a line.
/// One that leaves by itself stays open as cleared until then.
function useLead({ items, feedback = {}, resolved = [], loading = false }: NeedsYouStripProps) {
  const [lead, setLead] = useState<NeedsYouItem | null>(null);
  const [seen, setSeen] = useState<Set<string> | null>(null);
  const [settled, setSettled] = useState(false);
  useEffect(() => {
    if (loading) return;
    const timer = window.setTimeout(() => setSettled(true), SETTLE_MS);
    return () => window.clearTimeout(timer);
  }, [loading]);

  const open = (item: NeedsYouItem | null) => {
    setLead(item);
    setSeen(new Set(items.map((i) => i.key)));
  };
  // A seat that asks again takes its earlier question's place.
  const live = lead && (items.find((i) => i.key === lead.key) ?? items.find((i) => i.kind === "prompt" && lead.kind === "prompt" && i.seat === lead.seat));
  const busy = !!lead && !!feedback[lead.key]?.busy;
  const answered = !!lead && (lead.kind === "prompt" || !!feedback[lead.key]?.ok || resolved.some((r) => r.item.key === lead.key));
  const gone = !!lead && !live && !answered;
  const shown = live ?? (gone ? lead : (items[0] ?? null));
  if (settled && shown !== lead) {
    if (live) setLead(live);
    else open(shown);
  }
  return { shown, live: !gone, cleared: gone && !busy, isNew: (i: NeedsYouItem) => seen !== null && !seen.has(i.key), open };
}

export function NeedsYouStrip(props: NeedsYouStripProps) {
  const { items, actions, notice, act, feedback = {}, resolved = [], loading = false, error } = props;
  const { shown, live, cleared, isNew, open } = useLead(props);
  const [all, setAll] = useState(false);
  const now = useNow();
  const section = useRef<HTMLElement>(null);
  // Opening another item replaces the row that held focus: it goes to the new row, or back to the arrow pressed.
  const refocus = useRef<string | null>(null);
  useEffect(() => {
    if (refocus.current) section.current?.querySelector<HTMLElement>(refocus.current)?.focus();
    refocus.current = null;
  }, [shown?.key]);

  const queue = items.filter((i) => i !== shown);
  const lines = all ? queue : queue.slice(0, QUEUE_MAX);
  const fresh = queue.filter(isNew).length;
  const at = shown && live ? items.indexOf(shown) : -1;
  const total = items.length + (live ? 0 : 1);
  const step = (by: 1 | -1) => {
    refocus.current = by === 1 ? "[data-step=next]" : "[data-step=previous]";
    open(items[(Math.max(at, by === 1 ? -1 : 0) + by + items.length) % items.length]);
  };
  const pick = (item: NeedsYouItem) => {
    refocus.current = ".need--lead";
    open(item);
  };
  const onLineKey = (e: KeyboardEvent, item: NeedsYouItem) => {
    if (e.key !== "Enter" || e.metaKey || e.ctrlKey || e.altKey) return;
    // The row keys (D-462) would act on the item this opens.
    e.preventDefault();
    e.stopPropagation();
    pick(item);
  };
  const f = shown ? feedback[shown.key] : undefined;
  const why = shown && (cleared ? "This cleared by itself. Nothing to do." : itemWhy(shown));
  const age = shown && (cleared ? "now" : shown.raised_ms > 0 ? duration(now - shown.raised_ms) : undefined);
  const rowKeys = (item: NeedsYouItem) => ({
    tabIndex: -1,
    "data-seat": item.seat ?? undefined,
    "aria-keyshortcuts": item.seat ? "J K Enter R" : "J K Enter",
  });

  return (
    <section className="ov-section ny" aria-label="Needs you" ref={section}>
      {notice && <div className="ny__notice">{notice}</div>}
      <header className="ov-head">
        <h2 className="ov-title">Needs you</h2>
        <span className="ov-grow" />
        {actions}
      </header>
      {error && (
        <p className="needs__error act-result act-result--bad" role="alert">
          {error}
        </p>
      )}
      {resolved
        .filter((r) => !items.some((i) => i.key === r.item.key))
        .map(({ item, text }) => (
          <p key={item.key} className="need need--done">
            <b className="act-result act-result--ok" role="status">{text}</b> {titleOf(item)}
          </p>
        ))}
      {!shown &&
        !notice &&
        !error &&
        (loading ? (
          <p className="needs__calm">Checking what needs you…</p>
        ) : (
          <p className="needs__calm">
            <b>You&apos;re clear</b>
            Decisions that need you show up here.
          </p>
        ))}
      {shown && (
        <ul className="needs">
          <li
            key={shown.key}
            className={`need need--lead${urgent(shown) && !cleared ? " need--urgent" : ""}`}
            // A held Enter that opened this item must not also act on it.
            onKeyDown={(e) => e.key === "Enter" && e.repeat && e.stopPropagation()}
            {...rowKeys(shown)}
          >
            <span className="need__top">
              <span className="need__kind">{cleared ? "Cleared" : kindLabel(shown)}</span>
              {sourceOf(shown) && (
                <>
                  <span className="need__sep">·</span>
                  <span>{sourceOf(shown)}</span>
                </>
              )}
              <span className="need__pos">
                {Math.max(at, 0) + 1} of {total}
                <button type="button" data-step="previous" aria-label="Previous" disabled={total < 2} onClick={() => step(-1)}>
                  ↑
                </button>
                <button type="button" data-step="next" aria-label="Next" disabled={total < 2} onClick={() => step(1)}>
                  ↓
                </button>
              </span>
            </span>
            <Tip text={titleOf(shown)}>
              <h3 className="need__what">{titleOf(shown)}</h3>
            </Tip>
            {why && <p className="need__why">{why}</p>}
            <span className="need__acts" aria-busy={f?.busy ? true : undefined}>
              {cleared ? (
                <button type="button" className="btn btn--primary" onClick={() => (items[0] ? pick(items[0]) : open(null))}>
                  Next
                  <EnterHint />
                </button>
              ) : f?.busy ? (
                <fieldset className="need__hold" disabled>{itemActions(shown, act, f.busy)}</fieldset>
              ) : (
                itemActions(shown, act)
              )}
              {age && <span className="need__age">{age}</span>}
            </span>
            <Result f={f} />
          </li>
        </ul>
      )}
      {queue.length > 0 && (
        <>
          <header className="ov-head ny__then">
            <h3 className="ov-title">Then</h3>
            <span className="ny__n">{queue.length}</span>
            <span className="ov-grow" />
            {fresh > 0 && <span>{fresh} new</span>}
          </header>
          <ul className="needs needs--queue">
            {lines.map((item) => (
              <li
                key={item.key}
                className={`need${urgent(item) ? " need--urgent" : ""}${isNew(item) ? " need--new" : ""}`}
                onClick={() => pick(item)}
                onKeyDown={(e) => e.target === e.currentTarget && onLineKey(e, item)}
                {...rowKeys(item)}
              >
                <Tip text={titleOf(item)}>
                  <span className="need__what">
                    {urgent(item) && <span className="need__kind">Blocked</span>}
                    {titleOf(item)}
                  </span>
                </Tip>
                <span className="need__who">{sourceOf(item)}</span>
              </li>
            ))}
          </ul>
          {queue.length > lines.length && (
            <button type="button" className="ny__more" onClick={() => setAll(true)}>
              {queue.length - lines.length} more
            </button>
          )}
        </>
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
