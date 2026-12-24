// The running canvas (D-254, D-381): orch's column on the left, the right-panel
// slot beside it, and the seat sheet a drill-in opens.

import type { ReactNode } from "react";
import { PaneSlot } from "./PaneHost";
import { Sheet } from "./sheets";
import { ChatInput, ChatView, ModeToggle, type PaneMode } from "./ChatView";
import { useChat } from "../fleet/chat";
import { WorktreeViewer } from "../viewer/WorktreeViewer";
import { seatLabel } from "../lib/names";
import { ORCH, type PaneId, type PaneIdentity } from "../fleet/types";

export interface PaneModes {
  mode: (pane: PaneId) => PaneMode;
  setMode: (pane: PaneId, mode: PaneMode) => void;
  /// What an open permission dialog asks for (D-452).
  permission: (pane: PaneId) => string | undefined;
  now: number;
}

/// A pane's body: its chat, or its terminal when chat is off or has nothing to read.
function usePaneBody(pane: PaneId, modes: PaneModes, side?: ReactNode) {
  const wanted = modes.mode(pane);
  const chat = useChat(pane, wanted === "chat");
  const chatOk = chat.supported !== false;
  const mode: PaneMode = chatOk ? wanted : "terminal";
  const toggle = <ModeToggle mode={mode} chatOk={chatOk} onMode={(m) => modes.setMode(pane, m)} />;
  const body =
    mode === "chat" ? (
      <ChatView
        pane={pane}
        items={chat.items}
        empty={chat.empty}
        modifiedMs={chat.modifiedMs}
        permission={modes.permission(pane)}
        now={modes.now}
        onTerminal={() => modes.setMode(pane, "terminal")}
        side={side}
      />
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
        {identity && <span className="pane-bar__meta">{seatLabel(identity.harness, identity.model)}</span>}
        <span className="pane-bar__grow" />
        {toggle}
      </header>
      {body}
      <ChatInput pane={ORCH} />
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
  /// The task the seat holds, e.g. "#14 Redis store".
  task?: string;
  off: boolean;
  backLabel: string;
  onBack: () => void;
  modes: PaneModes;
}

export function SeatSheet({ pane, identity, task, off, backLabel, onBack, modes }: SeatSheetProps) {
  const meta = [seatLabel(identity?.harness, identity?.model), task].filter(Boolean).join(" · ") || undefined;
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
  const { toggle, body } = usePaneBody(pane, modes, <WorktreeViewer pane={pane} />);
  return (
    <Sheet
      width="seat"
      title={<span className="mono">{pane}</span>}
      meta={meta}
      actions={toggle}
      backLabel={backLabel}
      onBack={onBack}
      footer={<ChatInput pane={pane} />}
    >
      {body}
    </Sheet>
  );
}

interface StopConfirmProps {
  stopping: boolean;
  /// Blocks not yet accepted, which the review will list as open.
  openBlocks: number;
  onConfirm: () => void;
  onCancel: () => void;
}

/// Stop fleet asks once, in place, under the needs-you head (D-384); nothing is sent to an agent (D-110).
const WORDS = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];

/// The prototype's confirm card (D-305): what stops, what is kept, and what the review will show.
export function StopConfirm({ stopping, openBlocks, onConfirm, onCancel }: StopConfirmProps) {
  const open =
    openBlocks > 0
      ? ` ${WORDS[openBlocks] ?? openBlocks} open block${openBlocks === 1 ? "" : "s"} appear${openBlocks === 1 ? "s" : ""} in the review as open, not failed.`
      : "";
  return (
    <div className="stop-confirm" role="group" aria-label="Stop the fleet">
      <b className="stop-confirm__title">Stop the fleet?</b>
      <p className="stop-confirm__body">
        Every seat stops. Branches, worktrees and receipts are kept in the fleet&apos;s clone; your folder is untouched until you land.
        {open}
      </p>
      <span className="stop-confirm__acts">
        <button type="button" className="btn btn--primary" onClick={onConfirm} disabled={stopping}>
          {stopping ? "Stopping…" : "Stop and review"}
        </button>
        <button type="button" className="btn" onClick={onCancel} disabled={stopping}>
          Keep running
        </button>
      </span>
    </div>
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
