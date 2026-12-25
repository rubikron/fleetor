// A pane read as a chat (D-255, D-383), rendered from its transcript. The TUI
// stays the real agent: anything chat cannot show is one click away in Terminal.

import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Prose } from "../order/Prose";
import { sendAsOperator } from "../fleet/api";
import { useDraft } from "../fleet/composerDraft";
import { turnOpen, type ShownItem } from "../fleet/chat";
import { OPERATOR, type PaneId } from "../fleet/types";
import { fetchSlashItems, type SlashItem } from "../fleet/api";
import { builtinCommands, slashQuery, type SlashCommand } from "./slashCommands";
import { FOLD_AT, factOf } from "./fleetMessages";

/// No update for this long during an open turn offers the terminal.
export const QUIET_HINT_MS = 40_000;

type Tool = Extract<ShownItem, { kind: "tool" }>;
type Fleet = Extract<ShownItem, { kind: "fleet" }>;
type Row =
  | { kind: "item"; item: ShownItem }
  | { kind: "work"; id: string; tools: Tool[] }
  | { kind: "burst"; id: string; items: Fleet[] };

/// A seat's claim or receipt line: these fold; a seat's own words are always shown (D-317).
const factFromSeat = (item: ShownItem): item is Fleet => item.kind === "fleet" && item.from !== OPERATOR && factOf(item.text) !== null;

/// Consecutive tool calls fold into one "Worked" row.
/// Consecutive tool calls fold into one "Worked" row; a run of seats' messages folds into one burst (D-317).
export function chatRows(items: ShownItem[]): Row[] {
  const rows: Row[] = [];
  for (const item of items) {
    const last = rows[rows.length - 1];
    if (item.kind === "tool") {
      if (last?.kind === "work") last.tools.push(item);
      else rows.push({ kind: "work", id: item.id, tools: [item] });
    } else if (factFromSeat(item) && last?.kind === "burst") last.items.push(item);
    else if (factFromSeat(item)) rows.push({ kind: "burst", id: item.id, items: [item] });
    else rows.push({ kind: "item", item });
  }
  return rows.flatMap((r) => (r.kind === "burst" && r.items.length < FOLD_AT ? r.items.map((item) => ({ kind: "item" as const, item })) : [r]));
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

const CHEVRON = (
  <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden className="chat__chev">
    <path d="m6 4 4 4-4 4" />
  </svg>
);

const CLOCK = (
  <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden className="chat__think-icon">
    <circle cx="8" cy="8" r="5.5" />
    <path d="M8 5v3l2 1.5" />
  </svg>
);

/// One plain line with a chevron; a failure count reads in the error colour (D-307).
function Work({ tools }: { tools: Tool[] }) {
  const summary = workSummary(tools);
  const cut = summary.match(/ · (\d+ failed)$/);
  return (
    <details className="chat__work">
      <summary className="chat__work-sum">
        {CHEVRON}
        <span className="chat__work-text">
          {cut ? summary.slice(0, cut.index) : summary}
          {cut && (
            <>
              {" · "}
              <span className="chat__failed">{cut[1]}</span>
            </>
          )}
        </span>
      </summary>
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

/// The operator's own message: a right-hand bubble (D-307).
function Mine({ text }: { text: string }) {
  return <div className="chat__bubble">{text}</div>;
}

/// A seat's message (D-317): a verb's line is one fact row; its own words are an outlined card on the left.
function FleetMessage({ item, hint }: { item: Fleet; hint?: (pane: PaneId) => string | undefined }) {
  const fact = factOf(item.text);
  if (fact)
    return (
      <div className="chat__fact" title={fact.files ? `files: ${fact.files}` : undefined}>
        <span className="chat__fact-who">{item.from}</span>
        <span>{`${fact.verb} #${fact.task}`}</span>
        {fact.check && (
          <>
            <span className="chat__fact-sep">·</span>
            <span className={fact.check.ok ? "chat__fact-ok" : "chat__fact-bad"}>{fact.check.ok ? "check passed" : "check failed"}</span>
            {!fact.check.ok && (
              <>
                <span className="chat__fact-sep">·</span>
                <span>{fact.check.exit}</span>
              </>
            )}
          </>
        )}
        <span className="chat__fact-sep">·</span>
        <span className={fact.verb === "finished" ? "mono" : undefined}>{fact.what}</span>
      </div>
    );
  const h = hint?.(item.from);
  return (
    <div className="chat__fleet">
      <div className="chat__fleet-head">
        <span className="chat__fleet-who">{item.from}</span>
        {h && <span className="chat__fleet-hint mono">{h}</span>}
        <span className="chat__fleet-to">{item.to_all ? "→ all" : "→ you"}</span>
      </div>
      <div className="chat__fleet-body">
        <Prose markdown={item.text} className="chat__prose" />
      </div>
    </div>
  );
}

/// Three or more claim or receipt lines in a row fold into one line; the newest burst stays open (D-317).
function Burst({ items, open, hint }: { items: Fleet[]; open: boolean; hint?: (pane: PaneId) => string | undefined }) {
  const who = [...new Set(items.map((i) => i.from))].join(", ");
  return (
    <details className="chat__burst" open={open}>
      <summary className="chat__burst-sum">
        <span className="chat__burst-n">{`${items.length} updates from the fleet`}</span>
        <span>{` · ${who}`}</span>
      </summary>
      <div className="chat__burst-body">
        {items.map((item) => (
          <FleetMessage key={item.id} item={item} hint={hint} />
        ))}
      </div>
    </details>
  );
}

function Item({ item, hint }: { item: ShownItem; hint?: (pane: PaneId) => string | undefined }) {
  switch (item.kind) {
    case "typed":
      return <Mine text={item.text} />;
    case "fleet":
      if (item.from === OPERATOR) return <Mine text={item.text} />;
      return <FleetMessage item={item} hint={hint} />;
    case "assistant":
      return (
        <div className="chat__said">
          <Prose markdown={item.text} className="chat__prose" />
        </div>
      );
    case "tool":
      return <Work tools={[item]} />;
    case "ask":
      return (
        <div className="chat__said">
          <span className="chat__from">asked you{item.done ? " · answered" : ""}</span>
          <Prose markdown={item.question} className="chat__prose" />
        </div>
      );
    case "divider":
      return <div className="chat__divider">{item.text}</div>;
    case "error":
      return <div className="chat__error mono">{item.text}</div>;
  }
}

/// Typed into the chat, sent through the hub as the operator: logged, and only ever `accepted` (D-381).
export function ChatInput({ pane, label, onSent }: { pane: PaneId; label?: string; onSent?: (text: string) => void }) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const [origin, setOrigin] = useState<string | null>(null);
  const boxRef = useRef<HTMLTextAreaElement>(null);
  // The `/` menu (D-316): the harness's common commands and the folder's own.
  const [own, setOwn] = useState<SlashItem[]>([]);
  const [at, setAt] = useState(0);
  const [shut, setShut] = useState(false);
  useEffect(() => {
    let live = true;
    fetchSlashItems()
      .then((items) => live && setOwn(items))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [pane]);
  const query = shut ? null : slashQuery(text);
  const all: SlashCommand[] = [
    ...own.map((i) => ({ name: i.name, about: i.about ?? (i.kind === "skill" ? "A skill in this folder" : "A command in this folder"), arg: true })),
    ...builtinCommands(label),
  ];
  const matches = query === null ? [] : all.filter((c) => c.name.toLowerCase().startsWith(query.toLowerCase()));
  const shown = Math.min(at, Math.max(0, matches.length - 1));
  const choose = (c: SlashCommand) => {
    if (c.arg) {
      setText(`/${c.name} `);
      boxRef.current?.focus();
    } else void send(`/${c.name}`);
  };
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
      // The text holds to 150px inside a frame that holds to 220px, as the prototype's .box.grow (D-483).
      const cap = Math.floor((150 - pad) / line) * line + pad;
      box.style.height = `${Math.min(box.scrollHeight, cap)}px`;
    }
  }, [text]);

  async function send(typed: string = text) {
    const body = typed.trim();
    if (!body || busy) return;
    setBusy(true);
    try {
      const result = await sendAsOperator(pane, body);
      if (result.outcome === "accepted") {
        setText("");
        setOrigin(null);
        setNote(null);
        onSent?.(body);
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
        {matches.length > 0 && (
          <ul className="menu__list chat-input__slash" role="listbox" aria-label="Commands">
            {matches.map((c, i) => (
              <li key={c.name} role="presentation">
                <div
                  role="option"
                  aria-selected={i === shown}
                  className={`menu__opt${i === shown ? " menu__opt--active" : ""}`}
                  onPointerMove={() => setAt(i)}
                  onPointerDown={(e) => {
                    e.preventDefault();
                    choose(c);
                  }}
                >
                  <span className="chat-input__slash-name mono">/{c.name}</span>
                  <span className="chat-input__slash-about">{c.about}</span>
                </div>
              </li>
            ))}
          </ul>
        )}
        {origin && <div className="chat-input__draftnote">{origin}</div>}
        <textarea
          ref={boxRef}
          className="chat-input__box composer__input"
          rows={1}
          value={text}
          placeholder={`Message ${pane}…`}
          onChange={(e) => {
            setText(e.target.value);
            setAt(0);
            setShut(false);
            if (!e.target.value) setOrigin(null);
            if (note) setNote(null);
          }}
          onKeyDown={(e) => {
            if (matches.length > 0) {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                setAt((shown + (e.key === "ArrowDown" ? 1 : matches.length - 1)) % matches.length);
                return;
              }
              if (e.key === "Escape") {
                e.preventDefault();
                e.stopPropagation();
                setShut(true);
                return;
              }
              if ((e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) || e.key === "Tab") {
                e.preventDefault();
                choose(matches[shown]);
                return;
              }
            }
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              void send();
            }
          }}
        />
        <div className="chat-input__row">
          <span className="chat-input__seat">{label ?? pane}</span>
          <button className="chat-input__send" type="submit" disabled={busy || !text.trim()} aria-label={busy ? "Sending" : "Send"} aria-busy={busy || undefined}>
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
              <path d="M8 13V3M4 7l4-4 4 4" />
            </svg>
          </button>
        </div>
      </div>
      {busy && <span className="chat-input__note act-result" role="status">Sending…</span>}
      {!busy && note && (
        <span className={`chat-input__note act-result ${note.ok ? "act-result--ok" : "act-result--bad"}`} role={note.ok ? "status" : "alert"}>
          {note.text}
        </span>
      )}
    </form>
  );
}

interface ChatViewProps {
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
  /// When this run started (D-483): an open turn older than this is the last run's.
  runStart?: number;
  /// Messages the transcript never took while the seat sat idle.
  lost?: string[];
  onResend?: (text: string) => void;
  /// A seat's harness, for a fleet card's head (D-317).
  hint?: (pane: PaneId) => string | undefined;
}

/// Counts up live from the transcript's last change; never below zero.
function ThinkTimer({ since, at }: { since: number | null; at: number }) {
  const [start] = useState(() => Date.now());
  const [now, setNow] = useState(at);
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 100);
    return () => window.clearInterval(id);
  }, []);
  const elapsed = Math.max(0, now - (since ?? start));
  return <span className="chat__think-timer mono">{elapsed < 60_000 ? `${(elapsed / 1000).toFixed(1)}s` : span(elapsed)}</span>;
}

/// 42 s, 3 m 05 s, 1 h 04 m.
function span(ms: number): string {
  const s = Math.floor(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m} m ${String(s % 60).padStart(2, "0")} s`;
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} m`;
}

export function ChatView({ items, empty, modifiedMs, permission, now, onTerminal, side, runStart, lost = [], onResend, hint }: ChatViewProps) {
  const listRef = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  useLayoutEffect(() => {
    const list = listRef.current;
    if (list && pinned.current) list.scrollTop = list.scrollHeight;
  }, [items, permission]);
  const asking = [...items].reverse().find((i) => i.kind === "ask" && !i.done);
  const quietFor = modifiedMs === null ? 0 : now - modifiedMs;
  // A reopened seat resumes its old transcript: a turn left open before this run started got no reply.
  const unanswered = turnOpen(items) && runStart !== undefined && modifiedMs !== null && modifiedMs < runStart;
  const open = turnOpen(items) && !unanswered;
  const quiet = !asking && permission === undefined && open && quietFor > QUIET_HINT_MS;
  const last = items[items.length - 1];
  const thinking = open && !quiet && !asking && permission === undefined && !(last?.kind === "tool" && !last.done);
  return (
    <div className={`chat${side ? " chat--with-side" : ""}`}>
      <div className="chat__main">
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
            {chatRows(items).map((row, at, rows) =>
              row.kind === "work" ? (
                <Work key={row.id} tools={row.tools} />
              ) : row.kind === "burst" ? (
                <Burst key={row.id} items={row.items} open={!rows.slice(at + 1).some((r) => r.kind === "burst")} hint={hint} />
              ) : (
                <Item key={row.item.id} item={row.item} hint={hint} />
              ),
            )}
            {thinking && (
              <div className="chat__think" role="status">
                {CLOCK}
                <span className="chat__think-word">Thinking</span>
                <ThinkTimer since={modifiedMs} at={now} />
              </div>
            )}
            {asking && asking.kind === "ask" && (
              <div className="chat__banner chat__banner--ask" role="status">
                <span>
                  <b className="chat__banner-label">Needs you</b> A question is waiting in the terminal: {asking.question}
                </span>
                <button type="button" className="btn" onClick={onTerminal}>
                  Open terminal
                </button>
              </div>
            )}
            {unanswered && <p className="chat__unanswered">The last run ended before a reply. Send it again to ask.</p>}
            {lost.map((text) => (
              <div key={text} className="chat__lost">
                <Mine text={text} />
                <p className="chat__unanswered">
                  This didn&apos;t reach the conversation; the terminal may have had a prompt open.{" "}
                  <button type="button" className="btn-link" onClick={() => onResend?.(text)}>
                    Send again
                  </button>
                </p>
              </div>
            ))}
            {quiet && (
              <div className="chat__banner" role="status">
                <span>No update for {span(quietFor)}. The terminal may show something chat can&apos;t.</span>
                <button type="button" className="btn" onClick={onTerminal}>
                  Open terminal
                </button>
              </div>
            )}
          </div>
        </div>
        {permission !== undefined && (
          <div className="chat__pinned">
            <div className="chat__banner chat__banner--ask chat__ask" role="status">
              <span>
                <b className="chat__banner-label">Needs you</b> Waiting for your permission in the terminal{permission ? `: ${permission}` : "."}
              </span>
              <div className="chat__ask-acts">
                <button type="button" className="btn chat__ask-link" onClick={onTerminal}>
                  Open terminal
                </button>
              </div>
            </div>
          </div>
        )}
      </div>
      {side && <aside className="chat__side">{side}</aside>}
    </div>
  );
}
