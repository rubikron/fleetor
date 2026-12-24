// The running canvas (D-254, D-381): orch's column on the left, the right-panel
// slot beside it, and the seat sheet a drill-in opens.

import { useState, type ReactNode } from "react";
import { OperatorComposer } from "../components/OperatorComposer";
import { PaneSlot } from "./PaneHost";
import { Sheet } from "./sheets";
import { ORCH, type PaneId, type PaneIdentity } from "../fleet/types";

export function OrchColumn() {
  return (
    <section className="orch-column" aria-label="orch">
      <PaneSlot pane={ORCH} />
      <OperatorComposer replyTo={null} fixedTarget={ORCH} />
    </section>
  );
}

/// `panel` is the right-panel slot: the overview while building, the order before approval (WP-42).
export function Canvas({ panel }: { panel: ReactNode }) {
  return (
    <div className="canvas">
      <OrchColumn />
      <section className="canvas__panel">{panel}</section>
    </div>
  );
}

interface SeatSheetProps {
  pane: PaneId;
  identity?: PaneIdentity;
  off: boolean;
  backLabel: string;
  onBack: () => void;
}

export function SeatSheet({ pane, identity, off, backLabel, onBack }: SeatSheetProps) {
  const meta = identity ? [identity.harness, identity.model].filter(Boolean).join(" · ") : undefined;
  return (
    <Sheet
      width="seat"
      title={<span className="mono">{pane}</span>}
      meta={meta}
      backLabel={backLabel}
      onBack={onBack}
      footer={off ? undefined : <OperatorComposer replyTo={null} fixedTarget={pane} />}
    >
      {off ? <div className="pane-off mono">{pane} is off in this fleet</div> : <PaneSlot pane={pane} />}
    </Sheet>
  );
}

interface StopFleetViewProps {
  seats: number;
  confirming: boolean;
  stopping: boolean;
  onAsk: () => void;
  onConfirm: () => void;
  onCancel: () => void;
}

/// Stop asks once, in place; nothing is sent to an agent (D-110).
export function StopFleetView({ seats, confirming, stopping, onAsk, onConfirm, onCancel }: StopFleetViewProps) {
  if (!confirming) {
    return (
      <button type="button" className="btn btn--quiet" onClick={onAsk}>
        Stop fleet
      </button>
    );
  }
  return (
    <span className="stop-confirm" role="group" aria-label="Stop fleet">
      <span>
        Stop {seats} {seats === 1 ? "seat" : "seats"}? Work in progress stays in each worktree, and the run is
        archived.
      </span>
      <button type="button" className="btn" onClick={onConfirm} disabled={stopping}>
        {stopping ? "Stopping…" : "Stop fleet"}
      </button>
      <button type="button" className="btn btn--quiet" onClick={onCancel} disabled={stopping}>
        Cancel
      </button>
    </span>
  );
}

export function StopFleet({ seats, onStop }: { seats: number; onStop: () => Promise<void> }) {
  const [confirming, setConfirming] = useState(false);
  const [stopping, setStopping] = useState(false);
  return (
    <StopFleetView
      seats={seats}
      confirming={confirming}
      stopping={stopping}
      onAsk={() => setConfirming(true)}
      onCancel={() => setConfirming(false)}
      onConfirm={() => {
        setStopping(true);
        void onStop().finally(() => {
          setStopping(false);
          setConfirming(false);
        });
      }}
    />
  );
}

interface PanelProps {
  title: string;
  actions?: ReactNode;
  children: ReactNode;
}

export function Panel({ title, actions, children }: PanelProps) {
  return (
    <div className="panel">
      <header className="panel__head">
        <h2 className="panel__title">{title}</h2>
        <span className="panel__grow" />
        {actions}
      </header>
      <div className="panel__body">{children}</div>
    </div>
  );
}
