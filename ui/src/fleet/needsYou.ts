// Needs-you items (D-380, docs/notes/needs-you.md): pane and prompt items are
// derived here; trigger and limit items come from the run's log.

import { useEffect, useMemo, useState } from "react";
import { fetchNeedsYou, onNeedsYou } from "./api";
import { needYou } from "../lib/attention";
import { OPERATOR, type AttentionMap, type MessageEvent, type PaneId, type PaneIdentityMap } from "./types";
import type { PlanUsage } from "./api";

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

const refused = (pane: PaneId) => `messages to ${pane} are refused until you answer it`;

/// One item per pane that is rate-limited, waiting for permission (D-452), showing a dialog (D-485), errored or exited.
export function paneItems(attention: AttentionMap): NeedsYouItem[] {
  return needYou(attention).map((a) => ({
    key: `pane:${a.pane}`,
    kind: "pane",
    seat: a.pane,
    text: a.state === "permission" ? "waiting for permission" : a.state === "dialog" ? "showing a dialog" : a.state,
    detail:
      a.state === "dialog" ? `${a.text} dialog · ${refused(a.pane)}`
      : a.state === "permission" ? (a.text ? `${a.text} · ${refused(a.pane)}` : refused(a.pane))
      : (a.text ?? a.error),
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

const hhmm = (ms: number) => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

/// A harness whose plan limit is reached (D-304), naming the seats it stops and when it resets.
export function planItems(usage: PlanUsage[], panes: PaneIdentityMap, seats: PaneId[]): NeedsYouItem[] {
  return usage
    .filter((u) => u.reached)
    .map((u) => {
      const affected = seats.filter((s) => panes[s]?.harness === u.harness);
      const reset = u.windows.map((w) => w.resets_at_ms).find((r): r is number => typeof r === "number");
      return {
        key: `plan:${u.harness}`,
        kind: "limit",
        seat: affected[0] ?? null,
        text: `${u.plan ?? u.harness} is at its usage limit`,
        detail: [affected.length ? affected.join(", ") : null, reset ? `resets ${hhmm(reset)}` : null].filter(Boolean).join(" · "),
        choices: [],
        raised_ms: 0,
        source: "derived",
      } satisfies NeedsYouItem;
    });
}

/// Logged items newest first, then prompts newest first, then pane items.
export function mergeNeedsYou(
  logged: NeedsYouItem[],
  prompts: NeedsYouItem[],
  panes: NeedsYouItem[],
  plans: NeedsYouItem[] = [],
): NeedsYouItem[] {
  const sorted = [...logged].sort((a, b) => b.raised_ms - a.raised_ms).map((i) => ({ ...i, source: "logged" as const }));
  return [...sorted, ...plans, ...prompts, ...panes];
}

export function useNeedsYou(
  active: boolean,
  attention: AttentionMap,
  messages: MessageEvent[],
  plans: NeedsYouItem[] = [],
): { items: NeedsYouItem[]; loaded: boolean; error: string | null } {
  const [logged, setLogged] = useState<NeedsYouItem[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setLoaded(false);
    setError(null);
    if (!active) {
      setLogged([]);
      return;
    }
    let live = true;
    void fetchNeedsYou()
      .then((open) => live && setLogged(open))
      .catch((e) => live && setError(`Couldn’t read what needs you: ${e instanceof Error ? e.message : String(e)}`))
      .finally(() => live && setLoaded(true));
    const unlisten = onNeedsYou((open) => {
      if (!live) return;
      setLogged(open);
      setError(null);
    });
    return () => {
      live = false;
      void unlisten.then((u) => u());
    };
  }, [active]);
  const items = useMemo(
    () => mergeNeedsYou(logged, promptItems(messages), paneItems(attention), plans),
    [logged, messages, attention, plans],
  );
  return { items, loaded, error };
}
