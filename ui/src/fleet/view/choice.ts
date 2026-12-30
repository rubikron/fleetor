// Map or Timeline, shared by the view and the sidebar miniature, and remembered.

import { useSyncExternalStore } from "react";

export type Draft = "map" | "timeline";
const KEY = "fleetor:fleet-view";

const read = (): Draft => {
  try {
    return window.localStorage.getItem(KEY) === "timeline" ? "timeline" : "map";
  } catch {
    return "map";
  }
};

let current: Draft | null = null;
const listeners = new Set<() => void>();

export function setDraftView(next: Draft): void {
  current = next;
  try {
    window.localStorage.setItem(KEY, next);
  } catch {
    /* the switch still works for the session */
  }
  for (const listener of listeners) listener();
}

export function useDraftView(): Draft {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => (current ??= read()),
    () => "map",
  );
}
