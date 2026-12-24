// The running canvas (D-254, D-381): orch's column on the left, the right-panel
// slot beside it, and the seat sheet a drill-in opens.

import { useState, type ReactNode } from "react";
import { OperatorComposer } from "../components/OperatorComposer";
import { PaneSlot } from "./PaneHost";
import { Sheet } from "./sheets";
import { ChatView, ModeToggle, type PaneMode } from "./ChatView";
import { useChat } from "../fleet/chat";
import { ORCH, type PaneId, type PaneIdentity } from "../fleet/types";

export interface PaneModes {
  mode: (pane: PaneId) => PaneMode;
  setMode: (pane: PaneId, mode: PaneMode) => void;
  now: number;
}

/// A pane's body: its chat, or its terminal when chat is off or has nothing to read.
function usePaneBody(pane: PaneId, modes: PaneModes) {
  const wanted = modes.mode(pane);
  const chat = useChat(pane, wanted === "chat");
  const chatOk = chat.supported !== false;
  const mode: PaneMode = chatOk ? wanted : "terminal";
  const toggle = <ModeToggle mode={mode} chatOk={chatOk} onMode={(m) => modes.setMode(pane, m)} />;
  const body =
    mode === "chat" ? (
      <ChatView items={chat.items} modifiedMs={chat.modifiedMs} now={modes.now} onTerminal={() => modes.setMode(pane, "terminal")} />
    ) : (
      <PaneSlot pane={pane} />
    );
  return { toggle, body };
}

export function OrchColumn({ modes, identity }: { modes: PaneModes; identity?: PaneIdentity }) {
  const { toggle, body } = usePaneBody(ORCH, modes);
  return (
    <section className="orch-column" aria-label="orch">
      <header className="pane-bar">
        <span className="pane-bar__name mono">orch</span>
        {identity && <span className="pane-bar__meta">{[identity.harness, identity.model].filter(Boolean).join(" · ")}</span>}
        <span className="pane-bar__grow" />
        {toggle}
      </header>
      {body}
      <OperatorComposer replyTo={null} fixedTarget={ORCH} />
    </section>
  );
}

/// `panel` is the right-panel slot: the overview while building, the order before approval (WP-42).
export function Canvas({ panel, modes, orch }: { panel: ReactNode; modes: PaneModes; orch?: PaneIdentity }) {
  return (
    <div className="canvas">
      <OrchColumn modes={modes} identity={orch} />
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
  modes: PaneModes;
}

export function SeatSheet({ pane, identity, off, backLabel, onBack, modes }: SeatSheetProps) {
  const meta = identity ? [identity.harness, identity.model].filter(Boolean).join(" · ") : undefined;
  if (off) {
    return (
      <Sheet width="seat" title={<span className="mono">{pane}</span>} meta={meta} backLabel={backLabel} onBack={onBack}>
        <div className="pane-off mono">{pane} is off in this fleet</div>
      </Sheet>
    );
  }
  return <LiveSeatSheet pane={pane} meta={meta} backLabel={backLabel} onBack={onBack} modes={modes} />;
}

function LiveSeatSheet({ pane, meta, backLabel, onBack, modes }: { pane: PaneId; meta?: string; backLabel: string; onBack: () => void; modes: PaneModes }) {
  const { toggle, body } = usePaneBody(pane, modes);
  return (
    <Sheet
      width="seat"
      title={<span className="mono">{pane}</span>}
      meta={meta}
      actions={toggle}
      backLabel={backLabel}
      onBack={onBack}
      footer={<OperatorComposer replyTo={null} fixedTarget={pane} />}
    >
      {body}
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
