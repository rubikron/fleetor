// The sidebar (D-307): the project row, Home and New fleet; the runs; the views;
// plan usage and the fleet's totals in its foot. Every row is one component on
// two left edges: icons and labels, then text. The live run's row counts what
// needs the operator, so a document tab never hides that.

import type { ReactNode } from "react";
import type { AttentionMap, RunRecord } from "../fleet/types";
import { needYou, needYouTitle } from "../lib/attention";
import { goalTitle } from "../lib/names";
import { PanelIcon } from "../shell/Frame";
import { Tip } from "../shell/Tip";
import { Wordmark } from "./Wordmark";
import { latestPerGoal } from "../lib/goals";

// Where the operator can be. `home` and `fleet` are the centre's own tabs; the
// rest open as document tabs. `src-tauri/tests/views.rs` reads this union.
export type View =
  | "home"
  | "fleet"
  | "feed"
  | "tasks"
  | "integration"
  | "history"
  | "scoreboard"
  | "settings";

type RailView = "tasks" | "feed" | "integration" | "scoreboard";

/// How many past runs the sidebar lists before "All runs".
export const RAIL_RUNS = 6;

interface SidebarProps {
  view: View;
  onSelect: (view: View) => void;
  messageCount: number;
  taskCount?: number;
  attention?: AttentionMap;
  /// Every open needs-you item (D-380); without it the sidebar counts panes from `attention`.
  needs?: { count: number; title: string };
  onHide: () => void;
  onNewFleet?: () => void;
  /// The New fleet dialog is open: its row is the selected one.
  newFleetOpen?: boolean;
  /// The target folder's name.
  project?: string;
  runs: RunRecord[];
  /// The live run's title when its record has none, e.g. the order's purpose.
  liveTitle?: string;
  /// A past run shown in a document tab; its row is the selected one (D-307).
  shownRun?: string;
  onOpenRun: (id: string) => void;
  /// The running fleet's miniature, under its row (D-499).
  mini?: ReactNode;
  /// Plan usage rows, under the foot's hairline.
  usage?: ReactNode;
  /// The fleet's totals, beside the settings gear, e.g. "orch + 3 live · 2 of 5 accepted".
  totals?: string;
}

const ICON = {
  viewBox: "0 0 16 16",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.6,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
  "aria-hidden": true,
};

const GLYPH = {
  folder: <path d="M2 4.5h4l1.5 1.5H14V12H2z" />,
  home: <path d="M2.5 7.5 8 3l5.5 4.5V13h-11z" />,
  plus: <path d="M8 3v10M3 8h10" />,
  run: <path d="M3 4h10M3 8h10M3 12h6" />,
  tasks: (
    <>
      <rect x="2.5" y="3" width="3" height="3" rx=".6" />
      <path d="M8 4.5h5.5" />
      <rect x="2.5" y="10" width="3" height="3" rx=".6" />
      <path d="M8 11.5h5.5" />
    </>
  ),
  feed: <path d="M3 3h10v7H7l-3 3v-3H3z" />,
  integration: (
    <>
      <circle cx="4" cy="4" r="1.5" />
      <circle cx="4" cy="12" r="1.5" />
      <circle cx="12" cy="8" r="1.5" />
      <path d="M4 5.5v5M5.5 4H8a2.5 2.5 0 0 1 2.5 2.5V8" />
    </>
  ),
  scoreboard: <path d="M3 13V8M8 13V3M13 13V6" />,
  chev: <path d="m4 6 4 4 4-4" />,
  gear: (
    <>
      <circle cx="8" cy="8" r="2.2" />
      <path d="M8 2v1.6M8 12.4V14M2 8h1.6M12.4 8H14M3.8 3.8l1.1 1.1M11.1 11.1l1.1 1.1M3.8 12.2l1.1-1.1M11.1 4.9l1.1-1.1" />
    </>
  ),
};
export type Glyph = keyof typeof GLYPH;

export const Icon = ({ name }: { name: Glyph }) => <svg {...ICON}>{GLYPH[name]}</svg>;

/// The one row: an icon, the text, and right-aligned meta.
function Row({ icon, text, meta, on, muted, title, disabled, onClick, className = "" }: {
  icon?: Glyph;
  text: ReactNode;
  meta?: ReactNode;
  on?: boolean;
  muted?: boolean;
  title?: string;
  disabled?: boolean;
  onClick?: () => void;
  className?: string;
}) {
  return (
    <button
      type="button"
      className={`side__row ${on ? "side__row--on" : ""} ${muted ? "side__row--mute" : ""} ${className}`.replace(/\s+/g, " ").trim()}
      aria-current={on || undefined}
      disabled={disabled}
      onClick={onClick}
    >
      <span className="side__icon">{icon && <Icon name={icon} />}</span>
      {typeof text === "string" ? (
        <Tip text={title ?? text} always={!!title && title !== text}>
          <span className="side__text">{text}</span>
        </Tip>
      ) : (
        <span className="side__text">{text}</span>
      )}
      {/* The hover text, for a screen reader too, when it says more than the row (D-461). */}
      {title && title !== text && <span className="vh">{title}</span>}
      {meta}
    </button>
  );
}

const VIEWS: { view: RailView; label: string; hint?: string }[] = [
  { view: "tasks", label: "Tasks" },
  { view: "feed", label: "Feed", hint: "Feed: messages between the seats" },
  { view: "integration", label: "Integration", hint: "Integration: where the worker branches stand" },
  { view: "scoreboard", label: "Scoreboard", hint: "Scoreboard: what each seat did, counted" },
];

const hhmm = (ms?: number) => {
  if (!ms) return "";
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

/// A past run's time as the sidebar shows it: today's clock, this week's day, else the date.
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
  taskCount = 0,
  attention = {},
  needs,
  onHide,
  onNewFleet,
  newFleetOpen,
  project,
  runs,
  liveTitle,
  shownRun,
  onOpenRun,
  mini,
  usage,
  totals,
}: SidebarProps) {
  const live = runs.find((r) => r.state === "running");
  const panes = needYou(attention);
  const needCount = needs?.count ?? panes.length;
  const needTitle = needs?.title ?? (panes.length > 0 ? needYouTitle(panes) : undefined);
  // Rows are goals (D-307): the live run's goal, then each other goal's newest sitting.
  const goals = latestPerGoal(live ? [live, ...runs.filter((r) => r !== live)] : runs);
  const past = goals.filter((r) => r.state !== "running").slice(0, RAIL_RUNS);
  const count = (n: number, hot = false) =>
    n > 0 ? <span className={hot ? "nav__count nav__count--attention" : "nav__count"}>{n}</span> : undefined;
  const meta = (text: string) => (text ? <span className="side__meta">{text}</span> : undefined);

  return (
    <nav className="sidebar">
      <div className="side__top" data-tauri-drag-region="deep">
        <Wordmark />
        <PanelIcon side="left" onClick={onHide} label="Hide sidebar (⌘B)" />
      </div>
      <div className="side__body">
        <Row
          icon="folder"
          className="side__project"
          text={project ?? "No folder"}
          meta={
            <span className="side__chev">
              <Icon name="chev" />
            </span>
          }
          onClick={() => onSelect("home")}
          title={project}
        />
        <Row icon="home" text="Home" on={view === "home" && !shownRun && !newFleetOpen} onClick={() => onSelect("home")} />
        {onNewFleet && <Row icon="plus" text="New fleet" on={newFleetOpen} onClick={onNewFleet} />}
        <div className="side__hair" />

        <div className="side__label">Fleets</div>
        {live && (
          <div className={mini && view === "fleet" && !shownRun ? "side__live side__live--on" : "side__live"}>
            <Row
              icon="run"
              className="side__run--live side__row--sub"
              text={goalTitle(live.label, live.target) || liveTitle || "Running fleet"}
              meta={needCount > 0 ? count(needCount, true) : meta(hhmm(live.started_ms))}
              on={view === "fleet" && !shownRun}
              title={needCount > 0 ? needTitle : undefined}
              onClick={() => onSelect("fleet")}
            />
            {mini}
          </div>
        )}
        {past.map((run) => (
          <Row
            key={run.id}
            icon="run"
            text={`${goalTitle(run.label, run.target)}${run.cannot_reopen ? " · can’t reopen" : ""}`}
            meta={meta(railWhen(run.started_ms))}
            on={run.id === shownRun}
            muted={!!run.cannot_reopen}
            disabled={!!run.cannot_reopen}
            title={run.cannot_reopen ? `Can’t reopen: ${run.cannot_reopen}` : goalTitle(run.label, run.target)}
            onClick={() => onOpenRun(run.id)}
            className={run.cannot_reopen ? "side__run--closed side__row--sub" : "side__row--sub"}
          />
        ))}
        {runs.length > 0 ? (
          <Row icon="run" text="All fleets" on={view === "history"} onClick={() => onSelect("history")} className="side__row--sub side__all" />
        ) : (
          <div className="side__none">No fleets yet</div>
        )}

        <div className="side__label">Views</div>
        {VIEWS.filter((item) => runs.length > 0 || item.view === "scoreboard").map((item) => (
          <Row
            key={item.view}
            icon={item.view}
            text={item.label}
            title={item.hint}
            on={view === item.view}
            meta={item.view === "feed" ? count(messageCount) : item.view === "tasks" ? count(taskCount) : undefined}
            onClick={() => onSelect(item.view)}
          />
        ))}
      </div>
      <div className="side__foot">
        {usage}
        <div className="side__totals">
          <span className="side__totals-text">{totals ?? (usage ? "plan usage this week" : "Plan usage shows once a fleet runs.")}</span>
          <button type="button" className="ghost" onClick={() => onSelect("settings")} title="Settings" aria-label="Settings">
            <Icon name="gear" />
          </button>
        </div>
      </div>
    </nav>
  );
}
