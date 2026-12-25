// What the command palette lists (D-460), built from App's own handlers.

import type { View } from "../components/Sidebar";
import type { PaneId, RunRecord } from "../fleet/types";
import { latestPerGoal } from "../lib/goals";
import { goalTitle } from "../lib/names";
import { isMac, type Command } from "./CommandPalette";
import { PANEL_TABS, STRIP_TABS, type PanelTabId, type StripTabId } from "./RightPanel";

export interface PaletteContext {
  runs: RunRecord[];
  /// orch first, then the live workers; empty with no fleet.
  roster: PaneId[];
  sbOff: boolean;
  rpOff: boolean;
  theme: "dark" | "light";
  go: (view: View) => void;
  openReview: (run: RunRecord) => void;
  openSeat: (pane: PaneId) => void;
  panelTab: (tab: PanelTabId) => void;
  stripTab: (tab: StripTabId) => void;
  newFleet: () => void;
  /// Present while a fleet runs: opens Stop fleet's in-place confirm.
  askStop?: () => void;
  toggleSidebar: () => void;
  togglePanel: () => void;
  toggleTheme: () => void;
}

const VIEWS: { view: View; label: string; needsRuns: boolean }[] = [
  { view: "tasks", label: "Tasks", needsRuns: true },
  { view: "feed", label: "Feed", needsRuns: true },
  { view: "integration", label: "Integration", needsRuns: true },
  { view: "scoreboard", label: "Scoreboard", needsRuns: false },
  { view: "settings", label: "Settings", needsRuns: false },
];

export function paletteCommands(c: PaletteContext): Command[] {
  const goals = latestPerGoal(c.runs);
  const live = goals.find((r) => r.state === "running");
  const cmds: Command[] = [{ id: "home", label: "Home", hint: "View", run: () => c.go("home") }];
  // A goal goes to its fleet when it runs and to its newest review otherwise: Continue
  // reopens a fleet, so it stays on Home, the sidebar and All fleets.
  if (live) cmds.push({ id: `goal:${live.id}`, label: goalTitle(live.label, live.target) || "Running fleet", hint: "Fleet · running", run: () => c.go("fleet") });
  for (const run of goals) {
    if (run === live) continue;
    cmds.push({ id: `goal:${run.id}`, label: goalTitle(run.label, run.target) || run.id, hint: "Fleet · review", run: () => c.openReview(run) });
  }
  if (c.runs.length > 0) cmds.push({ id: "history", label: "All fleets", hint: "View", run: () => c.go("history") });
  for (const v of VIEWS) {
    if (v.needsRuns && c.runs.length === 0) continue;
    cmds.push({ id: v.view, label: v.label, hint: "View", run: () => c.go(v.view) });
  }
  for (const pane of c.roster) cmds.push({ id: `seat:${pane}`, label: pane, hint: "Seat", run: () => c.openSeat(pane) });
  for (const t of PANEL_TABS) cmds.push({ id: `panel:${t.id}`, label: t.label, hint: "Panel", run: () => c.panelTab(t.id) });
  for (const t of STRIP_TABS) cmds.push({ id: `strip:${t.id}`, label: t.label, hint: "Bottom strip", run: () => c.stripTab(t.id) });
  cmds.push({ id: "new-fleet", label: "New fleet", hint: "Fleet", run: c.newFleet });
  if (c.askStop) cmds.push({ id: "stop", label: "Stop fleet", hint: "Fleet · asks first", run: c.askStop });
  cmds.push(
    { id: "sidebar", label: c.sbOff ? "Show sidebar" : "Hide sidebar", hint: isMac ? "⌘B" : "Ctrl B", run: c.toggleSidebar },
    { id: "panel", label: c.rpOff ? "Show panel" : "Hide panel", hint: "Layout", run: c.togglePanel },
    { id: "theme", label: c.theme === "dark" ? "Switch to light theme" : "Switch to dark theme", hint: "Theme", run: c.toggleTheme },
  );
  return cmds;
}
