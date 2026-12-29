// The Markdown files open for editing in this window (D-502). A file's typed text lives
// here, not in the panel, so nothing is lost when the panel shows something else.

import { useEffect, useMemo, useSyncExternalStore } from "react";
import { LiveDoc, message } from "../editor/liveDoc";
import { onUnsaved, unsavedDocs } from "../editor/pending";
import type { DocEntry, ViewerSource } from "./api";

/// Orders reads and saves of the same file: a read older than a save is not news.
let clock = 0;

/// Brings a file on screen; the main window sets it.
export const show = { file: (_pane: string, _path: string) => {} };

export interface FileState {
  doc: LiveDoc | null;
  error: string | null;
}

export class OpenFile {
  state: FileState = { doc: null, error: null };
  private users = 0;
  private listeners = new Set<() => void>();

  constructor(
    readonly pane: string,
    readonly path: string,
    private source: ViewerSource,
  ) {}

  subscribe = (f: () => void) => {
    this.listeners.add(f);
    return () => void this.listeners.delete(f);
  };

  /// Read the file and take what changed.
  async refresh(): Promise<void> {
    const at = ++clock;
    let text: string;
    try {
      text = await this.source.read(this.pane, this.path);
    } catch (e) {
      this.set({ error: message(e) });
      return;
    }
    const { doc } = this.state;
    if (!doc) {
      const reveal = () => show.file(this.pane, this.path);
      this.set({ doc: new LiveDoc({ name: this.path, start: { text, version: at }, save: this.save, reveal }), error: null });
      return;
    }
    await doc.idle();
    if (at < doc.version) return this.refresh();
    if (this.state.error !== null) this.set({ error: null });
    doc.offer({ text, version: at });
  }

  private save = async (from: { text: string }, text: string) => {
    const result = await this.source.save(this.pane, this.path, from.text, text);
    if (result === "saved") return { saved: { text, version: ++clock } };
    const theirs = await this.source.read(this.pane, this.path);
    return { changed: { text: theirs, version: ++clock } };
  };

  hold(): () => void {
    this.users++;
    return () => {
      this.users--;
      void (this.state.doc?.flush() ?? Promise.resolve()).then(() => {
        if (this.users === 0 && !this.state.doc?.state.dirty) filesOf(this.source).delete(keyOf(this.pane, this.path));
      });
    };
  }

  private set(state: Partial<FileState>) {
    this.state = { ...this.state, ...state };
    this.listeners.forEach((f) => f());
  }
}

const open = new Map<ViewerSource, Map<string, OpenFile>>();
const keyOf = (pane: string, path: string) => `${pane}\0${path}`;

function filesOf(source: ViewerSource): Map<string, OpenFile> {
  let files = open.get(source);
  if (!files) open.set(source, (files = new Map()));
  return files;
}

function openFile(pane: string, path: string, source: ViewerSource): OpenFile {
  const files = filesOf(source);
  const key = keyOf(pane, path);
  let file = files.get(key);
  if (!file) files.set(key, (file = new OpenFile(pane, path, source)));
  return file;
}

/// The next fleet's worktrees are other files under the same names.
export function closeFiles(): void {
  for (const files of open.values()) {
    for (const file of files.values()) file.state.doc?.discard();
    files.clear();
  }
}

export function useOpenFile(pane: string, entry: DocEntry, source: ViewerSource): FileState {
  const { path, modified_ms, size } = entry;
  const file = useMemo(() => openFile(pane, path, source), [pane, path, source]);
  useEffect(() => {
    // the file can have been let go between the render and here
    filesOf(source).set(keyOf(pane, path), file);
    return file.hold();
  }, [file, pane, path, source]);
  useEffect(() => void file.refresh(), [file, modified_ms, size]);
  return useSyncExternalStore(file.subscribe, () => file.state);
}

/// The pane's files whose typed text could not be saved.
export function useStuckPaths(pane: string, source: ViewerSource): string[] {
  const docs = useSyncExternalStore(onUnsaved, unsavedDocs);
  return useMemo(() => {
    const stuck = (doc: LiveDoc | null) => doc !== null && docs.includes(doc) && (doc.state.error !== null || doc.state.theirs !== null);
    return [...filesOf(source).values()].filter((f) => f.pane === pane && stuck(f.state.doc)).map((f) => f.path);
  }, [docs, pane, source]);
}
