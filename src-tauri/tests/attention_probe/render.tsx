// The render probe behind `tests/attention_renders.rs` (WP-35). It renders the
// real PaneHead, HomeCards and Sidebar with data only and prints the markup as
// JSON; every string the Rust test asserts on has to come out of the components.

import { renderToStaticMarkup } from "react-dom/server";
import { PaneHead } from "../../../ui/src/components/PaneHead";
import { HomeCards } from "../../../ui/src/components/MissionControl";
import { Sidebar } from "../../../ui/src/components/Sidebar";
import type { Attention, AttentionMap, PaneStatus } from "../../../ui/src/fleet/types";

const head = (status: PaneStatus, attention?: Attention) =>
  renderToStaticMarkup(<PaneHead label="worker-2" status={status} attention={attention} />);

const at = (pane: string, rest: Omit<Attention, "pane">): Attention => ({ pane, ...rest });

const MAP: AttentionMap = {
  orch: at("orch", { state: "quiet", quiet_ms: 125_000 }),
  "worker-1": at("worker-1", { state: "working" }),
  "worker-2": at("worker-2", { state: "quiet", quiet_ms: 240_000 }),
  "worker-3": at("worker-3", { state: "rate-limited", error: "rate_limit", text: "limit reached" }),
  "worker-4": at("worker-4", {
    state: "errored",
    error: "authentication_failed",
    text: "OAuth token revoked · Please run /login",
  }),
};

const cards = (attention: AttentionMap, failed = false, status: PaneStatus = "live") =>
  renderToStaticMarkup(
    <HomeCards
      statuses={{ orch: status, "worker-1": status, "worker-2": status, "worker-3": status, "worker-4": status }}
      panes={{}}
      gauges={{}}
      attention={attention}
      attentionFailed={failed}
      chain={[]}
      taskStore={null}
      selected="orch"
      unreadPanes={new Set()}
      onOpen={() => {}}
      now={0}
    />,
  );

const LIVE = [{ id: "r1", label: "Now", events: 0, messages: 0, tasks: 0, bytes: 0, transcripts: 0, reopened: 0, state: "running" as const }];

const rail = (attention: AttentionMap) =>
  renderToStaticMarkup(
    <Sidebar
      view="fleet"
      onSelect={() => {}}
      messageCount={0}
      attention={attention}
      collapsed={false}
      onToggleCollapse={() => {}}
      runs={LIVE}
      onOpenRun={() => {}}
    />,
  );

const EXITED: AttentionMap = {
  "worker-5": at("worker-5", { state: "exited" }),
  ...MAP,
};

const orchCard = (a: Omit<Attention, "pane">) =>
  renderToStaticMarkup(
    <HomeCards
      statuses={{ orch: "live" }}
      panes={{}}
      gauges={{}}
      attention={{ orch: at("orch", a) }}
      attentionFailed={false}
      chain={[]}
      taskStore={null}
      selected="orch"
      unreadPanes={new Set()}
      onOpen={() => {}}
      now={0}
    />,
  );

process.stdout.write(
  JSON.stringify(
    {
      head_working: head("live", at("worker-2", { state: "working" })),
      head_idle: head("live", at("worker-2", { state: "idle" })),
      card_orch_idle: orchCard({ state: "idle" }),
      cards_idle: cards({ "worker-2": at("worker-2", { state: "idle" }) }),
      head_quiet: head("live", at("worker-2", { state: "quiet", quiet_ms: 240_000 })),
      head_rate_limited: head("live", at("worker-2", { state: "rate-limited", error: "e", text: "t" })),
      head_errored: head("live", at("worker-2", { state: "errored", error: "e", text: "t" })),
      head_exited: head("dead", at("worker-2", { state: "exited" })),
      head_none_live: head("live"),
      head_none_idle: head("idle"),
      cards_all: cards(MAP),
      cards_exited: cards({ "worker-4": at("worker-4", { state: "exited" }) }, false, "dead"),
      card_orch_working: orchCard({ state: "working" }),
      card_orch_exited: orchCard({ state: "exited" }),
      card_orch_errored: orchCard({ state: "errored", error: "authentication_failed", text: "OAuth" }),
      cards_none: cards({}),
      cards_failed: cards({}, true),
      rail_all: rail(MAP),
      rail_exited: rail(EXITED),
      rail_quiet_only: rail({ "worker-1": MAP["worker-1"]!, "worker-2": MAP["worker-2"]! }),
    },
    null,
    2,
  ),
);
