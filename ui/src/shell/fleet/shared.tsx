// What the Map, the Timeline and the side column draw alike (D-499).

import { who, type ViewMsg, type ViewState } from "../../fleet/view/model";
import type { Select } from "../../fleet/view/model";

export interface ViewProps {
  st: ViewState;
  select: Select;
  /// Milliseconds that read as one second: more than 1000 while a long run replays.
  unit: number;
  reduced: boolean;
  onPick: (type: "seat" | "part" | "thread", id: string) => void;
}

export const sel = (select: Select, type: string, id: string) => (select?.type === type && select.id === id ? " sel" : "");

/// The newest message `test` accepts.
export function lastMsg(msgs: ViewMsg[], test: (m: ViewMsg) => boolean): ViewMsg | undefined {
  for (let i = msgs.length - 1; i >= 0; i--) if (test(msgs[i])) return msgs[i];
  return undefined;
}

export const talking = (st: ViewState, unit: number) => {
  const m = st.msgs[st.msgs.length - 1];
  return m && st.t - m.t <= 3 * unit ? m : null;
};

export function Said({ st, msg, cls, unit, quiet, empty, flip, onPick }: {
  st: ViewState;
  msg: ViewMsg | undefined;
  cls: string;
  unit: number;
  quiet?: boolean;
  empty: string;
  /// Where it sits, for a message that fades in over the last one.
  flip?: string;
  onPick: ViewProps["onPick"];
}) {
  const mark = flip && `${flip}-${msg?.id ?? "none"}`;
  if (!msg)
    return (
      <p className={`fl-said ${cls} none`} data-flip={mark}>
        {empty}
      </p>
    );
  return (
    <button
      type="button"
      data-flip={mark}
      className={`fl-said ${cls}${st.t - msg.t <= 6 * unit ? "" : " old"}${quiet ? " fl-quiet" : ""}`}
      onClick={() => onPick("thread", msg.thread)}
    >
      <b>
        {who(msg.from)} to {who(msg.to)}
      </b>
      <span>{msg.body}</span>
    </button>
  );
}

/// The timer a length into the run reads as: 1:05, or 2:01:05.
export function clock(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const mm = Math.floor((s % 3600) / 60);
  const ss = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(mm).padStart(2, "0")}:${ss}` : `${mm}:${ss}`;
}

/// The pixel measures below are the design's at an 18px root; app zoom scales them.
export const rootScale = () =>
  typeof document === "undefined" ? 1 : (parseFloat(getComputedStyle(document.documentElement).fontSize) || 18) / 18;
