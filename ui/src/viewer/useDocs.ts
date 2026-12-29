import { useEffect, useRef, useState } from "react";
import { isTyping } from "../editor/pending";
import { tauriSource, type DocEntry, type ViewerSource } from "./api";

const POLL_MS = 3000;
/// More new files than this at once is a checkout or a merge, not an agent writing.
export const MAX_NEW = 5;

export type Docs = { files: DocEntry[] | null; error: string | null };
export type OpenDoc = { pane: string; path: string; nonce: number };

const NONE: Docs = { files: null, error: null };

/// A pane's documents, read every few seconds; a null pane reads nothing.
export function useDocs(pane: string | null, source: ViewerSource = tauriSource): Docs {
  const [state, setState] = useState<Docs & { pane: string | null }>({ ...NONE, pane });
  useEffect(() => {
    if (pane === null) return;
    let live = true;
    let timer: number | undefined;
    const poll = async () => {
      try {
        const files = await source.list(pane);
        if (live) setState({ files, error: null, pane });
      } catch (e) {
        if (live) setState((prev) => ({ files: prev.pane === pane ? prev.files : null, error: e instanceof Error ? e.message : String(e), pane }));
      }
      window.clearTimeout(timer);
      if (live) timer = window.setTimeout(poll, POLL_MS);
    };
    void poll();
    // macOS slows the timers of a window out of sight, so coming back to one reads at once.
    const onSeen = () => {
      if (document.hidden) return;
      window.clearTimeout(timer);
      void poll();
    };
    window.addEventListener("focus", onSeen);
    document.addEventListener("visibilitychange", onSeen);
    return () => {
      live = false;
      window.clearTimeout(timer);
      window.removeEventListener("focus", onSeen);
      document.removeEventListener("visibilitychange", onSeen);
    };
  }, [pane, source]);
  // one pane's list never shows for another
  return state.pane === pane ? state : NONE;
}

/// The newest file the agent wrote since `seen`, or null.
export function newDoc(seen: ReadonlySet<string>, files: DocEntry[]): DocEntry | null {
  const fresh = files.filter((f) => !f.ignored && !seen.has(f.path));
  if (fresh.length === 0 || fresh.length > MAX_NEW) return null;
  return fresh.reduce((a, b) => (b.modified_ms > a.modified_ms ? b : a));
}

/// Calls `onNew` when a pane gains a document (D-493). What a pane held when it was
/// first looked at is not new; `run` starts the count over. While the operator is
/// writing in a document the new one only joins the list (D-502).
export function useNewDoc(run: string | undefined, pane: string | null, files: DocEntry[] | null, onNew: (doc: OpenDoc) => void) {
  const seen = useRef({ run, panes: new Map<string, Set<string>>() });
  const notify = useRef(onNew);
  notify.current = onNew;
  useEffect(() => {
    if (!run || pane === null || files === null) return;
    if (seen.current.run !== run) seen.current = { run, panes: new Map() };
    const known = seen.current.panes.get(pane);
    const doc = known ? newDoc(known, files) : null;
    seen.current.panes.set(pane, new Set([...(known ?? []), ...files.map((f) => f.path)]));
    if (doc && !isTyping()) notify.current({ pane, path: doc.path, nonce: Date.now() });
  }, [run, pane, files]);
}
