// Text pre-filled into a seat's composer: a needs-you choice's draft (D-380) or
// Continue's opening message (WP-46). A draft is only ever placed; the operator
// sends it (D-110).

import { useEffect, useRef } from "react";
import { ORCH, type PaneId } from "./types";

const drafts = new Map<PaneId, string>();
const listeners = new Set<() => void>();

export function setDraft(text: string, pane: PaneId = ORCH): void {
  drafts.set(pane, text);
  for (const listener of listeners) listener();
}

/// Calls `apply` with each draft placed for `pane`, including one placed before mount.
export function useDraft(pane: PaneId | null, apply: (text: string) => void): void {
  const applyRef = useRef(apply);
  applyRef.current = apply;
  useEffect(() => {
    if (pane === null) return;
    const take = () => {
      const text = drafts.get(pane);
      if (text === undefined) return;
      drafts.delete(pane);
      applyRef.current(text);
    };
    take();
    listeners.add(take);
    return () => {
      listeners.delete(take);
    };
  }, [pane]);
}
