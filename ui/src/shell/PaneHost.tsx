// Every pane's xterm lives here and is never torn down (L7). Each one renders
// into a detached node that a PaneSlot adopts wherever the pane is shown (orch's
// column, a seat sheet); when no slot holds it, it waits in the parking lot.

import { useLayoutEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { PaneId } from "../fleet/types";

const nodes = new Map<PaneId, HTMLDivElement>();
let parking: HTMLDivElement | null = null;

function paneNode(pane: PaneId): HTMLDivElement {
  let node = nodes.get(pane);
  if (!node) {
    node = document.createElement("div");
    node.className = "pane-node";
    node.dataset.pane = pane;
    nodes.set(pane, node);
  }
  return node;
}

function nudgeResize() {
  window.setTimeout(() => window.dispatchEvent(new Event("resize")), 0);
}

interface PaneHostProps {
  panes: { pane: PaneId; element: ReactNode }[];
}

export function PaneHost({ panes }: PaneHostProps) {
  const lotRef = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    parking = lotRef.current;
    for (const { pane } of panes) {
      const node = paneNode(pane);
      if (!node.parentElement && parking) parking.appendChild(node);
    }
  });
  return (
    <div ref={lotRef} className="pane-parking" aria-hidden="true">
      {panes.map(({ pane, element }) => createPortal(element, paneNode(pane), pane))}
    </div>
  );
}

/// Shows `pane`'s terminal here for as long as this slot is mounted.
export function PaneSlot({ pane }: { pane: PaneId }) {
  const slotRef = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const slot = slotRef.current;
    if (!slot) return;
    const node = paneNode(pane);
    slot.appendChild(node);
    nudgeResize();
    return () => {
      if (node.parentElement === slot && parking) parking.appendChild(node);
    };
  }, [pane]);
  return <div ref={slotRef} className="pane-slot" />;
}
