// Continue (D-440): reopen a lineage and leave an unsent draft for orch. The app
// never sends the draft; the operator does (D-110).

import { runCard } from "./api";
import { ORCH, type PaneId, type RunCard } from "./types";

/// The draft orch's message box holds after Continue. Empty sections are left out.
export function buildDraft(card: RunCard): string {
  const goal = card.goal ?? card.label;
  const parts = [`Picking this goal back up: ${goal}.`];
  if (card.open_tasks.length > 0) {
    const lines = card.open_tasks.map((t) => {
      const who = t.owner ? `${t.owner}, ${t.status}` : "unowned";
      const receipt = t.last_receipt ? `; last receipt ${t.last_receipt}` : "";
      return `- #${t.number} ${t.outcome} (${who}${receipt})`;
    });
    parts.push(["Still open from last time:", ...lines].join("\n"));
  }
  if (card.findings.length > 0) {
    parts.push(["Standing orders from the review:", ...card.findings.map((f) => `- ${f}`)].join("\n"));
  }
  parts.push("Let's plan the next round.");
  return parts.join("\n\n");
}

export const DRAFT_NOTE = "Draft from your last run · not sent until you send it";

export interface ContinueDeps {
  /// The reopen the rail and Home already use; false when no fleet came up.
  open: (id: string) => Promise<boolean | void> | boolean | void;
  /// S5's `setDraft` on orch's message box.
  setDraft: (text: string, pane?: PaneId, note?: string) => void;
  card?: (id: string) => Promise<RunCard>;
}

/// Read the lineage's card before reopening (the reopen archives the live run),
/// reopen, then leave the draft. A card that can't be read still reopens, without one.
export async function continueRun(id: string, deps: ContinueDeps): Promise<void> {
  const card = await (deps.card ?? runCard)(id).catch(() => null);
  const opened = await deps.open(id);
  if (opened === false || !card) return;
  deps.setDraft(buildDraft(card), ORCH, DRAFT_NOTE);
}
