// The rail (D-381): the current project, its runs, then the views that open as
// sheets. Secondary chrome: small type, one row height, active is a quiet surface
// step. The live run's row counts the panes that need the operator, so a sheet
// over the overview never hides that.

import type { ReactNode } from "react";
import type { AttentionMap, RunRecord } from "../fleet/types";
import { needYou, needYouTitle } from "../lib/attention";
import { goalTitle } from "../lib/names";

// Where the operator can be. `home` and `fleet` are canvases, the rest open as
// sheets. `src-tauri/tests/views.rs` reads this union.
export type View =
  | "home"
  | "fleet"
  | "feed"
  | "tasks"
  | "integration"
  | "history"
  | "scoreboard"
  | "settings";

type RailView = Exclude<View, "home" | "fleet">;

/// How many past runs the rail lists before "All runs".
export const RAIL_RUNS = 6;

interface SidebarProps {
  view: View;
  onSelect: (view: View) => void;
  messageCount: number;
  attention?: AttentionMap;
  /// Every open needs-you item (D-380); without it the rail counts panes from `attention`.
  needs?: { count: number; title: string };
  collapsed: boolean;
  onToggleCollapse: () => void;
  /// The target folder's name.
  project?: string;
  runs: RunRecord[];
  /// A past run's row; S8's Continue replaces today's reopen behind it.
  onOpenRun: (id: string) => void;
}

/// 16×16, stroke-only, `currentColor`. Distinct silhouettes matter more than
/// detail — at this size the shape is the whole signal.
const ICON_PROPS = {
  viewBox: "0 0 16 16",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.4,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
  "aria-hidden": true,
};

const ICONS: Record<RailView, ReactNode> = {
  // a pulse trace + envelope: merged messages + activity
  feed: (
    <svg {...ICON_PROPS}>
      <polyline points="1.6,6 4,6 5.6,3 7.6,9 9.2,6 11.2,6" />
      <rect x="3.6" y="9" width="8.8" height="5" rx="1" />
      <polyline points="4,10 8,12.4 12,10" />
    </svg>
  ),
  // a checklist: the task board
  tasks: (
    <svg {...ICON_PROPS}>
      <rect x="1.8" y="2.6" width="5" height="5" rx="1.2" />
      <rect x="1.8" y="9.4" width="5" height="5" rx="1.2" />
      <line x1="9.2" y1="5.1" x2="14.2" y2="5.1" />
      <line x1="9.2" y1="11.9" x2="14.2" y2="11.9" />
    </svg>
  ),
  // two lines joining into one: branches landing
  integration: (
    <svg {...ICON_PROPS}>
      <circle cx="4" cy="3.6" r="1.5" />
      <circle cx="4" cy="12.4" r="1.5" />
      <circle cx="12" cy="8" r="1.5" />
      <path d="M4 5.1v5.8" />
      <path d="M4 5.6c0 2.2 2 2.4 6.5 2.4" />
    </svg>
  ),
  // a clock wound back: past runs
  history: (
    <svg {...ICON_PROPS}>
      <path d="M2.4 8a5.6 5.6 0 1 0 1.7-4" />
      <polyline points="2.1,1.9 2.1,4.5 4.7,4.5" />
      <polyline points="8,4.9 8,8 10.3,9.4" />
    </svg>
  ),
  // three bars of different height: counts side by side
  scoreboard: (
    <svg {...ICON_PROPS}>
      <line x1="2.6" y1="13.4" x2="13.4" y2="13.4" />
      <rect x="3.4" y="8.2" width="2.4" height="5.2" rx="0.6" />
      <rect x="6.8" y="3.4" width="2.4" height="10" rx="0.6" />
      <rect x="10.2" y="6" width="2.4" height="7.4" rx="0.6" />
    </svg>
  ),
  // a gear: preferences
  settings: (
    <svg {...ICON_PROPS}>
      <circle cx="8" cy="8" r="3.1" />
      <circle cx="8" cy="8" r="1.1" />
      <line x1="11.1" y1="8" x2="14.4" y2="8" />
      <line x1="10.2" y1="10.2" x2="12.5" y2="12.5" />
      <line x1="8" y1="11.1" x2="8" y2="14.4" />
      <line x1="5.8" y1="10.2" x2="3.5" y2="12.5" />
      <line x1="4.9" y1="8" x2="1.6" y2="8" />
      <line x1="5.8" y1="5.8" x2="3.5" y2="3.5" />
      <line x1="8" y1="4.9" x2="8" y2="1.6" />
      <line x1="10.2" y1="5.8" x2="12.5" y2="3.5" />
    </svg>
  ),
};

const VIEWS: { view: RailView; label: string; hint?: string }[] = [
  { view: "feed", label: "Feed", hint: "Feed — messages and activity in one view" },
  { view: "tasks", label: "Tasks" },
  { view: "integration", label: "Integration", hint: "Integration — where the worker branches stand" },
  { view: "scoreboard", label: "Scoreboard", hint: "Scoreboard — what each seat did, counted" },
];

const hhmm = (ms?: number) => {
  if (!ms) return "";
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

/// A past run's time as the rail shows it: today's clock, this week's day, else the date.
export function railWhen(ms: number | undefined, now = Date.now()): string {
  if (!ms) return "";
  const d = new Date(ms);
  const today = new Date(now);
  if (d.toDateString() === today.toDateString()) return hhmm(ms);
  const days = (new Date(today.toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 86_400_000;
  if (days > 0 && days < 7) return d.toLocaleDateString("en-US", { weekday: "short" });
  return d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
}

export function Sidebar({
  view,
  onSelect,
  messageCount,
  attention = {},
  needs,
  collapsed,
  onToggleCollapse,
  project,
  runs,
  onOpenRun,
}: SidebarProps) {
  const live = runs.find((r) => r.state === "running");
  const panes = needYou(attention);
  const needCount = needs?.count ?? panes.length;
  const needTitle = needs?.title ?? (panes.length > 0 ? needYouTitle(panes) : undefined);
  const past = runs.filter((r) => r.state !== "running").slice(0, RAIL_RUNS);
  const navButton = (item: { view: RailView; label: string; hint?: string }, extra?: ReactNode) => (
    <button
      key={item.view}
      role="tab"
      aria-selected={view === item.view}
      className={`nav ${view === item.view ? "nav--active" : ""}`}
      onClick={() => onSelect(item.view)}
      title={collapsed ? item.label : item.hint}
      aria-label={collapsed ? item.label : undefined}
    >
      <span className="nav__icon">{ICONS[item.view]}</span>
      <span className="nav__label">{item.label}</span>
      {extra}
    </button>
  );

  return (
    <nav className={`sidebar ${collapsed ? "sidebar--collapsed" : ""}`}>
      <button
        type="button"
        className="rail__tile"
        onClick={() => onSelect(live ? "fleet" : "home")}
        title={needCount > 0 ? needTitle : (project ?? "fleetor")}
        aria-label={project ?? "fleetor"}
      >
        {(project ?? "f").charAt(0).toUpperCase()}
        {needCount > 0 && <span className="rail__badge">{needCount}</span>}
      </button>
      <div className="rail__wordmark">fLeetor</div>
      <div className="rail__label">Project</div>
      <button
        type="button"
        className={`rail__project ${view === "home" ? "rail__project--on" : ""}`}
        onClick={() => onSelect("home")}
        title="Home"
      >
        {project ?? "fleetor"}
      </button>

      <div className="rail__runs" aria-label="Runs">
        {live && (
          <button
            type="button"
            className={`rail__run rail__run--live ${view === "fleet" ? "rail__run--on" : ""}`}
            onClick={() => onSelect("fleet")}
            title={needCount > 0 ? needTitle : undefined}
          >
            <span className="rail__live-dot" aria-hidden="true" />
            <span className="rail__run-label">Now</span>
            <span className="rail__run-time mono">{hhmm(live.started_ms)}</span>
            {needCount > 0 && <span className="nav__count nav__count--attention">{needCount}</span>}
          </button>
        )}
        {past.map((run) => (
          <button
            key={run.id}
            type="button"
            className={`rail__run ${run.cannot_reopen ? "rail__run--closed" : ""}`}
            disabled={!!run.cannot_reopen}
            title={run.cannot_reopen ? `Can’t reopen: ${run.cannot_reopen}` : goalTitle(run.label, run.target)}
            onClick={() => onOpenRun(run.id)}
          >
            <span className="rail__run-label">
              {goalTitle(run.label, run.target)}
              {run.cannot_reopen && " · can’t reopen"}
            </span>
            <span className="rail__run-time mono">{railWhen(run.started_ms)}</span>
          </button>
        ))}
        {runs.length > 0 ? (
          <button type="button" className="rail__all" onClick={() => onSelect("history")}>
            All runs
          </button>
        ) : (
          <div className="rail__run rail__run--none">No runs yet</div>
        )}
      </div>

      <div className="sidebar__nav" role="tablist" aria-label="Views">
        {VIEWS.filter((item) => runs.length > 0 || item.view === "scoreboard").map((item) =>
          navButton(
            item,
            item.view === "feed" && messageCount > 0 ? (
              <>
                <span className="nav__count">{messageCount}</span>
                <span className="nav__dot" aria-hidden="true" />
              </>
            ) : undefined,
          ),
        )}
      </div>

      <div className="sidebar__footer">
        {navButton({ view: "settings", label: "Settings" })}
        <button
          type="button"
          className="sidebar__toggle"
          onClick={onToggleCollapse}
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          title={`${collapsed ? "Expand" : "Collapse"} sidebar (⌘B)`}
        >
          <span className="nav__icon">
            <svg {...ICON_PROPS}>
              {collapsed ? (
                <polyline points="6.4,3.8 10.4,8 6.4,12.2" />
              ) : (
                <polyline points="9.6,3.8 5.6,8 9.6,12.2" />
              )}
            </svg>
          </span>
          <span className="nav__label">Collapse</span>
        </button>
      </div>
    </nav>
  );
}
