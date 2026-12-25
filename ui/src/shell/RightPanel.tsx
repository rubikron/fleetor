// The right panel (D-307): a status row, pill tabs over their body, and under
// them the bottom strip with Terminal, Activity and Feed. Each owner mounts its
// tab's body by id in App (`panelBodies`); the strip's bodies mount the same way.

import { useLayoutEffect, useRef, type ReactNode } from "react";
import { FoldIcon } from "./Frame";

export const PANEL_TABS = [
  { id: "overview", label: "Overview" },
  { id: "work", label: "Work" },
  { id: "order", label: "Order" },
  { id: "files", label: "Files" },
  { id: "landing", label: "Landing" },
] as const;
export type PanelTabId = (typeof PANEL_TABS)[number]["id"];

export const STRIP_TABS = [
  { id: "terminal", label: "Terminal" },
  { id: "activity", label: "Activity" },
  { id: "feed", label: "Feed" },
] as const;
export type StripTabId = (typeof STRIP_TABS)[number]["id"];

/// A pane with nothing to show before a fleet runs: the prototype's icon and two lines.
function Empty({ icon, children }: { icon: string; children: ReactNode }) {
  return (
    <div className="strip-empty">
      <div>
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d={icon} />
        </svg>
        <p>{children}</p>
      </div>
    </div>
  );
}
const PULSE = "M2 8h3l1.5-4 3 8L11 8h3";
const TERMINAL = "M3.5 3h9A1.5 1.5 0 0 1 14 4.5v7a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5v-7A1.5 1.5 0 0 1 3.5 3zM5 7l2 1.5L5 10M8.5 10.5H11";

interface RightPanelProps {
  /// The status row's left: "N need you", or the run's state.
  status: ReactNode;
  /// The status row's right: limits headroom.
  limits?: ReactNode;
  tab: PanelTabId;
  onTab: (tab: PanelTabId) => void;
  /// A count after a tab's label; `hot` counts read in coral.
  counts?: Partial<Record<PanelTabId, { n: number; hot?: boolean }>>;
  bodies: Record<PanelTabId, ReactNode>;
}

/// Rows that change above the view must not move it (D-461): WebKit has no CSS
/// scroll anchoring, so the first visible row is kept at the same offset by hand.
function useScrollAnchor() {
  const ref = useRef<HTMLDivElement>(null);
  const anchor = useRef<{ el: HTMLElement; top: number } | null>(null);
  const remember = () => {
    const box = ref.current;
    if (!box || box.scrollTop === 0) {
      anchor.current = null;
      return;
    }
    const rows = box.querySelectorAll<HTMLElement>(".need, .seat, .ov-section");
    const el = [...rows].find((r) => r.offsetTop + r.offsetHeight > box.scrollTop);
    anchor.current = el ? { el, top: el.offsetTop - box.scrollTop } : null;
  };
  useLayoutEffect(() => {
    const box = ref.current;
    const a = anchor.current;
    if (box && a && a.el.isConnected) {
      const drift = a.el.offsetTop - box.scrollTop - a.top;
      if (drift !== 0) box.scrollTop += drift;
    }
    remember();
  });
  return { ref, onScroll: remember };
}

export function RightPanel({ status, limits, tab, onTab, counts = {}, bodies }: RightPanelProps) {
  const anchor = useScrollAnchor();
  return (
    <>
      <header className="rtop" data-tauri-drag-region="deep">
        <span className="rtop__status">{status}</span>
        <span className="rtop__grow" />
        {limits}
      </header>
      <div className="ptabs" role="tablist" aria-label="Panel">
        {PANEL_TABS.map((t) => {
          const c = counts[t.id];
          return (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={tab === t.id}
              className={`ptab${tab === t.id ? " ptab--on" : ""}${c ? " ptab--counted" : ""}`}
              onClick={() => onTab(t.id)}
            >
              {c ? (
                <>
                  <span>
                    {t.label}
                    {c.n > 0 && <span className={`ptab__n mono ${c.hot ? "ptab__n--hot" : ""}`}>{c.n}</span>}
                  </span>
                  <span className="ptab__room" aria-hidden="true">
                    {t.label}
                    <span className="ptab__n mono">88</span>
                  </span>
                </>
              ) : (
                t.label
              )}
            </button>
          );
        })}
      </div>
      <div className="pbody" role="tabpanel" data-tab={tab} ref={anchor.ref} onScroll={anchor.onScroll}>
        {tab === "overview" && bodies.overview === null ? (
          <Empty icon={PULSE}>
            Nothing is running.
            <br />
            What needs you, the work and the seats show here.
          </Empty>
        ) : (
          bodies[tab]
        )}
      </div>
    </>
  );
}

interface BottomStripProps {
  tab: StripTabId;
  onTab: (tab: StripTabId) => void;
  folded: boolean;
  onFold: () => void;
  /// Right of the tabs: whose terminal shows.
  who?: string;
  bodies: Record<StripTabId, ReactNode>;
}

export function BottomStrip({ tab, onTab, folded, onFold, who, bodies }: BottomStripProps) {
  return (
    <>
      <div className="btabs" role="tablist" aria-label="Strip">
        <button type="button" className="ghost" onClick={onFold} aria-label={folded ? "Open the strip" : "Fold the strip"} title={folded ? "Open the strip" : "Fold the strip"}>
          <FoldIcon folded={folded} />
        </button>
        {STRIP_TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={tab === t.id}
            className={`btab ${tab === t.id ? "btab--on" : ""}`}
            onClick={() => onTab(t.id)}
          >
            {t.label}
          </button>
        ))}
        <span className="btabs__grow" />
        {tab === "terminal" && who && <span className="btabs__who mono">{who}</span>}
      </div>
      {/* Folded keeps the body mounted but hidden, so a terminal's slot stays put. */}
      <div className="bbody" role="tabpanel" data-tab={tab} hidden={folded}>
        {tab === "terminal" && !who && bodies.terminal === null ? (
          <Empty icon={TERMINAL}>
            No terminals yet.
            <br />
            Each seat&apos;s terminal opens here once the fleet starts.
          </Empty>
        ) : (
          bodies[tab]
        )}
      </div>
    </>
  );
}
