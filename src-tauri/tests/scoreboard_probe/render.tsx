// The render probe behind `tests/scoreboard_renders.rs` (WP-34).
//
// Imports the real `Scoreboard` and renders it with React's server renderer against
// synthetic views. It prints and asserts nothing, the shape of the other probes (C24).

import { renderToStaticMarkup } from "react-dom/server";
import { Scoreboard } from "../../../ui/src/components/Scoreboard";
import type { ScoreboardState } from "../../../ui/src/fleet/useScoreboard";
import type {
  CompareView, GoalView, RunRecord, ScoreCounts, ScoreMoney, ScoreSeat, ScoreSpend, ScoreboardView,
} from "../../../ui/src/fleet/types";

const zero: ScoreCounts = {
  claimed: 0, accepted: 0, receipt_only: 0, receipts_ok: 0, receipts_other: 0, reviews_met: 0,
  reviews_rework: 0, reviews_given: 0, released: 0, handoffs: 0, sent_clear: 0, sent_compact: 0,
};
const counts = (c: Partial<ScoreCounts>): ScoreCounts => ({ ...zero, ...c });

const ROW: RunRecord = {
  id: "2026-11-04T23-45-25Z", label: "parser-config", events: 303, messages: 255, tasks: 6,
  bytes: 1, transcripts: 5, reopened: 1, state: "archived",
};

const seat = (pane: string, harness: string, model: string, c: Partial<ScoreCounts>): ScoreSeat => ({
  pane, harness, model, total: counts(c),
  runs: [{ run: "2026-10-18T02-07-11Z", counts: counts(c) }],
});

// Rail order: worker-2 has more accepted work than worker-1 and still comes after it.
const worker1: ScoreSeat = {
  ...seat("worker-1", "claude-code", "sonnet", { claimed: 6, accepted: 4, receipts_ok: 5, receipts_other: 1 }),
  runs: [
    { run: "2026-10-18T02-07-11Z", counts: counts({ claimed: 6, accepted: 4 }) },
    { run: "2026-11-04T23-45-25Z", counts: zero },
  ],
};

const tokens = { total: 0, input: 2_100_000, output: 200_000, cache_read: 0, cache_write: 0, reasoning: 0 };
const money = (usd: number | null, note: string | null = null): ScoreMoney => ({ usd, note, tokens });

const SPEND: ScoreSpend[] = [
  {
    pane: "orch", harness: "claude-code", model: "opus", state: "read",
    unit: "list price at session end", priced: true, total: money(28.64), compactions: 7,
    runs: [{ run: "2026-10-18T02-07-11Z", added: money(28.64) }, { run: ROW.id, added: money(0) }],
  },
  {
    pane: "worker-1", harness: "claude-code", model: "sonnet", state: "read",
    unit: "list price at session end", priced: true, total: money(8.9), compactions: 0,
    runs: [
      { run: "2026-10-18T02-07-11Z", added: money(4.43) },
      { run: ROW.id, added: money(4.47) },
    ],
  },
  {
    pane: "worker-3", harness: "claude-code", model: "sonnet", state: "read",
    unit: "list price at session end", priced: true,
    total: money(null, "the vendor flagged this price as unknown (hasUnknownModelCost)"),
    compactions: 0, runs: [],
  },
  {
    pane: "worker-2", harness: "cursor", model: "auto", state: "gap",
    gap: { kind: "unavailable", why: "cursor writes no local spend figure" },
  },
  {
    pane: "worker-1", harness: "codex", model: "gpt-5.6-terra", state: "read",
    unit: "tokens used (vendor)", priced: false, note: "counts re-sent context on every call",
    total: { usd: null, note: null, tokens: { ...tokens, total: 8_102_193, input: 0, output: 0 } },
    compactions: 0, runs: [],
  },
  {
    pane: "worker-4", harness: "codex", model: "gpt-5.6-terra", state: "gap",
    gap: { kind: "unreadable", why: "state_5.sqlite: database is locked" },
  },
  {
    pane: "worker-5", harness: "opencode", model: "beam-free", state: "read",
    unit: "tokens", priced: false,
    total: { usd: null, note: null, tokens: { total: 0, input: 13_342, output: 23, cache_read: 13_248, cache_write: 0, reasoning: 756 } },
    compactions: 0, runs: [],
  },
];

const VIEW: ScoreboardView = {
  id: ROW.id, lineage: "2026-10-18T02-07-11Z", live: false,
  runs: [{ id: "2026-10-18T02-07-11Z" }, { id: ROW.id }],
  board: {
    runs: ["2026-10-18T02-07-11Z", ROW.id],
    seats: [
      seat("orch", "claude-code", "opus", { sent_compact: 3 }),
      worker1,
      seat("worker-2", "codex", "gpt-5.6-terra", { claimed: 5, accepted: 5 }),
    ],
  },
  spend: SPEND,
  errors: [],
};

const state = (over: Partial<ScoreboardState>): ScoreboardState => ({
  scope: "lineage", setScope: () => {}, groupBy: "composition", setGroupBy: () => {},
  compare: null, goals: null, readMs: null,
  selected: ROW.id, view: VIEW, error: null, loading: false, select: () => {}, refresh: () => {}, ...over,
});

// The live run reopened from a lineage: worker-1's 6 claimed tasks were done by the
// first run, so this run's own share is zero and the rows must show that, not 6.
const LIVE: ScoreboardView = { ...VIEW, live: true };
const liveState = (over: Partial<ScoreboardState>) =>
  state({ scope: "run", view: LIVE, readMs: 1_790_000_000_000, ...over });

// Rows in fixed order, most runs first: the first row has the fewest accepted tasks and
// the second has the best ratio, and the order must not follow either.
const COMPARE: CompareView = {
  lineages: 3, runs: 5, errors: [],
  groups: [
    { label: "orch claude-code opus + 2 claude-code sonnet", seats: 3, lineages: 2, runs: 3, tasks: 7, accepted: 2,
      rework_rounds: 2, receipt_only: 1, usd: 41.2, per_accepted: 20.6 },
    { label: "orch claude-code opus + claude-code opus", seats: 2, lineages: 1, runs: 1, tasks: 4, accepted: 4,
      rework_rounds: 0, receipt_only: 0, usd: 8, per_accepted: 2 },
    { label: "orch claude-code opus + cursor auto", seats: 2, lineages: 1, runs: 1, tasks: 3, accepted: 1,
      rework_rounds: 1, receipt_only: 2, usd: null, per_accepted: null },
  ],
};

const GOALS: GoalView = {
  id: ROW.id, errors: [],
  groups: [
    { goal: 11, title: "Hand-written config files load", tasks: 4, accepted: 3, rework_rounds: 1, receipt_only: 0,
      seats: ["worker-1", "worker-2"], tokens: { input: 1_200_000, output: 90_000 } },
    { goal: 21, title: "Errors name the file and line", tasks: 3, accepted: 1, rework_rounds: 2, receipt_only: 1,
      seats: ["worker-1", "worker-4"], tokens: null },
    { goal: null, title: null, tasks: 1, accepted: 0, rework_rounds: 0, receipt_only: 0,
      seats: ["worker-2"], tokens: { input: 10, output: 2 } },
  ],
  unattributed: [{ pane: "orch", tokens: { input: 434, output: 102_754 } }],
};

const allState = (over: Partial<ScoreboardState>) => state({ scope: "all", view: null, ...over });

const noop = () => {};
const render = (rows: RunRecord[], s: ScoreboardState, defaultOpen: string[] = []) =>
  renderToStaticMarkup(
    <Scoreboard rows={rows} state={s} onOpenHistory={noop} defaultOpen={defaultOpen} />,
  );

process.stdout.write(
  JSON.stringify({
    populated: render([ROW], state({})),
    expanded: render([ROW], state({}), ["worker-1"]),
    empty: render([], state({ selected: null, view: null })),
    errors: render([ROW], state({ view: { ...VIEW, errors: [{ run: "2026-10-30T10-00-00Z", what: "its log could not be read (unexpected end of file)" }] } })),
    loading: render([ROW], state({ view: null, loading: true })),
    live: render([ROW], liveState({})),
    live_empty: render([ROW], liveState({ view: { ...LIVE, board: { runs: [], seats: [] }, spend: [] } })),
    no_fleet: render([], liveState({ view: { ...VIEW, id: "", live: false, runs: [], board: { runs: [], seats: [] } } })),
    live_loading: render([ROW], liveState({ view: null, loading: true })),
    compare: render([ROW], allState({ compare: COMPARE })),
    compare_empty: render([ROW], allState({ compare: { ...COMPARE, groups: [] } })),
    compare_loading: render([ROW], allState({ loading: true })),
    goals: render([ROW], allState({ groupBy: "goal", goals: GOALS })),
    nothing: render([ROW], state({ view: { ...VIEW, board: { runs: [], seats: [] } } })),
  }),
);
