// The sheet primitive (D-381): drill-ins slide over the canvas, one at a time,
// with a back stack. The stack holds descriptors, not elements, so a sheet always
// renders from current props; App maps each descriptor to its content.

import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import type { PaneId } from "../fleet/types";

/// The rail's views that open as wide sheets.
export type SheetView = "feed" | "tasks" | "integration" | "history" | "scoreboard" | "settings";

/// Add a variant here for a new kind of sheet, and a case in App's renderSheet.
export type SheetEntry =
  | { kind: "view"; view: SheetView }
  | { kind: "seat"; pane: PaneId }
  | { kind: "review"; run: string; label: string }
  | { kind: "share"; run: string; label: string };

export type SheetWidth = "seat" | "wide";

export interface Sheets {
  stack: SheetEntry[];
  /// Opens on top of whatever is showing; back returns to it.
  push: (entry: SheetEntry) => void;
  /// Replaces the whole stack, as the rail does.
  open: (entry: SheetEntry) => void;
  pop: () => void;
  close: () => void;
}

export function useSheetStack(): Sheets {
  const [stack, setStack] = useState<SheetEntry[]>([]);
  const push = useCallback((entry: SheetEntry) => setStack((s) => [...s, entry]), []);
  const open = useCallback((entry: SheetEntry) => setStack([entry]), []);
  const pop = useCallback(() => setStack((s) => s.slice(0, -1)), []);
  const close = useCallback(() => setStack([]), []);
  return useMemo(() => ({ stack, push, open, pop, close }), [stack, push, open, pop, close]);
}

const SheetsContext = createContext<Sheets | null>(null);

export const SheetsProvider = SheetsContext.Provider;

export function useSheets(): Sheets {
  const sheets = useContext(SheetsContext);
  if (!sheets) throw new Error("useSheets outside SheetsProvider");
  return sheets;
}

/// Esc pops one level, except where Esc belongs to something else: a terminal (the
/// TUI's interrupt) or a text field.
export function escapePops(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return true;
  return !target.closest(".xterm, input, textarea, select, [contenteditable='true']");
}

export function useEscapeToPop(sheets: Sheets): void {
  const { stack, pop } = sheets;
  useEffect(() => {
    if (stack.length === 0) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || !escapePops(e.target)) return;
      e.preventDefault();
      pop();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [stack.length, pop]);
}

interface SheetProps {
  width: SheetWidth;
  title: ReactNode;
  meta?: ReactNode;
  actions?: ReactNode;
  /// The label of the level below, e.g. "Overview" or "Tasks".
  backLabel: string;
  onBack: () => void;
  footer?: ReactNode;
  children: ReactNode;
}

export function Sheet({ width, title, meta, actions, backLabel, onBack, footer, children }: SheetProps) {
  return (
    <section className={`sheet sheet--${width}`} role="dialog" aria-label={typeof title === "string" ? title : undefined}>
      <header className="sheet__head">
        <button type="button" className="sheet__back" onClick={onBack} title={`Back to ${backLabel}`} aria-label={`Back to ${backLabel}`}>
          ←
        </button>
        <span className="sheet__title">{title}</span>
        {meta && <span className="sheet__meta">{meta}</span>}
        <span className="sheet__grow" />
        {actions}
        <button type="button" className="btn" onClick={onBack}>
          Esc
        </button>
      </header>
      <div className="sheet__body">{children}</div>
      {footer}
    </section>
  );
}
