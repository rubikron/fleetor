// The right panel (D-307): a status row, pill tabs over their body, and under
// them the bottom strip with Terminal, Activity and Feed. Each owner mounts its
// tab's body by id in App (`panelBodies`); the strip's bodies mount the same way.

import type { ReactNode } from "react";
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

export function RightPanel({ status, limits, tab, onTab, counts = {}, bodies }: RightPanelProps) {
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
              className={`ptab ${tab === t.id ? "ptab--on" : ""}`}
              onClick={() => onTab(t.id)}
            >
              {t.label}
              {c && c.n > 0 && <span className={`ptab__n mono ${c.hot ? "ptab__n--hot" : ""}`}>{c.n}</span>}
            </button>
          );
        })}
      </div>
      <div className="pbody" role="tabpanel" data-tab={tab}>
        {bodies[tab]}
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
        {bodies[tab]}
      </div>
    </>
  );
}
