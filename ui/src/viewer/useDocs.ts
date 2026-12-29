import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { docsWindows, tauriSource, type DocEntry, type ViewerSource } from "./api";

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
      if (live) timer = window.setTimeout(poll, POLL_MS);
    };
    void poll();
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [pane, source]);
  // one pane's list never shows for another
  return state.pane === pane ? state : NONE;
}

/// The seats whose documents have their own window (D-494).
export function useDocsWindows(): ReadonlySet<string> {
  const [panes, setPanes] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    const off = listen<string[]>("fleet://docs-windows", (e) => setPanes(new Set(e.payload)));
    docsWindows().then((open) => setPanes(new Set(open)), () => {});
    return () => void off.then((stop) => stop());
  }, []);
  return panes;
}

/// The newest file the agent wrote since `seen`, or null.
export function newDoc(seen: ReadonlySet<string>, files: DocEntry[]): DocEntry | null {
  const fresh = files.filter((f) => !f.ignored && !seen.has(f.path));
  if (fresh.length === 0 || fresh.length > MAX_NEW) return null;
  return fresh.reduce((a, b) => (b.modified_ms > a.modified_ms ? b : a));
}

/// Calls `onNew` when a pane gains a document (D-493). What a pane held when it was
/// first looked at is not new; `run` starts the count over.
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
    if (doc) notify.current({ pane, path: doc.path, nonce: Date.now() });
  }, [run, pane, files]);
}
