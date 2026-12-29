// The centre column's chrome (D-307): a top bar with the title, a mono id and
// the run's actions, then one tab strip — the seats (or Home before a fleet),
// then the document tabs a drill-in opens.

import { useEffect, useRef, type ReactNode } from "react";
import type { DocTab } from "./sheets";
import type { RunRecord } from "../fleet/types";
import { goalKey } from "../lib/goals";

export interface SeatTab {
  pane: string;
  /// The harness, after the name.
  hint?: string;
  /// A seat that needs you reads in coral (D-258).
  hot?: boolean;
  /// Suspended (D-335): muted, its label in italic.
  off?: boolean;
}

interface CentreTopProps {
  title: string;
  id?: string;
  actions?: ReactNode;
  /// The sidebar's show icon, while the sidebar is hidden.
  lead?: ReactNode;
  /// The panel's hide or show icon.
  trail?: ReactNode;
  /// While a document tab shows, its title, meta and actions render into this slot instead.
  docSlot?: (el: HTMLElement | null) => void;
}

/// Fade each edge of the strip that has tabs past it (D-464).
function edges(el: HTMLElement) {
  el.classList.toggle("ctabs__scroll--left", el.scrollLeft > 0);
  el.classList.toggle("ctabs__scroll--right", el.scrollLeft + el.clientWidth < el.scrollWidth - 1);
}

export function CentreTop({ title, id, actions, lead, trail, docSlot }: CentreTopProps) {
  return (
    <header className="ctop" data-tauri-drag-region="deep">
      {lead}
      {docSlot ? (
        <span className="ctop__doc" ref={docSlot} />
      ) : (
        <>
          <span className="ctop__title">{title}</span>
          {id && <span className="ctop__id mono">{id}</span>}
          <span className="ctop__grow" />
          {actions}
        </>
      )}
      {trail}
    </header>
  );
}

interface CentreTabsProps {
  /// Seat tabs whenever a fleet runs (D-307).
  seats: SeatTab[];
  /// The seat tab on screen when no document is; null when Home is.
  selected: string | null;
  /// The Fleet tab, directly after orch, while a fleet runs (D-499).
  fleet?: { on: boolean; open: () => void };
  /// Home's own tab: always before a fleet, and while a fleet runs once Home is opened.
  home: boolean;
  onHome: () => void;
  docs: DocTab[];
  active: number | null;
  docLabel: (doc: DocTab) => string;
  /// A count after a document tab's name, e.g. the feed's messages.
  docCount?: (doc: DocTab) => number | undefined;
  onSeat: (pane: string) => void;
  onDoc: (id: number | null) => void;
  onCloseDoc: (id: number) => void;
}

/// The strip's edge fade, in px (styles.css `.ctabs__scroll`).
const FADE_PX = 46; // --tab-fade (2.5rem) plus a pixel

export function CentreTabs({
  seats,
  selected,
  fleet,
  home,
  onHome,
  docs,
  active,
  docLabel,
  docCount,
  onSeat,
  onDoc,
  onCloseDoc,
}: CentreTabsProps) {
  const strip = useRef<HTMLDivElement>(null);
  // The tab on screen scrolls into view, and the strip's left edge lands on a whole tab.
  // It realigns when a tab's width changes, e.g. once the fonts load.
  useEffect(() => {
    const el = strip.current;
    if (!el) return;
    const align = () => {
      const on = el.querySelector<HTMLElement>(".ctab--on");
      // The pinned tab lives outside the strip: the edges still follow the overflow.
      if (!on) {
        el.scrollLeft = 0;
        return edges(el);
      }
      const pad = parseFloat(getComputedStyle(el).paddingLeft);
      let left = el.scrollLeft;
      if (on.offsetLeft < left) left = on.offsetLeft;
      else if (on.offsetLeft + on.offsetWidth + FADE_PX > left + el.clientWidth) left = on.offsetLeft + on.offsetWidth + FADE_PX - el.clientWidth;
      // Past the start, the left edge lands on a whole tab (D-314).
      const tabs = [...el.children] as HTMLElement[];
      const whole = tabs.find((t) => t.offsetLeft - pad >= left - 1 && t.offsetLeft <= on.offsetLeft);
      // At the start nothing scrolls; never past the tab on screen.
      const target = left < 1 ? 0 : Math.max(0, (whole ?? on).offsetLeft - pad);
      // Past the strip's end the browser would clamp mid-tab: make room after the last tab.
      el.style.paddingRight = "";
      const room = target - (el.scrollWidth - el.clientWidth);
      if (room > 0) el.style.paddingRight = `${parseFloat(getComputedStyle(el).paddingRight) + room}px`;
      el.scrollLeft = target;
      edges(el);
    };
    align();
    const seen = new ResizeObserver(align);
    for (const tab of el.children) seen.observe(tab);
    seen.observe(el);
    return () => seen.disconnect();
  }, [active, selected, seats.length, docs.length]);
  const seatTab = (s: SeatTab) => {
    const on = active === null && s.pane === selected;
    return (
      <button
        key={s.pane}
        type="button"
        role="tab"
        aria-selected={on}
        className={["ctab", on && "ctab--on", s.hot && !on && "ctab--hot", s.off && "ctab--off"].filter(Boolean).join(" ")}
        onClick={() => onSeat(s.pane)}
      >
        {s.pane}
        {s.hint && <span className="ctab__hint">{s.hint}</span>}
      </button>
    );
  };
  const [pinned, ...rest] = seats;
  return (
    <div className="ctabs" role="tablist" aria-label="Seats and documents">
      {pinned && (
        <div className="ctabs__pin">
          {seatTab(pinned)}
          {fleet && (
            <button type="button" role="tab" aria-selected={fleet.on} className={`ctab ${fleet.on ? "ctab--on" : ""}`} onClick={fleet.open}>
              Fleet
            </button>
          )}
        </div>
      )}
      <div
        className="ctabs__scroll"
        ref={strip}
        onScroll={(e) => edges(e.currentTarget)}
      >
        {rest.map(seatTab)}
        {home && (
          <button
            type="button"
            role="tab"
            aria-selected={active === null && selected === null}
            className={`ctab ${active === null && selected === null ? "ctab--on" : ""}`}
            onClick={onHome}
          >
            Home
          </button>
        )}
        {docs.map((d) => {
          const on = d.id === active;
          const label = docLabel(d);
          const n = docCount?.(d);
          return (
            <span key={d.id} role="tab" aria-selected={on} className={`ctab ctab--doc ${on ? "ctab--on" : ""}`}>
              <button type="button" className="ctab__open" onClick={() => onDoc(d.id)}>
                {label}
                {n !== undefined && <span className="ctab__hint mono"> {n}</span>}
              </button>
              <button
                type="button"
                className="ctab__close"
                onClick={() => onCloseDoc(d.id)}
                aria-label={`Close ${label}`}
                title={`Close ${label}`}
              >
                ×
              </button>
            </span>
          );
        })}
      </div>
    </div>
  );
}

/// Home's top-bar meta: the folder's path, then how many goals it has (one per lineage).
export function homeMeta(path: string | undefined, runs: RunRecord[]): string | undefined {
  const goals = new Set(runs.map(goalKey)).size;
  const parts = [path?.replace(/^\/Users\/[^/]+/, "~"), goals > 0 ? `${goals} fleet${goals === 1 ? "" : "s"}` : undefined];
  return parts.filter(Boolean).join(" · ") || undefined;
}
