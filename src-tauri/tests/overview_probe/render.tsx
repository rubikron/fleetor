// The render probe behind `tests/overview_renders.rs` (WP-44). Real components
// and the real item derivation, data only; the markup comes from the components.

import { renderToStaticMarkup } from "react-dom/server";
import { NeedsYouStrip, SeatRows, type NeedsYouActions } from "../../../ui/src/shell/Overview";
import { mergeNeedsYou, paneItems, promptItems, type NeedsYouItem } from "../../../ui/src/fleet/needsYou";
import type { Attention, AttentionMap, MessageEvent } from "../../../ui/src/fleet/types";

const noop = () => {};
const act: NeedsYouActions = { onOpenSeat: noop, onRestart: noop, onReply: noop, onOpenTask: noop, onResolve: noop };
const at = (pane: string, rest: Omit<Attention, "pane">): Attention => ({ pane, ...rest });
const msg = (seq: number, from: string, to: string, body: string): MessageEvent => ({
  seq,
  type: "message",
  id: `m${seq}`,
  from,
  to,
  body,
  accepted: true,
});

const ATTENTION: AttentionMap = {
  "worker-1": at("worker-1", { state: "working" }),
  "worker-2": at("worker-2", { state: "rate-limited", error: "rate_limit", text: "usage limit, resets 22:30" }),
  "worker-3": at("worker-3", { state: "idle" }),
  "worker-4": at("worker-4", { state: "exited" }),
  "worker-5": at("worker-5", { state: "quiet", quiet_ms: 125_000 }),
  "worker-6": at("worker-6", { state: "errored", error: "authentication_failed", text: "Please run /login" }),
};

const MESSAGES: MessageEvent[] = [
  msg(1, "worker-1", "orch", "claimed #3"),
  msg(2, "orch", "worker-1", "go"),
  msg(3, "worker-1", "worker-3", "config.rs is mine"),
  msg(4, "worker-3", "operator", "answered already?"),
  msg(5, "operator", "worker-3", "yes"),
  msg(6, "orch", "operator", "Keep the v1 API as a shim, or break it?\nThe order says no breaking changes."),
  msg(7, "worker-1", "operator", "not a partner"),
];

const LIMIT: NeedsYouItem = {
  key: "limit:spend",
  kind: "limit",
  seat: null,
  text: "Spend reached $40.00 of $40.00",
  ask: "Block 3 stopped at its boundary.",
  choices: [
    { id: "raise-60", label: "Raise to $60", draft: "Limit raised to $60." },
    { id: "stop-block", label: "Stop block 3" },
  ],
  link: { to: "task", number: 3 },
  raised_ms: 2,
};
const KILL: NeedsYouItem = { key: "kill:7", kind: "trigger", seat: "worker-1", text: "#7 hit its kill criterion", choices: [], raised_ms: 1 };

const items = mergeNeedsYou([KILL, LIMIT], promptItems(MESSAGES), paneItems(ATTENTION));
const seats = Object.keys(ATTENTION);

console.log(
  JSON.stringify(
    {
      order: items.map((i) => i.key),
      empty: renderToStaticMarkup(<NeedsYouStrip items={[]} act={act} />),
      strip: renderToStaticMarkup(<NeedsYouStrip items={items} act={act} actions={<i>stop</i>} />),
      seats: renderToStaticMarkup(
        <SeatRows
          seats={seats}
          panes={{ "worker-2": { harness: "codex", model: "gpt-5" } }}
          statuses={{}}
          attention={ATTENTION}
          board={[]}
          git={new Map()}
          messages={MESSAGES}
          onOpenSeat={noop}
          onOpenTask={noop}
        />,
      ),
    },
    null,
    2,
  ),
);
