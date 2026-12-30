// The render probe behind `tests/overview_renders.rs` (WP-44). Real components
// and the real item derivation, data only; the markup comes from the components.

import { renderToStaticMarkup } from "react-dom/server";
import { NeedsYouStrip, SeatRows, type NeedsYouActions } from "../../../ui/src/shell/Overview";
import { askItems, mergeNeedsYou, moveRequest, paneItems, planItems, promptItems, type NeedsYouItem } from "../../../ui/src/fleet/needsYou";
import type { TaskRecord } from "../../../ui/src/fleet/board";
import type { Attention, AttentionMap, FleetEvent, MessageEvent } from "../../../ui/src/fleet/types";

const noop = () => {};
const act: NeedsYouActions = { onOpenSeat: noop, onRestart: noop, onReply: noop, onOpenTask: noop, onResolve: noop, onAskMove: noop, onReadHandover: noop };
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
  msg(6, "orch", "operator", "The parser is merged."),
  msg(7, "worker-1", "operator", "not a partner\nA second line."),
];
const ask = (n: number, question: string, options: string[]) => ({ seq: n, type: "ask-opened", n, at: n, question, order: "no breaking changes", options }) as const;
const ASKS: FleetEvent[] = [
  ask(12, "Keep the v1 API as a shim, or break it?", ["Keep the shim"]),
  ask(13, "Which licence?", []),
  ask(14, "Ship Windows?", []),
  { seq: 15, type: "ask-answered", n: 13, at: 15, answer: "MIT", accepted: false },
  { seq: 16, type: "ask-answered", n: 14, at: 16, answer: "Yes", accepted: true },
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

const items = mergeNeedsYou([KILL, LIMIT], [...askItems(ASKS), ...promptItems(MESSAGES)], paneItems(ATTENTION));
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
const MOVED: NeedsYouItem = { key: "moved:worker-2", kind: "trigger", seat: "worker-2", text: "orch moved worker-2 from codex · gpt-5 to claude-code · sonnet: limit", choices: [], link: { to: "handover", seat: "worker-2" }, raised_ms: 1 };
const reached = [{ harness: "codex", plan: null, windows: [], reached: true }];
const onCodex = { orch: { harness: "codex" }, "worker-2": { harness: "codex" } };

console.log(
  JSON.stringify(
    {
      order: items.map((i) => i.key),
      empty: renderToStaticMarkup(<NeedsYouStrip items={[]} act={act} />),
      empty_stopping: renderToStaticMarkup(<NeedsYouStrip items={[]} act={act} notice={<div className="stop-confirm" />} />),
      loading: renderToStaticMarkup(<NeedsYouStrip items={[]} act={act} loading />),
      fb_busy: renderToStaticMarkup(<NeedsYouStrip items={[LIMIT]} act={act} feedback={{ "limit:spend": { busy: "Raise to $60" } }} />),
      fb_bad: renderToStaticMarkup(<NeedsYouStrip items={[LIMIT]} act={act} feedback={{ "limit:spend": { bad: "Raise to $60 failed: the cap was already raised" } }} />),
      fb_done: renderToStaticMarkup(<NeedsYouStrip items={[]} act={act} resolved={[{ item: LIMIT, text: "Raise to $60 · recorded" }]} />),
      fb_error: renderToStaticMarkup(<NeedsYouStrip items={[LIMIT]} act={act} error="the hub refused the action" />),
      fb_error_empty: renderToStaticMarkup(<NeedsYouStrip items={[]} act={act} error="Couldn’t read what needs you: closed" />),
      stop_first: renderToStaticMarkup(
        <NeedsYouStrip items={[{ ...LIMIT, choices: [{ id: "stop", label: "Stop block 3" }, { id: "raise-60", label: "Raise to $60" }] }]} act={act} />,
      ),
      plans: PLANS.map((i) => ({ key: i.key, text: i.text, detail: i.detail, seat: i.seat })),
      plan_strip: renderToStaticMarkup(<NeedsYouStrip items={PLANS} act={act} />),
      pane_strip: renderToStaticMarkup(<NeedsYouStrip items={paneItems({ "worker-2": ATTENTION["worker-2"] })} act={act} />),
      moved_strip: renderToStaticMarkup(<NeedsYouStrip items={[MOVED]} act={act} />),
      orch_limited: renderToStaticMarkup(<NeedsYouStrip items={planItems(reached, onCodex, ["worker-2"])} act={act} />),
      move_words: [moveRequest(["worker-2"]), moveRequest(["worker-2", "worker-6"])],
      seats_moved: renderToStaticMarkup(
        <SeatRows
          seats={["worker-2"]}
          panes={{ "worker-2": { harness: "claude-code", model: "sonnet" } }}
          statuses={{ "worker-2": "live" }}
          attention={{}}
          board={[]}
          lineage="l"
          gauges={{}}
          moves={{ "worker-2": { from: "codex/gpt-5", at: new Date(2026, 11, 23, 10, 52).getTime(), count: 1 } }}
          onOpenSeat={() => {}}
          onOpenTask={() => {}}
        />,
      ),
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
