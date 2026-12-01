// The render probe behind `tests/scoreboard_renders.rs` (WP-34, WP-38).
//
// Imports the real `Scoreboard` and renders it with React's server renderer against
// synthetic views. It prints and asserts nothing, the shape of the other probes (C24).

import { renderToStaticMarkup } from "react-dom/server";
import { Scoreboard } from "../../../ui/src/components/Scoreboard";
import type { ScoreboardState } from "../../../ui/src/fleet/useScoreboard";
import type {
  SetupCost, SetupDetail, SetupMeasure, SetupRow, SetupTaskLine, SetupsView,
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
  confirmed: number, rework: number | null, gap: number | null,
  extra: { touched?: number; total?: number; cost?: SetupCost; min?: number | null } = {},
): SetupRow => ({
  role, harness, model, n, enough: n >= 5,
  confirmed: measure(confirmed, n),
  rework: rework === null ? null : measure(rework, n),
  check_gap: gap === null ? null : measure(gap, n),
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
  row("orch", "claude", "claude-opus-4-7", 3, 2, null, null, { touched: 2, total: 2, min: null }),
  row("worker", "claude", "claude-sonnet-4-6", 9, 7, 3, 1, { touched: 4, total: 4, cost: { state: "priced", usd: 0.31 }, min: 11 }),
  row("worker", "opencode", "beam-free", 7, 4, 2, 0, { touched: 5, total: 5, cost: { state: "tokens-only" }, min: 65 }),
  row("worker", "codex", "gpt-5.6-terra", 5, 4, 1, 1, { touched: 2, total: 2, cost: { state: "not-comparable" }, min: 9 }),
  row("worker", "cursor", "auto", 3, 2, 1, 0, { touched: 1, total: 1, min: 14 }),
];

// Small rows that would come first under every sort if the divider did not hold.
const SORTY = [
  row("orch", "claude", "orch-small", 3, 3, null, null, { touched: 0, total: 0, cost: { state: "priced", usd: 0.01 }, min: null }),
  row("worker", "claude", "mid-a", 8, 4, 2, 2, { touched: 4, total: 8, cost: { state: "priced", usd: 0.5 }, min: 30 }),
  row("worker", "opencode", "low-b", 6, 5, 1, 1, { touched: 1, total: 1, cost: { state: "priced", usd: 0.2 }, min: 10 }),
  row("worker", "codex", "none-c", 5, 3, 3, 3, { touched: 5, total: 20, cost: { state: "tokens-only" }, min: null }),
  row("worker", "cursor", "tiny-d", 3, 3, 0, 0, { touched: 0, total: 0, cost: { state: "priced", usd: 0.01 }, min: 1 }),
];
const KEYS: SortKey[] = ["confirmed", "rework", "check_gap", "interventions", "cost", "median"];
const OVERLAP = { setups: 3, lo: 45, hi: 84 };

const APART = [
  row("worker", "claude", "claude-sonnet-4-6", 9, 9, 0, 0),
  row("worker", "opencode", "beam-free", 7, 0, 2, 0),
  row("worker", "cursor", "auto", 3, 2, 1, 0),
];

const EARLY = [
  row("worker", "claude", "claude-sonnet-4-6", 4, 3, 1, 0),
  row("worker", "opencode", "beam-free", 4, 2, 2, 0),
  row("worker", "cursor", "auto", 3, 2, 1, 0),
];

const state = (setups: SetupsView | null, over: Partial<ScoreboardState> = {}): ScoreboardState => ({
  setups, error: null, loading: false, filter: { repo: null, days: null }, setFilter: () => {}, ...over,
});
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
  reviewer: { gave: 6, met: 5, contradicted: 1, first: { task: 9, how: "reopened" } },
  guardrail: {
    state: "read", blocks: 2, tasks: 9,
    latest: { task: 5, what: "write outside worktree refused", at_ms: new Date(2026, 11, 1, 14, 2).getTime() },
  },
  head_to_head: [{
    task: 12, title: "lexer keeps line numbers", this: "sonnet", other: "opus",
    this_what: "met first review", other_what: "needed 1 rework",
  }],
};
const OPEN = "worker-claude-claude-sonnet-4-6";
const drill = (detail: SetupDetail) =>
  renderToStaticMarkup(
    <Scoreboard state={state(view(ROWS, OVERLAP))} initialOpen={OPEN} initialDetail={detail} onOpenTask={() => {}} />,
  );
const drills = {
  full: drill(DETAIL),
  noPair: drill({ ...DETAIL, head_to_head: [], guardrail: { state: "not-available" } }),
  zero: drill({ ...DETAIL, guardrail: { state: "read", blocks: 0, tasks: 9, latest: null } }),
  reached: drill({ ...DETAIL, context: { ...DETAIL.context, survival: { state: "reached", k: 5, n: 7 } } }),
  noVerdicts: drill({ ...DETAIL, reviewer: { gave: 0, met: 0, contradicted: 0, first: null } }),
  loading: renderToStaticMarkup(
    <Scoreboard state={state(view(ROWS, OVERLAP))} initialOpen={OPEN} />,
  ),
};

const sorts: Record<string, string> = {};
for (const key of KEYS)
  for (const dir of ["asc", "desc"] as const)
    sorts[`${key}:${dir}`] = render(state(view(SORTY, null)), { key, dir });

process.stdout.write(
  JSON.stringify({
    populated: render(state(view(ROWS, OVERLAP))),
    sorts,
    drills,
    unsorted: render(state(view(SORTY, null))),
    filtered: render(state(view(ROWS, OVERLAP), { filter: { repo: "harness-test", days: 7 } })),
    filteredEmpty: render(state(view([], null), { filter: { repo: "harness-test", days: 7 } })),
    apart: render(state(view(APART, null))),
    early: render(state(view(EARLY, null))),
    unrecorded: render(state(view([row("worker", null, null, 6, 3, 1, 0)], null))),
    empty: render(state(view([], null))),
    loading: render(state(null, { loading: true })),
    errors: render(state({
      ...view(ROWS, OVERLAP),
      errors: [{ run: "2026-10-30T10-00-00Z", what: "its log could not be read (unexpected end of file)" }],
    })),
  }),
);
