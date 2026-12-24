// The chat view's data (D-255, D-383): items from a pane's live transcript,
// polled while its chat is on screen. Read-only; input stays on the composer.

import { useEffect, useRef, useState } from "react";
import { fetchChat } from "./api";
import type { PaneId } from "./types";

export type ChatBody =
  | { kind: "typed"; text: string }
  | { kind: "fleet"; from: PaneId; to_all: boolean; text: string }
  | { kind: "assistant"; text: string }
  | { kind: "tool"; name: string; what: string }
  | { kind: "tool_what"; what: string }
  | { kind: "tool_done"; failed: boolean; output: string }
  | { kind: "ask"; question: string }
  | { kind: "divider"; text: string }
  | { kind: "error"; text: string };

export type ChatItem = { id: string } & ChatBody;

export interface ChatCursor {
  file: string;
  offset: number;
}

export interface ChatPage {
  cursor: ChatCursor;
  reset: boolean;
  items: ChatItem[];
  modified_ms: number | null;
}

export type ChatAnswer = ({ state: "page" } & ChatPage) | { state: "no_reader" } | { state: "no_transcript" };

/// What the view draws: a tool or question carries its result once it arrives.
export type ShownItem =
  | Exclude<ChatItem, { kind: "tool" | "ask" | "tool_done" | "tool_what" }>
  | ({ id: string; kind: "tool"; name: string; what: string } & { done?: { failed: boolean; output: string } })
  | ({ id: string; kind: "ask"; question: string } & { done?: { failed: boolean; output: string } });

/// Appends `incoming` to `shown`; a `tool_done` completes the tool or question with its id.
export function mergeChat(shown: ShownItem[], incoming: ChatItem[]): ShownItem[] {
  const out = [...shown];
  const at = new Map(out.map((item, i) => [item.id, i]));
  for (const item of incoming) {
    if (item.kind === "tool_what") {
      const i = at.get(item.id);
      const target = i === undefined ? undefined : out[i];
      if (target?.kind === "tool") out[i!] = { ...target, what: item.what };
      continue;
    }
    if (item.kind === "tool_done") {
      const i = at.get(item.id);
      const target = i === undefined ? undefined : out[i];
      if (target && (target.kind === "tool" || target.kind === "ask")) {
        out[i!] = { ...target, done: { failed: item.failed, output: item.output } };
      }
      continue;
    }
    const i = at.get(item.id);
    const prior = i === undefined ? undefined : out[i];
    if (i !== undefined && prior?.kind === "tool" && item.kind === "tool") out[i] = { ...item, what: item.what || prior.what, done: prior.done };
    else if (i !== undefined) out[i] = item;
    else {
      at.set(item.id, out.length);
      out.push(item);
    }
  }
  return out;
}

/// A turn is open while the last exchange waits on the agent: a message with no reply, or a tool with no result.
export function turnOpen(shown: ShownItem[]): boolean {
  for (let i = shown.length - 1; i >= 0; i--) {
    const item = shown[i];
    if (item.kind === "tool" || item.kind === "ask") {
      if (!item.done) return true;
      continue;
    }
    if (item.kind === "typed" || item.kind === "fleet") return true;
    if (item.kind === "assistant" || item.kind === "divider" || item.kind === "error") return false;
  }
  return false;
}

export interface ChatState {
  /// null until the first read; false when the pane's harness has no chat reader.
  supported: boolean | null;
  /// The reader exists but the pane has no transcript yet.
  empty: boolean;
  items: ShownItem[];
  modifiedMs: number | null;
}

const POLL_MS = 500;
/// While the pane shows Terminal: only to learn that chat has something to show.
const IDLE_POLL_MS = 3000;
const MAX_ITEMS = 2000;

/// Polls while the pane is on screen, in either mode, so Chat turns on as soon as a transcript appears.
export function useChat(pane: PaneId, showingChat: boolean): ChatState {
  const [state, setState] = useState<ChatState>({ supported: null, empty: false, items: [], modifiedMs: null });
  const cursor = useRef<ChatCursor | null>(null);
  useEffect(() => {
    let live = true;
    let busy = false;
    const read = async () => {
      if (busy) return;
      busy = true;
      try {
        const answer = await fetchChat(pane, cursor.current);
        if (!live) return;
        if (answer.state !== "page") {
          const supported = answer.state === "no_transcript";
          setState((s) =>
            s.supported === supported && s.empty === supported ? s : { supported, empty: supported, items: [], modifiedMs: null },
          );
          return;
        }
        const page = answer;
        cursor.current = page.cursor;
        setState((s) => {
          const base = page.reset ? [] : s.items;
          const items = page.items.length || page.reset ? mergeChat(base, page.items).slice(-MAX_ITEMS) : base;
          return { supported: true, empty: false, items, modifiedMs: page.modified_ms };
        });
      } catch {
        // The next poll tries again; the terminal is always one click away.
      } finally {
        busy = false;
      }
    };
    void read();
    const timer = window.setInterval(() => void read(), showingChat ? POLL_MS : IDLE_POLL_MS);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
  }, [pane, showingChat]);
  return state;
}
