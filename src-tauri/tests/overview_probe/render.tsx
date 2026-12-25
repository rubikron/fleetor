// The render probe behind `tests/overview_renders.rs` (WP-44). Real components
// and the real item derivation, data only; the markup comes from the components.

import { renderToStaticMarkup } from "react-dom/server";
import { SeatRows, type NeedsYouActions } from "../../../ui/src/shell/Overview";
import { NeedsQueue, QueueView, actionsOf, queueOrder, weightOf } from "../../../ui/src/shell/NeedsQueue";
import { mergeNeedsYou, paneItems, planItems, promptItems, type NeedsYouItem } from "../../../ui/src/fleet/needsYou";
import type { TaskRecord } from "../../../ui/src/fleet/board";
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
  "worker-7": at("worker-7", { state: "permission", text: "Bash · git push" }),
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

const claim = (number: number, owner: string, files: string[]): TaskRecord => ({
  number,
  block: { kind: "task", outcome: `task ${number}`, vision: [] },
  creator: "orch",
  status: "in-progress",
  owner: { pane: owner, lineage: "l" } as TaskRecord["owner"],
  chain: [{ seq: number, type: "chain", task: number, from: owner, at: 0, run: "r", lineage: "l", entry: { entry: "taken-up", files } as never }],
});
const BOARD = [claim(3, "worker-1", ["src/parser/config.rs"]), claim(4, "worker-3", ["src/parser"]), claim(5, "worker-5", ["docs"])];
const PLANS = planItems(
  [
    { harness: "codex", plan: "ChatGPT Pro", windows: [{ label: "5 h", used_percent: 100, resets_at_ms: new Date(2026, 11, 23, 22, 30).getTime() }], reached: true },
    { harness: "claude", plan: "Claude Max", windows: [{ label: "5 h", used_percent: 82, resets_at_ms: null }], reached: false },
  ],
  { "worker-2": { harness: "codex" }, "worker-6": { harness: "codex" }, "worker-1": { harness: "claude" } },
  seats,
);

const NOW = new Date(2026, 11, 24, 15, 0).getTime();
const since = (i: NeedsYouItem) => i.raised_ms || NOW - 60_000;
const ordered = queueOrder(items, since);
const view = (extra: Partial<Parameters<typeof QueueView>[0]>) =>
  renderToStaticMarkup(
    <QueueView
      open={ordered[0]}
      place={{ at: 1, of: ordered.length }}
      queue={ordered.slice(1)}
      fresh={new Set()}
      expanded={false}
      now={NOW}
      since={since}
      actions={actionsOf(ordered[0], act)}
      onAction={noop}
      onDismiss={noop}
      onNext={noop}
      onPrev={noop}
      onPick={noop}
      onMore={noop}
      {...extra}
    />,
  );

console.log(
  JSON.stringify(
    {
      order: items.map((i) => i.key),
      empty: renderToStaticMarkup(<NeedsQueue items={[]} act={act} attention={{}} now={NOW} />),
      empty_stopping: renderToStaticMarkup(<NeedsQueue items={[]} act={act} attention={{}} now={NOW} notice={<div className="stop-confirm" />} />),
      queue_order: queueOrder(items, since).map((i) => i.key),
      weights: items.map((i) => [i.key, weightOf(i)]),
      actions: Object.fromEntries(items.map((i) => [i.key, actionsOf(i, act).map((a) => a.label)])),
      queue: renderToStaticMarkup(<NeedsQueue items={items} act={act} attention={ATTENTION} now={NOW} />),
      arrived: view({ fresh: new Set(["pane:worker-7"]) }),
      acted: view({ result: { text: "Raise to $60 · Spend reached $40.00 of $40.00", undo: noop } }),
      cleared: view({ cleared: "worker-2 is working now. Nothing to do." }),
      plans: PLANS.map((i) => ({ key: i.key, text: i.text, detail: i.detail, seat: i.seat })),
      plan_strip: renderToStaticMarkup(<NeedsQueue items={PLANS} act={act} attention={{}} now={NOW} />),
      overlap_seats: renderToStaticMarkup(
        <SeatRows
          seats={seats}
          panes={{}}
          statuses={{}}
          attention={{}}
          board={BOARD}
          lineage="l"
          git={new Map()}
          messages={[]}
          onOpenSeat={noop}
          onOpenTask={noop}
        />,
      ),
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
      seats_suspended: renderToStaticMarkup(
        <SeatRows
          seats={["worker-1", "worker-3"]}
          panes={{}}
          statuses={{}}
          attention={{}}
          board={[]}
          suspensions={{ "worker-3": { by: "orch", reason: "its block closed", at: new Date(2026, 11, 24, 14, 2).getTime() } }}
          onOpenSeat={noop}
          onOpenTask={noop}
        />,
      ),
    },
    null,
    2,
  ),
);
