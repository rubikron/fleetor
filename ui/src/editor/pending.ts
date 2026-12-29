// What the operator typed that is not saved yet, in this window (D-502).

import { invoke } from "@tauri-apps/api/core";
import type { LiveDoc } from "./liveDoc";

/// Someone who typed this recently is still writing.
const TYPING_MS = 30_000;

/// Each with whether it is stuck: it could not be saved, or the other side changed too.
const unsaved = new Map<LiveDoc, boolean>();
const listeners = new Set<() => void>();
let snapshot: readonly LiveDoc[] = [];
let typedAt = 0;

const tell = (holding: boolean) => void invoke("window_unsaved", { unsaved: holding }).catch(() => {});

export function hold(doc: LiveDoc, dirty: boolean, stuck: boolean): void {
  if (unsaved.get(doc) === (dirty ? stuck : undefined)) return;
  const before = unsaved.size;
  if (dirty) unsaved.set(doc, stuck);
  else unsaved.delete(doc);
  snapshot = [...unsaved.keys()];
  if ((before > 0) !== unsaved.size > 0) tell(dirty);
  listeners.forEach((f) => f());
}

export const unsavedDocs = () => snapshot;
export const onUnsaved = (f: () => void) => {
  listeners.add(f);
  return () => void listeners.delete(f);
};

/// Save everything typed. Returns what could not be saved.
export async function saveAll(): Promise<readonly LiveDoc[]> {
  await Promise.all(snapshot.map((doc) => doc.flush()));
  return snapshot;
}

/// Why something that ends the fleet has to wait, or null when all is saved.
export async function unsavedReason(): Promise<string | null> {
  const left = await saveAll();
  if (left.length === 0) return null;
  return `your changes to ${left.map((doc) => doc.name).join(" and ")} are not saved. Save or discard them first`;
}

export function typed(): void {
  typedAt = Date.now();
}

/// Is the operator writing in a document right now? Nothing may take it off screen.
export function isTyping(): boolean {
  return Date.now() - typedAt < TYPING_MS && !!document.activeElement?.closest(".md-editor");
}

// The window is closing (src-tauri/src/unsaved.rs): `tell(false)` lets it go on.
if (typeof window !== "undefined") {
  window.addEventListener("fleetor:closing", () => {
    void saveAll().then((left) => {
      if (left.length === 0) return;
      left.forEach((doc) => doc.holdClose());
      left[0].reveal();
      tell(true);
    });
  });
}
