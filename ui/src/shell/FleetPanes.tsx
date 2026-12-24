// Every seat's terminal, mounted once per launch into the PaneHost.

import { TerminalPane } from "../components/TerminalPane";
import { PaneHost } from "./PaneHost";
import {
  ORCH,
  WORKER_SLOTS,
  workerPane,
  type AttentionMap,
  type PaneId,
  type PaneIdentityMap,
  type PaneStatus,
} from "../fleet/types";
import type { ContextGaugeMap } from "../fleet/useContextGauge";
import type { Theme } from "../ui/useTheme";

const ORCH_SCROLLBACK = 10000;
const WORKER_SCROLLBACK = 2000;

export const ALL_PANES: { pane: PaneId; label: string; scrollback: number }[] = [
  { pane: ORCH, label: "orchestrator", scrollback: ORCH_SCROLLBACK },
  ...WORKER_SLOTS.map((slot) => ({
    pane: workerPane(slot),
    label: workerPane(slot),
    scrollback: WORKER_SCROLLBACK,
  })),
];

interface FleetPanesProps {
  started: boolean;
  /// Worker seats this fleet left `off` (D-222): no pty is ever spawned for them.
  off: Set<PaneId>;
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
  const { started, off, statuses, panes, fontSize, theme, onStatus, onRestart, onRegisterFocus, gauges, attention } =
    props;
  return (
    <PaneHost
      panes={ALL_PANES.filter(({ pane }) => !off.has(pane)).map(({ pane, label, scrollback }) => ({
        pane,
        element: (
          <TerminalPane
            pane={pane}
            label={label}
            scrollback={scrollback}
            started={started}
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
