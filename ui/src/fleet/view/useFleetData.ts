// The live fleet's events, put together for the Fleet view and the sidebar miniature (D-499).

import { useEffect, useMemo, useRef, useState } from "react";
import type { Activity } from "../api";
import { ORCH, type ChainEvent, type FleetEvent, type MessageEvent, type PaneId, type PaneIdentityMap } from "../types";
import type { StageGit } from "../stages";
import { prepare, type Prepared } from "./model";

interface FleetDataInput {
  chain: ChainEvent[];
  lineage: string | null | undefined;
  messages: MessageEvent[];
  marks: FleetEvent[];
  activity: Activity;
  boot: PaneId[];
  panes: PaneIdentityMap;
  git: StageGit;
}

export function useFleetData({ chain, lineage, messages, marks, activity, boot, panes, git }: FleetDataInput): Prepared {
  const times = useMemo(
    () => new Map([...activity.messages, ...(activity.stamps ?? [])].map((r) => [r.seq, r.at])),
    [activity],
  );
  // An event newer than the last read is dated by its arrival until the log says.
  const arrived = useRef(new Map<number, number>());
  return useMemo(() => {
    const at = (seq: number) => {
      const logged = times.get(seq) ?? arrived.current.get(seq);
      if (logged !== undefined) return logged;
      const now = Date.now();
      arrived.current.set(seq, now);
      return now;
    };
    let first: number | null = null;
    for (const t of times.values()) if (first === null || t < first) first = t;
    const harness: Partial<Record<PaneId, string>> = {};
    for (const [pane, identity] of Object.entries(panes)) harness[pane] = identity?.harness;
    for (const event of marks) if (event.type === "seat-added") harness[event.pane] ??= event.harness;
    return prepare({
      chain: chain.filter((e) => e.lineage === lineage),
      messages,
      marks,
      at,
      first,
      attention: activity.attention,
      boot: boot.length > 0 ? boot : [ORCH],
      harness,
      git,
    });
  }, [chain, lineage, messages, marks, activity, times, boot, panes, git]);
}

/// The clock, read again every `ms` while `on`.
export function useTick(ms: number, on = true): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!on) return;
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), ms);
    return () => window.clearInterval(timer);
  }, [ms, on]);
  return now;
}

/// A full replay takes at most this long; a shorter run plays at its own pace.
export const REPLAY_MS = 92_000;
export const playRate = (length: number) => Math.max(1, length / REPLAY_MS);
