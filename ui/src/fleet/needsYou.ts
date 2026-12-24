// Needs-you items (D-380, docs/notes/needs-you.md): pane and prompt items are
// derived here; trigger and limit items come from the run's log.

import { useEffect, useMemo, useState } from "react";
import { fetchNeedsYou, onNeedsYou } from "./api";
import { needYou } from "../lib/attention";
import { OPERATOR, type AttentionMap, type MessageEvent, type PaneId } from "./types";

export interface Choice {
  id: string;
  label: string;
  draft?: string;
}

export type Link =
  | { to: "terminal"; seat: PaneId }
  | { to: "task"; number: number }
  | { to: "order"; section?: string }
  | { to: "review" };

export interface NeedsYouItem {
  key: string;
  kind: "trigger" | "limit" | "pane" | "prompt";
  seat: PaneId | null;
  text: string;
  ask?: string | null;
  choices: Choice[];
  link?: Link | null;
  raised_ms: number;
  /// Absent on the wire: everything the backend sends is logged.
  source?: "derived" | "logged";
  /// Derived items only: the line under the text.
  detail?: string;
}

const firstLine = (body: string) => {
  const line = body.split("\n").find((l) => l.trim()) ?? "";
  return line.length > 140 ? `${line.slice(0, 139)}…` : line;
};

/// One item per pane that is rate-limited, errored or exited.
export function paneItems(attention: AttentionMap): NeedsYouItem[] {
  return needYou(attention).map((a) => ({
    key: `pane:${a.pane}`,
    kind: "pane",
    seat: a.pane,
    text: a.state,
    detail: a.text ?? a.error,
    choices: [],
    link: { to: "terminal", seat: a.pane },
    raised_ms: 0,
    source: "derived",
  }));
}

/// A seat's latest message to the operator, while the operator has not written to that seat since.
export function promptItems(messages: MessageEvent[]): NeedsYouItem[] {
  const asked = new Map<PaneId, MessageEvent>();
  const answered = new Map<PaneId, number>();
  for (const m of messages) {
    if (m.to === OPERATOR && m.from !== OPERATOR) {
      const prev = asked.get(m.from);
      if (!prev || m.seq > prev.seq) asked.set(m.from, m);
    }
    if (m.from === OPERATOR) answered.set(m.to, Math.max(answered.get(m.to) ?? -1, m.seq));
  }
  return [...asked.values()]
    .filter((m) => (answered.get(m.from) ?? -1) < m.seq)
    .sort((a, b) => b.seq - a.seq)
    .map((m) => ({
      key: `prompt:${m.seq}`,
      kind: "prompt",
      seat: m.from,
      text: firstLine(m.body),
      choices: [],
      link: { to: "terminal", seat: m.from },
      raised_ms: 0,
      source: "derived",
    }));
}

/// Logged items newest first, then prompts newest first, then pane items.
export function mergeNeedsYou(logged: NeedsYouItem[], prompts: NeedsYouItem[], panes: NeedsYouItem[]): NeedsYouItem[] {
  const sorted = [...logged].sort((a, b) => b.raised_ms - a.raised_ms).map((i) => ({ ...i, source: "logged" as const }));
  return [...sorted, ...prompts, ...panes];
}

export function useNeedsYou(active: boolean, attention: AttentionMap, messages: MessageEvent[]): NeedsYouItem[] {
  const [logged, setLogged] = useState<NeedsYouItem[]>([]);
  useEffect(() => {
    if (!active) {
      setLogged([]);
      return;
    }
    let live = true;
    void fetchNeedsYou()
      .then((open) => live && setLogged(open))
      .catch(() => {});
    const unlisten = onNeedsYou((open) => live && setLogged(open));
    return () => {
      live = false;
      void unlisten.then((u) => u());
    };
  }, [active]);
  return useMemo(
    () => mergeNeedsYou(logged, promptItems(messages), paneItems(attention)),
    [logged, messages, attention],
  );
}
