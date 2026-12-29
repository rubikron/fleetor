// One text the operator edits in place, and its last known saved form (D-502, D-503).
// Files and the order share it: it saves by itself, takes changes made elsewhere, and
// when both sides changed keeps both until the operator picks.

import { hold, typed } from "./pending";

/// A saved text. `version` only grows; an older one never replaces a newer.
export interface Saved {
  text: string;
  version: number;
}

/// `changed` carries what is there instead; nothing was written.
export type SaveResult = { saved: Saved } | { changed: Saved };

export interface DocState {
  text: string;
  /// Goes up when `text` came from outside: the editor takes it.
  load: number;
  dirty: boolean;
  saving: boolean;
  /// The other side's text, while both sides changed.
  theirs: string | null;
  error: string | null;
  /// A close was held for this text; closing again discards it.
  held: boolean;
}

export interface LiveDocOptions {
  name: string;
  start: Saved;
  save(from: Saved, text: string): Promise<SaveResult>;
  /// Saves by itself after a pause in typing. Off for an approved order.
  auto?: boolean;
  /// Brings the text on screen when a close is held for it.
  reveal?(): void;
}

const PAUSE_MS = 1000;

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class LiveDoc {
  readonly name: string;
  auto: boolean;
  state: DocState;
  /// What is saved elsewhere, as last heard. After a save the order's page can word the
  /// same thing differently, so the typed text is compared with `clean`, not this.
  private seen: Saved;
  private clean: string;
  private theirs: Saved | null = null;
  private late: Saved | null = null;
  private running: Promise<boolean> | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private listeners = new Set<() => void>();
  /// Set by the editor showing this text.
  goTo: ((line: number) => void) | null = null;

  constructor(private options: LiveDocOptions) {
    this.name = options.name;
    this.auto = options.auto ?? true;
    this.seen = options.start;
    this.clean = options.start.text;
    this.state = { text: this.clean, load: 0, dirty: false, saving: false, theirs: null, error: null, held: false };
  }

  subscribe = (f: () => void) => {
    this.listeners.add(f);
    return () => void this.listeners.delete(f);
  };

  get version(): number {
    return this.seen.version;
  }

  edit(text: string): void {
    if (text === this.state.text) return;
    typed();
    this.set({ text, dirty: text !== this.clean || this.theirs !== null, held: false });
    clearTimeout(this.timer);
    if (!this.state.dirty) this.set({ error: null });
    else if (this.auto && !this.theirs) this.timer = setTimeout(() => void this.flush(), PAUSE_MS);
  }

  /// A saved text from elsewhere.
  offer(next: Saved): void {
    if (next.version < this.seen.version) return;
    if (this.running) {
      if (!this.late || next.version >= this.late.version) this.late = next;
      return;
    }
    if (next.text === this.seen.text) {
      this.seen = next;
      if (this.theirs) this.settle(null);
    } else if (!this.state.dirty || next.text === this.state.text) {
      this.take(next);
    } else {
      this.settle(next);
    }
  }

  /// Save what is typed, now. False when some of it is still unsaved.
  async flush(): Promise<boolean> {
    return this.auto ? this.save() : !this.state.dirty;
  }

  async save(): Promise<boolean> {
    clearTimeout(this.timer);
    while (this.state.dirty) {
      if (this.theirs) return false;
      this.running ??= this.write().finally(() => (this.running = null));
      const ok = await this.running;
      const late = this.late;
      this.late = null;
      if (late) this.offer(late);
      if (!ok) return false;
    }
    return true;
  }

  /// Resolves when no save is under way.
  async idle(): Promise<void> {
    await this.running;
  }

  keepMine(): void {
    if (!this.theirs) return;
    this.seen = this.theirs;
    this.clean = this.theirs.text;
    this.settle(null);
    if (this.auto) void this.flush();
  }

  useTheirs(): void {
    if (this.theirs) this.take(this.theirs);
  }

  discard(): void {
    this.take(this.seen);
  }

  /// A close was held because this could not be saved.
  holdClose(): void {
    this.set({ held: true });
  }

  reveal(): void {
    this.options.reveal?.();
  }

  private async write(): Promise<boolean> {
    const text = this.state.text;
    this.set({ saving: true });
    try {
      const result = await this.options.save(this.seen, text);
      if ("saved" in result || result.changed.text === text) {
        this.seen = "saved" in result ? result.saved : result.changed;
        this.clean = text;
        this.set({ saving: false, error: null, held: false, dirty: this.state.text !== text });
        return true;
      }
      this.set({ saving: false, error: null });
      this.settle(result.changed);
    } catch (e) {
      this.set({ saving: false, error: message(e) });
    }
    return false;
  }

  private settle(theirs: Saved | null): void {
    this.theirs = theirs;
    clearTimeout(this.timer);
    this.set({ theirs: theirs?.text ?? null, dirty: theirs !== null || this.state.text !== this.clean });
  }

  private take(next: Saved): void {
    this.seen = next;
    this.clean = next.text;
    this.theirs = null;
    clearTimeout(this.timer);
    const load = this.state.load + (next.text === this.state.text ? 0 : 1);
    this.set({ text: next.text, load, dirty: false, theirs: null, error: null, held: false });
  }

  private set(patch: Partial<DocState>): void {
    this.state = { ...this.state, ...patch };
    hold(this, this.state.dirty, this.state.theirs !== null || this.state.error !== null);
    this.listeners.forEach((f) => f());
  }
}
