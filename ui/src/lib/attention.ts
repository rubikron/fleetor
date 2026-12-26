import type { Attention, AttentionMap, AttentionState, PaneStatus } from "../fleet/types";
import { statusTone, STATUS_LABEL } from "./statusTone";

export type Tone = "green" | "red" | "muted" | "coral";

const TONE: Record<AttentionState, Tone> = {
  working: "green",
  idle: "muted",
  quiet: "muted",
  "rate-limited": "coral",
  permission: "coral",
  dialog: "coral",
  errored: "red",
  exited: "red",
};

/// The word is the attention state's own; a pane with no signal keeps today's.
export function paneTone(status: PaneStatus, attention?: Attention): Tone {
  return attention ? TONE[attention.state] : statusTone(status);
}

export function paneWord(status: PaneStatus, attention?: Attention): string {
  return attention ? attention.state : STATUS_LABEL[status];
}

export function quietFor(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  if (seconds < 60) return `${seconds} s`;
  const minutes = Math.floor(seconds / 60);
  return minutes < 60 ? `${minutes} m` : `${Math.floor(minutes / 60)} h`;
}

/// Panes whose state needs the operator. Working and quiet never count.
export function needYou(map: AttentionMap): Attention[] {
  return Object.values(map)
    .filter((a): a is Attention => !!a && (a.state === "rate-limited" || a.state === "permission" || a.state === "dialog" || a.state === "errored" || a.state === "exited"))
    .sort((a, b) => a.pane.localeCompare(b.pane));
}

export function needYouTitle(rows: Attention[]): string {
  const list = rows.map((a) => `${a.pane} ${a.state}`).join(", ");
  return `${rows.length} ${rows.length === 1 ? "pane needs" : "panes need"} you: ${list}`;
}
