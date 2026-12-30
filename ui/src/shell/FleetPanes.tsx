// Every seat's terminal, mounted once per launch into the PaneHost.

import { TerminalPane } from "../components/TerminalPane";
import { PaneHost } from "./PaneHost";
import {
  ORCH,
  type AttentionMap,
  type PaneId,
  type PaneIdentityMap,
  type PaneStatus,
} from "../fleet/types";
import type { ContextGaugeMap } from "../fleet/useContextGauge";
import type { Move } from "../fleet/useFleet";
import type { Theme } from "../ui/useTheme";

const ORCH_SCROLLBACK = 10000;
const WORKER_SCROLLBACK = 2000;

const panesFor = (seats: PaneId[]) => [
  { pane: ORCH, label: "orchestrator", scrollback: ORCH_SCROLLBACK },
  ...seats.map((pane) => ({ pane, label: pane, scrollback: WORKER_SCROLLBACK })),
];

interface FleetPanesProps {
  started: boolean;
  /// The live workers (D-247); a seat added mid-run mounts here, and its mount spawns it.
  seats: PaneId[];
  /// Suspended seats (D-335): mounted, never spawned; a resume spawns them.
  suspended: PaneId[];
  /// A move starts a new session in the seat, so its terminal starts over (D-508).
  moves: Partial<Record<PaneId, Move>>;
  statuses: Record<PaneId, PaneStatus>;
  panes: PaneIdentityMap;
  fontSize: number;
  theme: Theme;
  onStatus: (pane: PaneId, status: PaneStatus) => void;
  onRestart: (pane: PaneId) => void;
  onRegisterFocus: (pane: PaneId, focus: () => void) => void;
  gauges: ContextGaugeMap;
  attention: AttentionMap;
}

export function FleetPanes(props: FleetPanesProps) {
  const { started, seats, suspended, moves, statuses, panes, fontSize, theme, onStatus, onRestart, onRegisterFocus, gauges, attention } =
    props;
  return (
    <PaneHost
      panes={panesFor(seats).map(({ pane, label, scrollback }) => ({
        pane,
        element: (
          <TerminalPane
            key={moves[pane]?.count ?? 0}
            pane={pane}
            label={label}
            scrollback={scrollback}
            started={started && !suspended.includes(pane)}
            status={statuses[pane] ?? "idle"}
            identity={panes[pane]}
            fontSize={fontSize}
            theme={theme}
            onStatus={onStatus}
            onRestart={() => onRestart(pane)}
            onFocusReady={(focus) => onRegisterFocus(pane, focus)}
            gauge={gauges[pane]}
            attention={attention[pane]}
          />
        ),
      }))}
    />
  );
}
