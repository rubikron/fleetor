// A pane read as a chat (D-255, D-383), rendered from its transcript. The TUI
// stays the real agent: anything chat cannot show is one click away in Terminal.

import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Prose } from "../order/Prose";
import { sendAsOperator } from "../fleet/api";
import { useDraft } from "../fleet/composerDraft";
import { turnOpen, type ShownItem } from "../fleet/chat";
import { OPERATOR, type PaneId } from "../fleet/types";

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
        title={chatOk ? undefined : "This harness has no chat view yet"}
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

type Tool = Extract<ShownItem, { kind: "tool" }>;
type Row = { kind: "item"; item: ShownItem } | { kind: "work"; id: string; tools: Tool[] };

/// Consecutive tool calls fold into one "Worked" row.
export function chatRows(items: ShownItem[]): Row[] {
  const rows: Row[] = [];
  for (const item of items) {
    const last = rows[rows.length - 1];
    if (item.kind === "tool") {
      if (last?.kind === "work") last.tools.push(item);
      else rows.push({ kind: "work", id: item.id, tools: [item] });
    } else rows.push({ kind: "item", item });
  }
  return rows;
}

const VERB: Record<string, [string, string]> = {
  read: ["read", "file"],
  edited: ["edited", "file"],
  ran: ["ran", "command"],
  searched: ["searched", "time"],
};

export function workSummary(tools: Tool[]): string {
  const counts = new Map<string, number>();
  for (const t of tools) counts.set(t.name, (counts.get(t.name) ?? 0) + 1);
  const parts = [...counts.entries()].map(([name, n]) => {
    const [verb, noun] = VERB[name] ?? [`used ${name}`, ""];
    return noun ? `${verb} ${n} ${noun}${n === 1 ? "" : "s"}` : n === 1 ? verb : `${verb} ×${n}`;
  });
  const running = tools.some((t) => !t.done);
  const failed = tools.filter((t) => t.done?.failed).length;
  return `${running ? "Working" : "Worked"} · ${parts.join(", ")}${failed ? ` · ${failed} failed` : ""}`;
}

function Work({ tools }: { tools: Tool[] }) {
  return (
    <details className="chat__work">
      <summary className="chat__work-sum">{workSummary(tools)}</summary>
      <ul className="chat__tools">
        {tools.map((t) => (
          <li key={t.id} className={`chat__tool${t.done?.failed ? " chat__tool--failed" : ""}`}>
            <span className="chat__tool-name mono">{t.name}</span>
            <span className="chat__tool-what mono">{t.what}</span>
            <span className="chat__tool-state mono">{t.done ? (t.done.failed ? "failed" : "done") : "running"}</span>
            {t.done?.output && <pre className="chat__out">{t.done.output}</pre>}
          </li>
        ))}
      </ul>
    </details>
  );
}

function Mine({ text }: { text: string }) {
  return (
    <div className="chat__bubble">
      <span className="chat__who">you</span>
      {text}
    </div>
  );
}

function Item({ item, speaker }: { item: ShownItem; speaker?: string }) {
  switch (item.kind) {
    case "typed":
      return <Mine text={item.text} />;
    case "fleet":
      if (item.from === OPERATOR) return <Mine text={item.text} />;
      return (
        <div className="chat__fleet">
          <span className="chat__who">
            {item.from}
            {item.to_all ? " → all" : ""}
          </span>
          <Prose markdown={item.text} className="chat__prose" />
        </div>
      );
    case "assistant":
      return (
        <div className="chat__said">
          {speaker && <span className="chat__who">{speaker}</span>}
          <Prose markdown={item.text} className="chat__prose" />
        </div>
      );
    case "tool":
      return <Work tools={[item]} />;
    case "ask":
      return (
        <div className="chat__fleet">
          <span className="chat__who">asked you{item.done ? " · answered" : ""}</span>
          <Prose markdown={item.question} className="chat__prose" />
        </div>
      );
    case "divider":
      return <div className="chat__divider mono">{item.text}</div>;
    case "error":
      return <div className="chat__error mono">{item.text}</div>;
  }
}

/// Typed into the chat, sent through the hub as the operator: logged, and only ever `accepted` (D-381).
export function ChatInput({ pane }: { pane: PaneId }) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const [origin, setOrigin] = useState<string | null>(null);
  const boxRef = useRef<HTMLTextAreaElement>(null);
  useDraft(pane, (draft, from) => {
    setText(draft);
    setOrigin(from ?? null);
    setNote(null);
    boxRef.current?.focus();
  });
  useLayoutEffect(() => {
    const box = boxRef.current;
    if (!box) return;
    box.style.height = "auto";
    // A box measured while hidden reads 0; it keeps its natural height then.
    if (box.scrollHeight > 0) {
      // Cap at whole lines, so the box never ends on a sliced one.
      const style = getComputedStyle(box);
      const line = parseFloat(style.lineHeight) || 20;
      const pad = parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
      const cap = Math.floor((220 - pad) / line) * line + pad;
      box.style.height = `${Math.min(box.scrollHeight, cap)}px`;
    }
  }, [text]);

  async function send() {
    const body = text.trim();
    if (!body || busy) return;
    setBusy(true);
    try {
      const result = await sendAsOperator(pane, body);
      if (result.outcome === "accepted") {
        setText("");
        setOrigin(null);
        setNote({ ok: true, text: "accepted · reached the terminal" });
      } else {
        setNote({ ok: false, text: `${result.outcome} · ${result.detail ?? "the pane refused"}` });
      }
    } catch (e) {
      setNote({ ok: false, text: String(e) });
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      className="chat-input"
      onSubmit={(e) => {
        e.preventDefault();
        void send();
      }}
    >
      <div className="chat-input__frame">
        {origin && <div className="chat-input__draftnote">{origin}</div>}
        <textarea
          ref={boxRef}
          className="chat-input__box composer__input"
          rows={1}
          value={text}
          placeholder={`Message ${pane}…`}
          onChange={(e) => {
            setText(e.target.value);
            if (!e.target.value) setOrigin(null);
            if (note) setNote(null);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              void send();
            }
          }}
        />
        <button className="chat-input__send" type="submit" disabled={busy || !text.trim()} aria-label="Send">
          ↑
        </button>
      </div>
      {note && <span className={`chat-input__note${note.ok ? "" : " chat-input__note--bad"}`}>{note.text}</span>}
    </form>
  );
}

interface ChatViewProps {
  /// Labels the pane's own messages, as the prototype does.
  pane: PaneId;
  items: ShownItem[];
  /// The reader exists but the pane has no transcript yet.
  empty?: boolean;
  modifiedMs: number | null;
  /// An open permission dialog's subject; "" when it has none (D-452).
  permission?: string;
  now: number;
  onTerminal: () => void;
  /// S3's worktree viewer (D-264) mounts here.
  side?: ReactNode;
}

export function ChatView({ pane, items, empty, modifiedMs, permission, now, onTerminal, side }: ChatViewProps) {
  const listRef = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  useLayoutEffect(() => {
    const list = listRef.current;
    if (list && pinned.current) list.scrollTop = list.scrollHeight;
  }, [items]);
  const asking = [...items].reverse().find((i) => i.kind === "ask" && !i.done);
  const quietFor = modifiedMs === null ? 0 : now - modifiedMs;
  const quiet = !asking && permission === undefined && turnOpen(items) && quietFor > QUIET_HINT_MS;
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
        <div className="chat__column">
          {items.length === 0 && (
            <p className="chat__empty">{empty ? "No transcript yet. It starts with this pane's first message." : "Nothing in the transcript yet."}</p>
          )}
          {chatRows(items).map((row, i, rows) => {
            if (row.kind === "work") return <Work key={row.id} tools={row.tools} />;
            const prev = rows[i - 1];
            const first = row.item.kind === "assistant" && !(prev?.kind === "item" && prev.item.kind === "assistant");
            return <Item key={row.item.id} item={row.item} speaker={first ? pane : undefined} />;
          })}
          {asking && asking.kind === "ask" && (
            <div className="chat__banner chat__banner--ask" role="status">
              <span>A question is waiting in the terminal: {asking.question}</span>
              <button type="button" className="btn" onClick={onTerminal}>
                Open terminal
              </button>
            </div>
          )}
          {permission !== undefined && (
            <div className="chat__banner chat__banner--ask" role="status">
              <span>Waiting for your permission in the terminal{permission ? `: ${permission}` : "."}</span>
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
      </div>
      {side && <aside className="chat__side">{side}</aside>}
    </div>
  );
}
