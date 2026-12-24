// The centre column's chrome (D-307): a top bar with the title, a mono id and
// the run's actions, then one tab strip — the seats (or Home before a fleet),
// then the document tabs a drill-in opens.

import { useEffect, useRef, type ReactNode } from "react";
import type { DocTab } from "./sheets";

export interface SeatTab {
  pane: string;
  /// The harness, in mono after the name.
  hint?: string;
  /// A seat that needs you reads in coral (D-258).
  hot?: boolean;
}

interface CentreTopProps {
  title: string;
  id?: string;
  actions?: ReactNode;
  /// The sidebar's show icon, while the sidebar is hidden.
  lead?: ReactNode;
  /// The panel's hide or show icon.
  trail?: ReactNode;
}

export function CentreTop({ title, id, actions, lead, trail }: CentreTopProps) {
  return (
    <header className="ctop" data-tauri-drag-region="deep">
      {lead}
      <span className="ctop__title">{title}</span>
      {id && <span className="ctop__id mono">{id}</span>}
      <span className="ctop__grow" />
      {actions}
      {trail}
    </header>
  );
}

interface CentreTabsProps {
  /// Seat tabs while a fleet shows; empty shows the Home tab.
  seats: SeatTab[];
  /// The seat tab on screen when no document is.
  selected: string;
  docs: DocTab[];
  active: number | null;
  docLabel: (doc: DocTab) => string;
  onSeat: (pane: string) => void;
  onDoc: (id: number | null) => void;
  onCloseDoc: (id: number) => void;
}

export function CentreTabs({ seats, selected, docs, active, docLabel, onSeat, onDoc, onCloseDoc }: CentreTabsProps) {
  const strip = useRef<HTMLDivElement>(null);
  // The tab on screen scrolls into the strip when there are more tabs than room.
  useEffect(() => {
    strip.current?.querySelector(".ctab--on")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [active, selected]);
  return (
    <div className="ctabs" role="tablist" aria-label="Seats and documents" ref={strip}>
      {seats.length === 0 ? (
        <button type="button" role="tab" aria-selected={active === null} className={`ctab ${active === null ? "ctab--on" : ""}`} onClick={() => onDoc(null)}>
          Home
        </button>
      ) : (
        seats.map((s) => {
          const on = active === null && s.pane === selected;
          return (
            <button
              key={s.pane}
              type="button"
              role="tab"
              aria-selected={on}
              className={`ctab ${on ? "ctab--on" : ""} ${s.hot && !on ? "ctab--hot" : ""}`}
              onClick={() => onSeat(s.pane)}
            >
              {s.pane}
              {s.hint && <span className="ctab__hint mono">{s.hint}</span>}
            </button>
          );
        })
      )}
      {docs.map((d) => {
        const on = d.id === active;
        const label = docLabel(d);
        return (
          <span key={d.id} role="tab" aria-selected={on} className={`ctab ctab--doc ${on ? "ctab--on" : ""}`}>
            <button type="button" className="ctab__open" onClick={() => onDoc(d.id)}>
              {label}
            </button>
            <button type="button" className="ctab__close" onClick={() => onCloseDoc(d.id)} aria-label={`Close ${label}`} title={`Close ${label}`}>
              ×
            </button>
          </span>
        );
      })}
    </div>
  );
}
