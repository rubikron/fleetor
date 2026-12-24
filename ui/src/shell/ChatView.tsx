// A pane read as a chat (D-255, D-383), rendered from its transcript. The TUI
// stays the real agent: anything chat cannot show is one click away in Terminal.

import { useLayoutEffect, useRef, type ReactNode } from "react";
import { turnOpen, type ShownItem } from "../fleet/chat";
import { OPERATOR } from "../fleet/types";

/// No update for this long during an open turn offers the terminal.
export const QUIET_HINT_MS = 40_000;

export type PaneMode = "chat" | "terminal";

export function ModeToggle({ mode, chatOk, onMode }: { mode: PaneMode; chatOk: boolean; onMode: (mode: PaneMode) => void }) {
  return (
    <span className="seg" role="group" aria-label="View">
      <button
        type="button"
        className={`seg__opt${mode === "chat" ? " seg__opt--on" : ""}`}
        disabled={!chatOk}
        title={chatOk ? undefined : "This pane has no transcript to read yet"}
        onClick={() => onMode("chat")}
      >
        Chat
      </button>
      <button type="button" className={`seg__opt${mode === "terminal" ? " seg__opt--on" : ""}`} onClick={() => onMode("terminal")}>
        Terminal
      </button>
    </span>
  );
}

function Item({ item }: { item: ShownItem }) {
  switch (item.kind) {
    case "typed":
      return (
        <div className="chat__msg chat__msg--mine">
          <span className="chat__who mono">you · terminal</span>
          {item.text}
        </div>
      );
    case "fleet":
      return (
        <div className={`chat__msg${item.from === OPERATOR ? " chat__msg--mine" : " chat__msg--fleet"}`}>
          <span className="chat__who mono">
            {item.from === OPERATOR ? "you" : item.from}
            {item.to_all ? " → all" : ""}
          </span>
          {item.text}
        </div>
      );
    case "assistant":
      return <div className="chat__text">{item.text}</div>;
    case "tool":
      return (
        <details className={`chat__tool${item.done?.failed ? " chat__tool--failed" : ""}`}>
          <summary>
            <span className="chat__tool-name mono">{item.name}</span>
            <span className="chat__tool-what mono">{item.what}</span>
            <span className="chat__tool-state mono">{item.done ? (item.done.failed ? "failed" : "done") : "running"}</span>
          </summary>
          {item.done?.output && <pre className="chat__out">{item.done.output}</pre>}
        </details>
      );
    case "ask":
      return (
        <div className="chat__text chat__asked">
          <span className="chat__who mono">asked you</span>
          {item.question}
          {item.done && <span className="chat__answered mono"> · answered</span>}
        </div>
      );
    case "divider":
      return <div className="chat__divider mono">{item.text}</div>;
    case "error":
      return <div className="chat__error mono">{item.text}</div>;
  }
}

interface ChatViewProps {
  items: ShownItem[];
  modifiedMs: number | null;
  now: number;
  onTerminal: () => void;
  /// S3's worktree viewer (D-264) mounts here.
  side?: ReactNode;
}

export function ChatView({ items, modifiedMs, now, onTerminal, side }: ChatViewProps) {
  const listRef = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  useLayoutEffect(() => {
    const list = listRef.current;
    if (list && pinned.current) list.scrollTop = list.scrollHeight;
  }, [items]);
  const asking = [...items].reverse().find((i) => i.kind === "ask" && !i.done);
  const quietFor = modifiedMs === null ? 0 : now - modifiedMs;
  const quiet = !asking && turnOpen(items) && quietFor > QUIET_HINT_MS;
  return (
    <div className={`chat${side ? " chat--with-side" : ""}`}>
      <div
        className="chat__list"
        ref={listRef}
        onScroll={(e) => {
          const el = e.currentTarget;
          pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
      >
        {items.length === 0 && <p className="chat__empty">Nothing in the transcript yet.</p>}
        {items.map((item) => (
          <Item key={item.id} item={item} />
        ))}
        {asking && asking.kind === "ask" && (
          <div className="chat__banner chat__banner--ask" role="status">
            <span>A question is waiting in the terminal: {asking.question}</span>
            <button type="button" className="btn" onClick={onTerminal}>
              Open terminal
            </button>
          </div>
        )}
        {quiet && (
          <div className="chat__banner" role="status">
            <span>No update for {Math.floor(quietFor / 1000)} s. The terminal may show something chat can't.</span>
            <button type="button" className="btn" onClick={onTerminal}>
              Open terminal
            </button>
          </div>
        )}
      </div>
      {side && <aside className="chat__side">{side}</aside>}
    </div>
  );
}
