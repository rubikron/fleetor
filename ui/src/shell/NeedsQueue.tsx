// Needs you as a queue (D-310, D-459): the most urgent item open on the panel with
// no card, the rest one line each under "Then N". The open item changes only when
// the operator acts, presses Next or picks a line; arrivals join the queue quietly.

import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { NeedsYouItem } from "../fleet/needsYou";
import type { AttentionMap, PaneId } from "../fleet/types";
import { paneWord } from "../lib/attention";
import type { NeedsYouActions } from "./Overview";

/// Blocked first, then questions, then notices (D-310).
export type Weight = 0 | 1 | 2;
const LABEL = ["Blocked", "Question", "Notice"] as const;
/// A held action can be undone for this long before it is sent (D-459).
export const UNDO_MS = 5000;
/// Queue lines shown before "N more".
const SHOWN = 5;

export function weightOf(item: NeedsYouItem): Weight {
  // A cap the order set stops the work; a plan running out is a notice, like a rate limit.
  if (item.kind === "limit" && item.source !== "derived") return 0;
  if (item.kind === "pane" && ["waiting for permission", "errored", "exited"].includes(item.text)) return 0;
  if (item.kind === "prompt" || item.kind === "trigger") return 1;
  return 2;
}

/// Ordered by weight, oldest first within each; `since` is when each key was first seen.
export function queueOrder(items: NeedsYouItem[], since: (item: NeedsYouItem) => number): NeedsYouItem[] {
  return [...items].sort((a, b) => weightOf(a) - weightOf(b) || since(a) - since(b) || a.key.localeCompare(b.key));
}

export function titleOf(item: NeedsYouItem): string {
  return item.kind === "pane" && item.seat ? `${item.seat} is ${item.text}` : item.text;
}

export function sourceOf(item: NeedsYouItem): string {
  if (item.seat) return item.seat;
  if (item.link?.to === "task") return `block ${item.link.number}`;
  return "the fleet";
}

const contextOf = (item: NeedsYouItem): string | undefined => (item.source === "derived" || item.kind === "pane" ? item.detail : (item.ask ?? undefined));

export function ageOf(ms: number, now: number): string {
  const m = Math.max(0, Math.floor((now - ms) / 60_000));
  if (m < 1) return "now";
  return m < 60 ? `${m}m` : `${Math.floor(m / 60)}h`;
}

/// The main action ↵ takes: the first choice, else the item's own way in.
export interface MainAction {
  label: string;
  run: () => void;
  /// A choice the hub records; held for Undo before it is sent.
  choice?: string;
}

export function actionsOf(item: NeedsYouItem, act: NeedsYouActions): MainAction[] {
  const seat = item.seat;
  if (item.source !== "derived" && item.kind !== "pane" && item.choices.length > 0) {
    return item.choices.map((c) => ({ label: c.label, choice: c.id, run: () => act.onResolve(item, c.id) }));
  }
  const out: MainAction[] = [];
  if (item.kind === "prompt" && seat) out.push({ label: "Reply", run: () => act.onReply(seat) });
  else if (seat) out.push({ label: "Open terminal", run: () => act.onOpenSeat(seat) });
  if (item.kind === "pane" && item.text === "exited" && seat) out.push({ label: "Restart", run: () => act.onRestart(seat) });
  if (item.link?.to === "task") {
    const n = item.link.number;
    out.push({ label: `Open #${n}`, run: () => act.onOpenTask(n) });
  }
  return out;
}

export interface ResultLine {
  text: string;
  /// While the action is held, Undo takes it back.
  undo?: () => void;
}

interface QueueViewProps {
  open: NeedsYouItem | null;
  /// The open item cleared by itself: why, and Next.
  cleared?: string;
  place?: { at: number; of: number };
  queue: NeedsYouItem[];
  fresh: Set<string>;
  result?: ResultLine | null;
  expanded: boolean;
  now: number;
  since: (item: NeedsYouItem) => number;
  actions: MainAction[];
  onAction: (a: MainAction) => void;
  onDismiss?: () => void;
  onNext: () => void;
  onPrev: () => void;
  onPick: (key: string) => void;
  onMore: () => void;
  notice?: ReactNode;
}

const Kbd = ({ k }: { k: string }) => <span className="nq__kbd mono">{k}</span>;

/// Needs you, drawn from state; NeedsQueue keeps the state.
export function QueueView({ open, cleared, place, queue, fresh, result, expanded, now, since, actions, onAction, onDismiss, onNext, onPrev, onPick, onMore, notice }: QueueViewProps) {
  const shown = expanded ? queue : queue.slice(0, SHOWN);
  const fresh_n = queue.filter((i) => fresh.has(i.key)).length;
  return (
    <section className="ov-section nq" aria-label="Needs you">
      <h2 className="nq__head">Needs you</h2>
      {notice}
      {result && (
        <p className="nq__result" role="status">
          <span className="nq__result-text">{result.text}</span>
          {result.undo && (
            <button type="button" className="nq__undo" onClick={result.undo}>
              Undo <Kbd k="⌘Z" />
            </button>
          )}
        </p>
      )}
      {!open && !notice ? (
        <div className="nq__clear">
          <b>You&apos;re clear</b>
          <span>Decisions that need you show up here.</span>
        </div>
      ) : open ? (
        <div className={!cleared && weightOf(open) === 0 ? "nq__open nq__open--blocked" : "nq__open"}>
          <div className="nq__meta">
            <span className={cleared ? "nq__kind" : weightOf(open) === 0 ? "nq__kind nq__kind--blocked" : "nq__kind"}>
              {cleared ? "Cleared" : LABEL[weightOf(open)]}
            </span>
            <span className="nq__src"> · {sourceOf(open)}</span>
            <span className="nq__grow" />
            {place && (
              <span className="nq__place mono">
                {place.at} of {place.of}
              </span>
            )}
            <button type="button" className="ghost nq__step" onClick={onPrev} aria-label="Previous" title="Previous (↑)">
              ↑
            </button>
            <button type="button" className="ghost nq__step" onClick={onNext} aria-label="Next" title="Next (↓)">
              ↓
            </button>
          </div>
          <p className="nq__title">{titleOf(open)}</p>
          {(cleared ?? contextOf(open)) && <p className="nq__context">{cleared ?? contextOf(open)}</p>}
          <div className="nq__acts">
            {cleared ? (
              <button type="button" className="btn btn--primary" onClick={onNext}>
                Next <Kbd k="↵" />
              </button>
            ) : (
              <>
                {actions.map((a, i) => (
                  <button key={a.label} type="button" className={i === 0 ? "btn btn--primary" : "btn"} onClick={() => onAction(a)}>
                    {a.label}
                    {i === 0 && <Kbd k="↵" />}
                  </button>
                ))}
                {onDismiss && (
                  <button type="button" className="btn" onClick={onDismiss}>
                    Dismiss <Kbd k="E" />
                  </button>
                )}
              </>
            )}
            <span className="nq__grow" />
            <span className="nq__age mono">{ageOf(since(open), now)}</span>
          </div>
        </div>
      ) : null}
      {queue.length > 0 && (
        <div className="nq__queue">
          <div className="nq__then">
            Then <span className="mono">{queue.length}</span>
            <span className="nq__grow" />
            {fresh_n > 0 && <span className="nq__new">{fresh_n} new</span>}
          </div>
          {shown.map((item) => (
            <button key={item.key} type="button" className={["nq__line", fresh.has(item.key) && "nq__line--new", weightOf(item) === 0 && "nq__line--blocked"].filter(Boolean).join(" ")} onClick={() => onPick(item.key)}>
              {weightOf(item) === 0 && <span className="nq__kind nq__kind--blocked">Blocked </span>}
              <span className="nq__line-text">{titleOf(item)}</span>
              <span className="nq__line-src mono">{sourceOf(item)}</span>
            </button>
          ))}
          {!expanded && queue.length > SHOWN && (
            <button type="button" className="nq__more" onClick={onMore}>
              {queue.length - SHOWN} more
            </button>
          )}
        </div>
      )}
    </section>
  );
}

interface NeedsQueueProps {
  items: NeedsYouItem[];
  act: NeedsYouActions;
  attention: AttentionMap;
  now: number;
  /// Shown in place of the queue's head line, e.g. Stop's confirm.
  notice?: ReactNode;
  /// Holds a hub choice before it is sent; the default sends after UNDO_MS.
  hold?: (send: () => void) => { cancel: () => void };
  /// How many still need the operator, after dismissals and held actions.
  onCount?: (n: number) => void;
}

const holdFor = (send: () => void) => {
  const id = window.setTimeout(send, UNDO_MS);
  return { cancel: () => window.clearTimeout(id) };
};

export function NeedsQueue({ items, act, attention, now, notice, hold = holdFor, onCount }: NeedsQueueProps) {
  // When each key first showed here, and when the operator last looked: later arrivals are new.
  const appeared = useRef(new Map<string, number>());
  const lookedAt = useRef<number | null>(null);
  const clock = Date.now();
  for (const i of items) if (!appeared.current.has(i.key)) appeared.current.set(i.key, clock);
  if (lookedAt.current === null && items.length > 0) lookedAt.current = clock;
  // Age and order go by when the hub raised it, else by when it showed here.
  const since = useCallback((i: NeedsYouItem) => (i.raised_ms > 1e12 ? i.raised_ms : (appeared.current.get(i.key) ?? i.raised_ms)), []);

  // Locally dismissed derived items, by key and text: the same state stays dismissed (D-459).
  const [dismissed, setDismissed] = useState<Set<string>>(() => new Set());
  const [held, setHeld] = useState<Set<string>>(() => new Set());
  const sig = (i: NeedsYouItem) => `${i.key}\u0000${i.text}`;
  const live = useMemo(() => items.filter((i) => !dismissed.has(sig(i)) && !held.has(i.key)), [items, dismissed, held]);
  const ordered = useMemo(() => queueOrder(live, since), [live, since]);
  useEffect(() => onCount?.(ordered.length), [ordered.length, onCount]);

  const [openKey, setOpenKey] = useState<string | null>(null);
  const snap = useRef<NeedsYouItem | null>(null);
  const [, setLook] = useState(0);
  const [result, setResult] = useState<ResultLine | null>(null);
  const [expanded, setExpanded] = useState(false);

  const current = ordered.find((i) => i.key === openKey) ?? null;
  if (current) snap.current = current;
  const clearedItem = openKey !== null && !current && snap.current?.key === openKey ? snap.current : null;
  // Nothing open yet (or after an action): the first in order opens.
  const open = current ?? clearedItem ?? ordered[0] ?? null;
  useEffect(() => {
    if (openKey === null && open) setOpenKey(open.key);
  }, [openKey, open]);

  const markSeen = () => {
    lookedAt.current = Date.now();
    setLook((n) => n + 1);
  };
  const step = (by: 1 | -1) => {
    markSeen();
    if (clearedItem) {
      setOpenKey(ordered[0]?.key ?? null);
      return;
    }
    if (!open || ordered.length === 0) return;
    const at = ordered.findIndex((i) => i.key === open.key);
    setOpenKey(ordered[(at + by + ordered.length) % ordered.length].key);
  };
  const advance = (from: string) => {
    markSeen();
    const rest = ordered.filter((i) => i.key !== from);
    setOpenKey(rest[0]?.key ?? null);
  };

  const run = (item: NeedsYouItem, a: MainAction) => {
    if (!a.choice) {
      a.run();
      return;
    }
    // A hub choice is held for Undo, then sent; the next item opens now (D-459).
    setHeld((h) => new Set(h).add(item.key));
    const restore = () => {
      setHeld((h) => {
        const next = new Set(h);
        next.delete(item.key);
        return next;
      });
      setOpenKey(item.key);
      setResult(null);
    };
    const pending = hold(() => {
      a.run();
      setResult((r) => (r && r.undo === undo ? { text: r.text } : r));
    });
    const undo = () => {
      pending.cancel();
      restore();
    };
    setResult({ text: `${a.label} · ${titleOf(item)}`, undo });
    advance(item.key);
  };

  const dismiss = (item: NeedsYouItem) => {
    if (item.source !== "derived" && item.kind !== "pane") {
      run(item, { label: "Dismissed", choice: "ack", run: () => act.onResolve(item, "ack") });
      return;
    }
    const s = sig(item);
    setDismissed((d) => new Set(d).add(s));
    const undo = () => {
      setDismissed((d) => {
        const next = new Set(d);
        next.delete(s);
        return next;
      });
      setOpenKey(item.key);
      setResult(null);
    };
    setResult({ text: `Dismissed · ${titleOf(item)}`, undo });
    advance(item.key);
  };

  const actions = open && !clearedItem ? actionsOf(open, act) : [];
  const why = clearedItem
    ? clearedItem.kind === "pane" && clearedItem.seat
      ? `${clearedItem.seat} is ${paneWord("idle", attention[clearedItem.seat as PaneId])} now. Nothing to do.`
      : "Resolved elsewhere. Nothing to do."
    : undefined;

  // Keys (D-310): ↑ ↓ move, ↵ takes the main action, E dismisses, ⌘Z undoes.
  const keys = useRef<(e: KeyboardEvent) => void>(() => {});
  keys.current = (e: KeyboardEvent) => {
    const t = e.target;
    if (t instanceof Element && t.closest("input, textarea, select, [contenteditable='true'], .xterm")) return;
    if (e.metaKey && e.key.toLowerCase() === "z" && result?.undo) {
      e.preventDefault();
      result.undo();
    } else if (e.metaKey || e.ctrlKey || e.altKey) {
      return;
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      step(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      step(-1);
    } else if (e.key === "Enter" && open) {
      if (t instanceof HTMLButtonElement) return;
      e.preventDefault();
      if (clearedItem) step(1);
      else if (actions[0]) run(open, actions[0]);
    } else if (e.key.toLowerCase() === "e" && open && !clearedItem) {
      e.preventDefault();
      dismiss(open);
    }
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => keys.current(e);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const queue = ordered.filter((i) => i.key !== open?.key);
  const at = open && !clearedItem ? ordered.findIndex((i) => i.key === open.key) + 1 : 1;
  const of = ordered.length + (clearedItem ? 1 : 0);
  return (
    <QueueView
      open={open}
      cleared={why}
      place={open ? { at, of } : undefined}
      queue={queue}
      fresh={new Set(queue.filter((i) => (appeared.current.get(i.key) ?? 0) > (lookedAt.current ?? Infinity)).map((i) => i.key))}
      result={result}
      expanded={expanded}
      now={now}
      since={since}
      actions={actions}
      onAction={(a) => open && run(open, a)}
      onDismiss={open && !clearedItem ? () => dismiss(open) : undefined}
      onNext={() => step(1)}
      onPrev={() => step(-1)}
      onPick={(key) => {
        markSeen();
        setOpenKey(key);
      }}
      onMore={() => setExpanded(true)}
      notice={notice}
    />
  );
}
