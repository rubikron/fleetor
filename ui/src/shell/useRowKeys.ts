// Keys on the overview's rows (D-462): j and k move focus through Needs you and Seats,
// Enter takes the focused row's main action, r replies to the row's seat.

import { useEffect, useRef } from "react";
import type { PaneId } from "../fleet/types";

const ROWS = ".frame__panel .needs > .need:not(.need--done), .frame__panel .seats > .seat";

/// Keys belong to whatever holds focus when it takes text, or when a dialog is up.
export function keyIsElsewhere(e: KeyboardEvent): boolean {
  if (e.metaKey || e.ctrlKey || e.altKey) return true;
  const t = e.target;
  if (t instanceof Element && t.closest("input, textarea, select, [contenteditable='true'], .xterm")) return true;
  return !!document.querySelector("[role='dialog'], .sheet");
}

/// The row's main action: the hub's first choice, else the row's first button.
function mainAction(row: Element): HTMLElement | null {
  if (row.classList.contains("seat")) return row as HTMLElement;
  return row.querySelector<HTMLElement>(".need__acts [data-main]") ?? row.querySelector<HTMLElement>(".need__acts .btn");
}

export function useRowKeys(onReply: (pane: PaneId) => void): void {
  const last = useRef(-1);
  const reply = useRef(onReply);
  reply.current = onReply;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (keyIsElsewhere(e)) return;
      const rows = [...document.querySelectorAll<HTMLElement>(ROWS)];
      if (rows.length === 0) return;
      const here = document.activeElement instanceof Element ? document.activeElement.closest<HTMLElement>(ROWS) : null;
      const at = here ? rows.indexOf(here) : -1;
      const key = e.key.toLowerCase();
      if (key === "j" || key === "k") {
        e.preventDefault();
        // With no row focused, j and k return to the row last moved to; if it left
        // (resolved), the row that took its place.
        const to =
          at >= 0
            ? Math.max(0, Math.min(rows.length - 1, at + (key === "j" ? 1 : -1)))
            : last.current >= 0
              ? Math.min(last.current, rows.length - 1)
              : key === "j"
                ? 0
                : rows.length - 1;
        last.current = to;
        rows[to].focus();
        return;
      }
      if (!here || e.target !== here) return;
      if (e.key === "Enter") {
        const main = mainAction(here);
        // A main action that stops or discards work takes a click, never one key.
        if (!main || main.dataset.destructive || here.querySelector("[aria-busy='true']")) return;
        e.preventDefault();
        main.click();
      } else if (key === "r" && here.dataset.seat) {
        e.preventDefault();
        reply.current(here.dataset.seat as PaneId);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
