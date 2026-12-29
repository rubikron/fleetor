// The render probe behind `tests/scoreboard_renders.rs` (WP-34, WP-38).
//
// Imports the real `Scoreboard` and renders it with React's server renderer against
// synthetic views. It prints and asserts nothing, the shape of the other probes (C24).

import { renderToStaticMarkup } from "react-dom/server";
import { Scoreboard } from "../../../ui/src/components/Scoreboard";
import type { ScoreboardState } from "../../../ui/src/fleet/useScoreboard";
import type {
  SetupCost, SetupDetail, SetupMeasure, SetupRow, SetupTaskLine, SetupsView, TeamRow, TeamsView,
} from "../../../ui/src/fleet/types";
import type { Sort, SortKey } from "../../../ui/src/fleet/scoreboardSort";

const wilson = (k: number, n: number) => {
  const z2 = 1.96 * 1.96;
  const p = k / n;
  const d = 1 + z2 / n;
  const c = (p + z2 / (2 * n)) / d;
  const h = (1.96 * Math.sqrt((p * (1 - p)) / n + z2 / (4 * n * n))) / d;
  return { pct: p * 100, lo: Math.max(0, (c - h) * 100), hi: Math.min(100, (c + h) * 100) };
};
const measure = (k: number, n: number): SetupMeasure => ({
  k, n, interval: n >= 5 ? wilson(k, n) : null,
});
const NA: SetupCost = { state: "not-available" };
const row = (
  role: "orch" | "worker", harness: string | null, model: string | null, n: number,
  confirmed: number, rework: number | null,
  extra: { touched?: number; total?: number; cost?: SetupCost; min?: number | null } = {},
): SetupRow => ({
  role, harness, model, n, enough: n >= 5,
  confirmed: measure(confirmed, n),
  rework: rework === null ? null : measure(rework, n),
  interventions: { total: extra.total ?? 0, per_task: (extra.total ?? 0) / n, k: extra.touched ?? 0, n },
  cost: extra.cost ?? NA,
  median_ms: extra.min == null ? null : extra.min * 60_000,
});

const view = (rows: SetupRow[], overlap: SetupsView["overlap"]): SetupsView => ({
  rows,
  repos: ["dubhacks26", "harness-test"],
  tasks: rows.filter((r) => r.role === "worker").reduce((a, r) => a + r.n, 0),
  overlap, lineages: 3, errors: [],
});

const ROWS = [
  row("orch", "claude", "claude-opus-4-7", 3, 2, null, { touched: 2, total: 2, min: null }),
  row("worker", "claude", "claude-sonnet-4-6", 9, 7, 3, { touched: 4, total: 4, cost: { state: "priced", usd: 0.31 }, min: 11 }),
  row("worker", "opencode", "beam-free", 7, 4, 2, { touched: 5, total: 5, cost: { state: "tokens-only" }, min: 65 }),
  row("worker", "codex", "gpt-5.6-terra", 5, 4, 1, { touched: 2, total: 2, cost: { state: "not-comparable" }, min: 9 }),
  row("worker", "opencode", "auto", 3, 2, 1, { touched: 1, total: 1, min: 14 }),
];

// Small rows that would come first under every sort if the divider did not hold.
const SORTY = [
  row("orch", "claude", "orch-small", 3, 3, null, { touched: 0, total: 0, cost: { state: "priced", usd: 0.01 }, min: null }),
  row("worker", "claude", "mid-a", 8, 4, 2, { touched: 4, total: 8, cost: { state: "priced", usd: 0.5 }, min: 30 }),
  row("worker", "opencode", "low-b", 6, 5, 1, { touched: 1, total: 1, cost: { state: "priced", usd: 0.2 }, min: 10 }),
  row("worker", "codex", "none-c", 5, 3, 3, { touched: 5, total: 20, cost: { state: "tokens-only" }, min: null }),
  row("worker", "opencode", "tiny-d", 3, 3, 0, { touched: 0, total: 0, cost: { state: "priced", usd: 0.01 }, min: 1 }),
];
const KEYS: SortKey[] = ["confirmed", "rework", "interventions", "cost", "median"];
const OVERLAP = { setups: 3, lo: 45, hi: 84 };

const APART = [
  row("worker", "claude", "claude-sonnet-4-6", 9, 9, 0),
  row("worker", "opencode", "beam-free", 7, 0, 2),
  row("worker", "opencode", "auto", 3, 2, 1),
];

const EARLY = [
  row("worker", "claude", "claude-sonnet-4-6", 4, 3, 1),
  row("worker", "opencode", "beam-free", 4, 2, 2),
  row("worker", "opencode", "auto", 3, 2, 1),
];

const team = (
  name: string, runs: number, n: number, confirmed: number, rework: number,
  cost: SetupCost = NA, touched = 0, total = 0,
): TeamRow => ({
  name, seats: 5, runs, n, enough: n >= 5,
  confirmed: measure(confirmed, n), rework: measure(rework, n),
  interventions: { total, per_task: total / n, k: touched, n },
  cost,
});
const teamsView = (rows: TeamRow[]): TeamsView => ({
  rows, tasks: rows.reduce((a, r) => a + r.n, 0), repos: ["dubhacks26", "harness-test"], lineages: 3, errors: [],
});
const TEAMS = [
  team("opus orch + 4\u00d7 sonnet", 4, 22, 17, 5, { state: "priced", usd: 0.31 }, 9, 9),
  team("opus orch + 4\u00d7 beam-free", 2, 11, 7, 4, { state: "tokens-only" }, 6, 5),
  team("opus orch + 2\u00d7 sonnet + 2\u00d7 codex", 1, 4, 3, 1, { state: "not-comparable" }, 2, 2),
];
const TEAMS_APART = [
  team("high-a", 3, 22, 21, 1),
  team("low-b", 2, 11, 2, 4),
  team("tiny-c", 1, 4, 3, 1),
];
const TEAMS_GAP = [
  team("high-a", 3, 22, 21, 1, { state: "priced", usd: 0.9 }),
  team("low-b", 2, 11, 2, 4, { state: "priced", usd: 0.2 }),
  team("high-c", 1, 22, 20, 2, { state: "priced", usd: 0.5 }),
];
const TEAMS_EARLY = [team("early-a", 1, 4, 3, 1), team("early-b", 1, 3, 2, 1)];
const TEAM_KEYS: SortKey[] = ["confirmed", "rework", "interventions", "cost"];

const state = (setups: SetupsView | null, over: Partial<ScoreboardState> = {}): ScoreboardState => ({
  setups, error: null, loading: false, filter: { repo: null, days: null }, setFilter: () => {}, ...over,
});
const teamsState = (rows: TeamRow[] | null, over: Partial<ScoreboardState> = {}) =>
  state(view(ROWS, OVERLAP), { tab: "teams", teams: rows && teamsView(rows), ...over });
const render = (s: ScoreboardState, initialSort: Sort | null = null) =>
  renderToStaticMarkup(<Scoreboard state={s} initialSort={initialSort} />);

const line = (task: number, title: string, outcome: SetupTaskLine["outcome"], open = false): SetupTaskLine => ({
  task, title, outcome, run: "r1", open_in_app: open,
});
const DETAIL: SetupDetail = {
  n: 9,
  tasks: [
    line(14, "parser reports unknown keys", "confirmed-after-rework", true),
    line(12, "lexer keeps line numbers", "confirmed"),
    line(6, "trailing commas parse", "needed-rework"),
    line(4, "config keys are lowercase", "dropped"),
    line(3, "cli prints the version", "confirmed"),
    line(2, "an old open task", "open"),
  ],
  context: {
    tasks: 9, messages: 14, messages_per_task: 14 / 9, clears_compacts: 1,
    clears_compacts_per_task: 1 / 9, survival: { state: "collecting" },
  },
  guardrail: {
    state: "read", blocks: 2, tasks: 9,
    latest: { task: 5, what: "write outside worktree refused", at_ms: new Date(2026, 11, 1, 14, 2).getTime() },
  },
  availability: { state: "read", rate_limited_ms: 12 * 60_000, errored_ms: 0, exited: 1, runs: 4, share: 0.04 },
  head_to_head: [{
    task: 12, title: "lexer keeps line numbers", this: "sonnet", other: "opus",
    this_what: "accepted", other_what: "needed 1 rework",
  }],
};
const RUN: ScoreboardState["run"] = [
  { pane: "orch", harness: "claude-code", model: null, tokens: { input: 1_000, cached: 998_000, output: 940 }, unread: null },
  { pane: "worker-1", harness: "codex", model: "gpt-5.6-terra", tokens: { input: 40, cached: 0, output: 5 }, unread: null },
  { pane: "worker-2", harness: "opencode", model: null, tokens: { input: 0, cached: 0, output: 0 }, unread: "ses_a: permission denied" },
];
const OPEN = "worker-claude-claude-sonnet-4-6";
const drill = (detail: SetupDetail) =>
  renderToStaticMarkup(
    <Scoreboard state={state(view(ROWS, OVERLAP))} initialOpen={OPEN} initialDetail={detail} onOpenTask={() => {}} />,
  );
const drills = {
  full: drill(DETAIL),
  noPair: drill({ ...DETAIL, head_to_head: [], guardrail: { state: "not-available" } }),
  collectingAvailability: drill({ ...DETAIL, availability: { state: "collecting" } }),
  smallAvailability: drill({
    ...DETAIL,
    availability: { state: "read", rate_limited_ms: 20_000, errored_ms: 65 * 60_000, exited: 0, runs: 1, share: 0.004 },
  }),
  noSeatTime: drill({
    ...DETAIL,
    availability: { state: "read", rate_limited_ms: 0, errored_ms: 0, exited: 0, runs: 1, share: null },
  }),
  zero: drill({ ...DETAIL, guardrail: { state: "read", blocks: 0, tasks: 9, latest: null } }),
  reached: drill({ ...DETAIL, context: { ...DETAIL.context, survival: { state: "reached", k: 5, n: 7 } } }),
  loading: renderToStaticMarkup(
    <Scoreboard state={state(view(ROWS, OVERLAP))} initialOpen={OPEN} />,
  ),
};

const sorts: Record<string, string> = {};
for (const key of KEYS)
  for (const dir of ["asc", "desc"] as const)
    sorts[`${key}:${dir}`] = render(state(view(SORTY, null)), { key, dir });

const teamSorts: Record<string, string> = {};
for (const key of TEAM_KEYS)
  for (const dir of ["asc", "desc"] as const)
    teamSorts[`${key}:${dir}`] = render(teamsState(TEAMS_GAP), { key, dir });

const teams = {
  populated: render(teamsState(TEAMS)),
  apart: render(teamsState(TEAMS_APART)),
  gap: render(teamsState(TEAMS_GAP)),
  early: render(teamsState(TEAMS_EARLY)),
  empty: render(teamsState([])),
  filteredEmpty: render(teamsState([], { filter: { repo: "harness-test", days: 7 } })),
  loading: render(teamsState(null, { loading: true })),
  focused: render(teamsState(TEAMS, { focus: { role: "worker", harness: "claude", model: "claude-sonnet-4-6" }, setFocus: () => {} })),
  setupsFocused: render(state(view(ROWS, OVERLAP), { focus: { role: "worker", harness: "claude", model: "claude-sonnet-4-6" }, setFocus: () => {} })),
  sorts: teamSorts,
};

process.stdout.write(
  JSON.stringify({
    teams,
    populated: render(state(view(ROWS, OVERLAP))),
    sorts,
    drills,
    tokens: render(state(view(ROWS, OVERLAP), { run: RUN })),
    noFleet: render(state(view(ROWS, OVERLAP), { run: null })),
    unsorted: render(state(view(SORTY, null))),
    filtered: render(state(view(ROWS, OVERLAP), { filter: { repo: "harness-test", days: 7 } })),
    filteredEmpty: render(state(view([], null), { filter: { repo: "harness-test", days: 7 } })),
    apart: render(state(view(APART, null))),
    early: render(state(view(EARLY, null))),
    unrecorded: render(state(view([row("worker", null, null, 6, 3, 1)], null))),
    empty: render(state(view([], null))),
    loading: render(state(null, { loading: true })),
    errors: render(state({
      ...view(ROWS, OVERLAP),
      errors: [{ run: "2026-10-30T10-00-00Z", what: "its log could not be read (unexpected end of file)" }],
    })),
  }),
);
