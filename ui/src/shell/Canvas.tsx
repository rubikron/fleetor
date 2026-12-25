// A seat's body in the centre (D-307): its chat over its composer. Its terminal
// sits in the right panel's bottom strip, which replaces the Chat | Terminal toggle.

import { useState } from "react";
import { ChatInput, ChatView } from "./ChatView";
import { useChat } from "../fleet/chat";
import { OPERATOR, type PaneId } from "../fleet/types";
import { sendAsOperator } from "../fleet/api";

const LOST_AFTER_MS = 8_000;
import type { ReactNode } from "react";

export interface PaneModes {
  /// What an open permission dialog asks for (D-453).
  permission: (pane: PaneId) => string | undefined;
  now: number;
  /// Shows the seat's terminal in the bottom strip.
  onTerminal: (pane: PaneId) => void;
  /// When this run started: a turn left open before it is the last run's, not this one's.
  runStart?: number;
  /// The seat's terminal has gone idle or quiet.
  settled?: (pane: PaneId) => boolean;
  /// A seat's harness by its display name.
  hint?: (pane: PaneId) => string | undefined;
}

/// `label` is the composer's read-only seat line, e.g. "orch · Claude Code · opus".
export function SeatView({ pane, off, modes, label, suspended = false }: { pane: PaneId; off: boolean; modes: PaneModes; label?: string; suspended?: boolean }) {
  if (off) return <div className="pane-off mono">{pane} is off in this fleet</div>;
  return <LiveSeat pane={pane} modes={modes} label={label} suspended={suspended} />;
}

function LiveSeat({ pane, modes, label, suspended }: { pane: PaneId; modes: PaneModes; label?: string; suspended: boolean }) {
  const chat = useChat(pane, true);
  // A sent message shows at once and gives way when the transcript carries the same words (D-483).
  // One the transcript never takes while the seat sits idle was lost, e.g. to a prompt in the terminal.
  const [sent, setSent] = useState<{ id: string; text: string; base: number; len: number; at: number }[]>([]);
  const said = (text: string) =>
    chat.items.filter((i) => (i.kind === "typed" || (i.kind === "fleet" && i.from === OPERATOR)) && i.text.trim() === text.trim()).length;
  const landed = (m: (typeof sent)[number]) => (m.text.startsWith("/") ? chat.items.length > m.len : said(m.text) > m.base);
  const waiting = sent.filter((m) => !landed(m));
  const lost = waiting.filter((m) => modes.now - m.at > LOST_AFTER_MS && modes.settled?.(pane) && !m.text.startsWith("/"));
  const pending = waiting.filter((m) => !lost.includes(m));
  const items = pending.length ? [...chat.items, ...pending.map((m) => ({ id: m.id, kind: "typed" as const, text: m.text }))] : chat.items;
  const onSent = (text: string) =>
    setSent([...waiting.filter((m) => m.text.trim() !== text.trim()), { id: `sent-${Date.now()}`, text, base: said(text), len: chat.items.length, at: Date.now() }]);
  return (
    <section className="seat-view" aria-label={pane}>
      {chat.supported === false ? (
        <div className="seat-view__nochat">
          <p>{pane}&apos;s harness has no chat to read. Its terminal is in the strip below.</p>
          <button type="button" className="btn" onClick={() => modes.onTerminal(pane)}>
            Open terminal
          </button>
        </div>
      ) : (
        <ChatView
          items={items}
          lost={lost.map((m) => m.text)}
          onResend={(text) => {
            void sendAsOperator(pane, text).then((r) => r.outcome === "accepted" && onSent(text)).catch(() => {});
          }}
          empty={chat.empty}
          modifiedMs={chat.modifiedMs}
          permission={modes.permission(pane)}
          now={modes.now}
          runStart={modes.runStart}
          hint={modes.hint}
          onTerminal={() => modes.onTerminal(pane)}
        />
      )}
      {suspended ? (
        <p className="seat-view__suspended">{pane} is suspended. Resume it to send it a message.</p>
      ) : (
        <ChatInput pane={pane} label={label} onSent={onSent} />
      )}
    </section>
  );
}

interface StopConfirmProps {
  stopping: boolean;
  /// Why the last Stop failed, as the backend said it.
  error?: string | null;
  /// Blocks not yet accepted, which the review will list as open.
  openBlocks: number;
  onConfirm: () => void;
  onCancel: () => void;
}

/// Stop fleet asks once, in place, under the needs-you head (D-384); nothing is sent to an agent (D-110).
const WORDS = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];

/// The prototype's confirm card (D-305): what stops, what is kept, and what the review will show.
export function StopConfirm({ stopping, error, openBlocks, onConfirm, onCancel }: StopConfirmProps) {
  const open =
    openBlocks > 0
      ? ` ${WORDS[openBlocks] ?? openBlocks} open block${openBlocks === 1 ? "" : "s"} appear${openBlocks === 1 ? "s" : ""} in the review as open, not failed.`
      : "";
  return (
    <div className="stop-confirm" role="group" aria-label="Stop the fleet">
      <b className="stop-confirm__title">Stop the fleet?</b>
      <p className="stop-confirm__body">
        Every seat stops. Branches, worktrees and receipts are kept in the fleet&apos;s clone; your folder is untouched until you land.
        {open}
      </p>
      {error && (
        <span className="act-result act-result--bad stop-confirm__error" role="alert">
          Stop failed: {error}
        </span>
      )}
      <span className="stop-confirm__acts" aria-busy={stopping || undefined}>
        <button type="button" className="btn btn--danger" onClick={onConfirm} disabled={stopping}>
          {stopping ? "Stopping…" : "Stop and review"}
        </button>
        <button type="button" className="btn" onClick={onCancel} disabled={stopping}>
          Keep running
        </button>
      </span>
    </div>
  );
}

interface PanelProps {
  title: string;
  actions?: ReactNode;
  children: ReactNode;
}

export function Panel({ title, actions, children }: PanelProps) {
  return (
    <div className="panel">
      <header className="panel__head">
        <h2 className="panel__title">{title}</h2>
        <span className="panel__grow" />
        {actions}
      </header>
      <div className="panel__body">{children}</div>
    </div>
  );
}

const DEFAULT_REASON = "suspended by the operator";

interface SuspendAskProps {
  pane: PaneId;
  busy: boolean;
  error: string | null;
  onSuspend: (reason: string) => void;
  onCancel: () => void;
}

/// Suspend asks once, in place, like Stop (D-458): what stops, what stays, and an optional reason.
export function SuspendAsk({ pane, busy, error, onSuspend, onCancel }: SuspendAskProps) {
  const [reason, setReason] = useState("");
  return (
    <div className="stop-confirm suspend-ask" role="group" aria-label={`Suspend ${pane}`}>
      <b className="stop-confirm__title">Suspend {pane}?</b>
      <p className="stop-confirm__body">Its process stops; its worktree, branch and session stay, and its open claims are released.</p>
      <input
        className="suspend-ask__reason"
        value={reason}
        placeholder={DEFAULT_REASON}
        aria-label="Reason"
        onChange={(e) => setReason(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") onSuspend(reason.trim() || DEFAULT_REASON);
          if (e.key === "Escape") onCancel();
        }}
      />
      <span className="stop-confirm__acts" aria-busy={busy || undefined}>
        <button type="button" className="btn" disabled={busy} onClick={onCancel}>
          Keep it running
        </button>
        <button type="button" className="btn btn--primary" disabled={busy} onClick={() => onSuspend(reason.trim() || DEFAULT_REASON)}>
          {busy ? "Suspending…" : "Suspend"}
        </button>
      </span>
      {error && (
        <p className="suspend-ask__error act-result act-result--bad" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
