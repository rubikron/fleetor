import { TerminalPane } from "./TerminalPane";
import { MissionControl } from "./MissionControl";
import {
  ORCH,
  WORKER_SLOTS,
  workerPane,
  type AttentionMap,
  type PaneId,
  type PaneIdentityMap,
  type PaneStatus,
  type MessageEvent,
  type ChainEvent,
} from "../fleet/types";
import type { ContextGaugeMap } from "../fleet/useContextGauge";
import type { TaskStoreInfo } from "../fleet/useFleet";
import type { Theme } from "../ui/useTheme";

const ORCH_SCROLLBACK = 10000;
const WORKER_SCROLLBACK = 2000;

const ALL_PANES: { pane: PaneId; label: string; scrollback: number }[] = [
  { pane: ORCH, label: "orchestrator", scrollback: ORCH_SCROLLBACK },
  ...WORKER_SLOTS.map((slot) => ({
    pane: workerPane(slot),
    label: workerPane(slot),
    scrollback: WORKER_SCROLLBACK,
  })),
];

interface TerminalGridProps {
  started: boolean;
  /// Worker seats this fleet left `off` (D-222): no pty is ever spawned for them.
  off: Set<PaneId>;
  selected: PaneId;
  onSelect: (pane: PaneId) => void;
  statuses: Record<PaneId, PaneStatus>;
  panes: PaneIdentityMap;
  fontSize: number;
  theme: Theme;
  onStatus: (pane: PaneId, status: PaneStatus) => void;
  onRestart: (pane: PaneId) => void;
  unreadPanes: Set<PaneId>;
  onRegisterFocus: (pane: PaneId, focus: () => void) => void;
  gauges: ContextGaugeMap;
  attention: AttentionMap;
  attentionFailed: boolean;
  messages: MessageEvent[];
  chain: ChainEvent[];
  taskStore: TaskStoreInfo | null;
}

export function TerminalGrid({
  started,
  off,
  selected,
  onSelect,
  statuses,
  panes,
  fontSize,
  theme,
  onStatus,
  onRestart,
  unreadPanes,
  onRegisterFocus,
  gauges,
  attention,
  attentionFailed,
  messages,
  chain,
  taskStore,
}: TerminalGridProps) {
  return (
    <div className="fleet-layout">
      <div className="fleet-layout__terminal">
        {ALL_PANES.map(({ pane, label, scrollback }) => (
          <div
            key={pane}
            className={`pane-slot ${selected === pane ? "" : "is-hidden"}`}
          >
            {off.has(pane) ? (
              <div className="pane-off mono">{label} is off in this fleet</div>
            ) : (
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
            )}
          </div>
        ))}
      </div>
      <div className="fleet-layout__control">
        <MissionControl
          selected={selected}
          onSelect={onSelect}
          statuses={statuses}
          off={off}
          panes={panes}
          gauges={gauges}
          attention={attention}
          attentionFailed={attentionFailed}
          messages={messages}
          chain={chain}
          taskStore={taskStore}
          unreadPanes={unreadPanes}
        />
      </div>
    </div>
  );
}
