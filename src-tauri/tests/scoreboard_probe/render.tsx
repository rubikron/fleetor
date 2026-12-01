// The render probe behind `tests/scoreboard_renders.rs` (WP-34, WP-38).
//
// Imports the real `Scoreboard` and renders it with React's server renderer against
// synthetic views. It prints and asserts nothing, the shape of the other probes (C24).

import { renderToStaticMarkup } from "react-dom/server";
import { Scoreboard } from "../../../ui/src/components/Scoreboard";
import type { ScoreboardState } from "../../../ui/src/fleet/useScoreboard";
import type { SetupMeasure, SetupRow, SetupsView } from "../../../ui/src/fleet/types";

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
const row = (
  role: "orch" | "worker", harness: string | null, model: string | null, n: number,
  confirmed: number, rework: number | null, gap: number | null,
): SetupRow => ({
  role, harness, model, n, enough: n >= 5,
  confirmed: measure(confirmed, n),
  rework: rework === null ? null : measure(rework, n),
  check_gap: gap === null ? null : measure(gap, n),
});

const view = (rows: SetupRow[], overlap: SetupsView["overlap"]): SetupsView => ({
  rows,
  tasks: rows.filter((r) => r.role === "worker").reduce((a, r) => a + r.n, 0),
  overlap, lineages: 3, errors: [],
});

const ROWS = [
  row("orch", "claude", "claude-opus-4-7", 3, 2, null, null),
  row("worker", "claude", "claude-sonnet-4-6", 9, 7, 3, 1),
  row("worker", "opencode", "beam-free", 7, 4, 2, 0),
  row("worker", "codex", "gpt-5.6-terra", 5, 4, 1, 1),
  row("worker", "cursor", "auto", 3, 2, 1, 0),
];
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
  setups, error: null, loading: false, ...over,
});
const render = (s: ScoreboardState) => renderToStaticMarkup(<Scoreboard state={s} />);

process.stdout.write(
  JSON.stringify({
    populated: render(state(view(ROWS, OVERLAP))),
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
