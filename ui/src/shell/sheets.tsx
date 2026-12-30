// Document tabs (D-307, amending D-384): a drill-in opens as a tab after the
// seat tabs, remembers the tab it was opened from, and ← or Esc closes it back
// to there. The list holds descriptors, not elements, so a tab always renders
// from current props; App maps each descriptor to its content.

import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { PaneId } from "../fleet/types";

/// The rail's views that open as document tabs.
export type SheetView = "feed" | "tasks" | "integration" | "history" | "scoreboard" | "settings";

/// Add a variant here for a new kind of document tab, and a case in App's `renderDoc`.
export type SheetEntry =
  | { kind: "view"; view: SheetView }
  | { kind: "review"; run: string; label: string }
  | { kind: "share"; run: string; label: string }
  | { kind: "handover"; pane: PaneId };

export interface DocTab {
  id: number;
  entry: SheetEntry;
  /// The document tab this one was opened from; null is the seat or Home tab.
  from: number | null;
}

export interface Sheets {
  docs: DocTab[];
  /// The document tab on screen; null shows the seat or Home tab.
  active: number | null;
  shown: SheetEntry | undefined;
  /// Opens a tab from the one on screen, or brings the same document forward.
  push: (entry: SheetEntry) => void;
  /// Closes every document tab and opens this one, as the rail does.
  open: (entry: SheetEntry) => void;
  /// Closes the tab on screen and returns to the tab it was opened from.
  pop: () => void;
  /// Closes one tab, returning to its opener if it was on screen.
  closeTab: (id: number) => void;
  /// Closes every document tab.
  close: () => void;
  /// Shows a document tab, or with null the seat or Home tab.
  show: (id: number | null) => void;
}

const same = (a: SheetEntry, b: SheetEntry) => JSON.stringify(a) === JSON.stringify(b);

interface TabState {
  docs: DocTab[];
  active: number | null;
  next: number;
}

export function closing(s: TabState, id: number): TabState {
  const gone = s.docs.find((d) => d.id === id);
  if (!gone) return s;
  const docs = s.docs.filter((d) => d.id !== id).map((d) => (d.from === id ? { ...d, from: gone.from } : d));
  const active = s.active === id ? (docs.some((d) => d.id === gone.from) ? gone.from : null) : s.active;
  return { ...s, docs, active };
}

export function pushing(s: TabState, entry: SheetEntry): TabState {
  const open = s.docs.find((d) => same(d.entry, entry));
  if (open) return { ...s, active: open.id };
  return { docs: [...s.docs, { id: s.next, entry, from: s.active }], active: s.next, next: s.next + 1 };
}

export const NO_TABS: TabState = { docs: [], active: null, next: 1 };

export function useSheetStack(): Sheets {
  const [state, setState] = useState<TabState>(NO_TABS);
  const push = useCallback((entry: SheetEntry) => setState((s) => pushing(s, entry)), []);
  const open = useCallback(
    (entry: SheetEntry) => setState((s) => ({ docs: [{ id: s.next, entry, from: null }], active: s.next, next: s.next + 1 })),
    [],
  );
  const pop = useCallback(() => setState((s) => (s.active === null ? s : closing(s, s.active))), []);
  const closeTab = useCallback((id: number) => setState((s) => closing(s, id)), []);
  const close = useCallback(() => setState((s) => ({ ...s, docs: [], active: null })), []);
  const show = useCallback((id: number | null) => setState((s) => ({ ...s, active: id })), []);
  const shown = state.docs.find((d) => d.id === state.active)?.entry;
  return useMemo(
    () => ({ docs: state.docs, active: state.active, shown, push, open, pop, closeTab, close, show }),
    [state, shown, push, open, pop, closeTab, close, show],
  );
}

const SheetsContext = createContext<Sheets | null>(null);

export const SheetsProvider = SheetsContext.Provider;

export function useSheets(): Sheets {
  const sheets = useContext(SheetsContext);
  if (!sheets) throw new Error("useSheets outside SheetsProvider");
  return sheets;
}

/// Esc closes the document tab, except where Esc belongs to something else: a
/// terminal (the TUI's interrupt) or a text field.
export function escapePops(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return true;
  return !target.closest(".xterm, input, textarea, select, [contenteditable='true']");
}

export function useEscapeToPop(sheets: Sheets): void {
  const { active, pop } = sheets;
  useEffect(() => {
    if (active === null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || !escapePops(e.target)) return;
      e.preventDefault();
      pop();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, pop]);
}

/// The centre top bar's slot for the shown document's title, meta and actions (D-307).
export const DocHeadSlot = createContext<HTMLElement | null>(null);

interface SheetProps {
  /// Kept for callers written against the overlay sheet; a tab fills the centre.
  width?: "seat" | "wide";
  title: ReactNode;
  meta?: ReactNode;
  actions?: ReactNode;
  /// Kept for callers; the tab's × and Esc close it (D-307).
  backLabel?: string;
  onBack?: () => void;
  footer?: ReactNode;
  children: ReactNode;
}

/// A document tab's body. The tab is its name; its title, meta and actions go up
/// into the centre's top bar, so nothing repeats under the tab strip.
export function Sheet({ title, meta, actions, footer, children }: SheetProps) {
  const slot = useContext(DocHeadSlot);
  return (
    <section className="sheet" aria-label={typeof title === "string" ? title : undefined}>
      {slot &&
        createPortal(
          <>
            <span className="ctop__title">{title}</span>
            {meta && <span className="ctop__id mono">{meta}</span>}
            <span className="ctop__grow" />
            {actions}
          </>,
          slot,
        )}
      <div className="sheet__body">{children}</div>
      {footer}
    </section>
  );
}
