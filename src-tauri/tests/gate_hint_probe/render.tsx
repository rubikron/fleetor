// The render probe behind `tests/gate_hint_renders.rs` (WP-38 ticket 05).
// Renders the real `SeatRow` and `Scoreboard` against synthetic setups; asserts nothing.

import { renderToStaticMarkup } from "react-dom/server";
import { SeatRow } from "../../../ui/src/components/StartGate";
import { Scoreboard } from "../../../ui/src/components/Scoreboard";
import type { ScoreboardState } from "../../../ui/src/fleet/useScoreboard";
import type {
  GateState, HarnessOffer, SetupCost, SetupMeasure, SetupRow, SetupsView,
} from "../../../ui/src/fleet/types";

const wilson = (k: number, n: number) => {
  const z2 = 1.96 * 1.96;
  const p = k / n;
  const d = 1 + z2 / n;
  const c = (p + z2 / (2 * n)) / d;
  const h = (1.96 * Math.sqrt((p * (1 - p)) / n + z2 / (4 * n * n))) / d;
  return { pct: p * 100, lo: Math.max(0, (c - h) * 100), hi: Math.min(100, (c + h) * 100) };
};
const measure = (k: number, n: number): SetupMeasure => ({ k, n, interval: n >= 5 ? wilson(k, n) : null });
const row = (
  role: "orch" | "worker", harness: string, model: string, n: number, k: number, runs: number, cost: SetupCost,
): SetupRow => ({
  role, harness, model, n, runs, enough: n >= 5,
  confirmed: measure(k, n),
  rework: role === "orch" ? null : measure(0, n),
  check_gap: role === "orch" ? null : measure(0, n),
  interventions: { total: 0, per_task: 0, k: 0, n },
  cost, median_ms: null,
});

const VIEW: SetupsView = {
  rows: [
    row("orch", "claude", "claude-opus-4-7", 3, 2, 2, { state: "not-available" }),
    row("orch", "claude", "claude-opus-5", 6, 4, 2, { state: "priced", usd: 1.5 }),
    row("worker", "claude", "claude-sonnet-4-6", 9, 7, 4, { state: "priced", usd: 0.31 }),
    row("worker", "opencode", "beam-free", 7, 4, 4, { state: "tokens-only" }),
    row("worker", "codex", "gpt-5.6-terra", 5, 4, 3, { state: "not-comparable" }),
    row("worker", "claude", "claude-haiku-4-5", 5, 3, 2, { state: "not-available" }),
    row("worker", "cursor", "auto", 3, 2, 2, { state: "not-available" }),
  ],
  repos: ["dubhacks26"], tasks: 29, overlap: { setups: 3, lo: 45, hi: 84 }, lineages: 3, errors: [],
};

const HARNESS = (name: string): HarnessOffer => ({
  name, invoked: name, status: "logged-in", account: "login", reason: null, caveat: null,
  guidance: null, version: "1", provider: null, models: [], readings_agree: true,
  orchestrator: true, resolved: null,
});
const GATE: GateState = {
  harnesses: ["claude", "opencode", "codex", "cursor"].map(HARNESS),
  seats: { orch: { harness: "claude", model: null }, workers: [] },
  verdict: { refusals: [], cost: [], fallbacks: [], plan_seats: null },
  harnesses_with_a_login: ["claude"],
};

const noop = () => {};
const seat = (
  harness: string, model: string | null, setups: SetupsView | null, role: "orch" | "worker" = "worker",
) =>
  renderToStaticMarkup(
    <ul>
      <SeatRow
        label="worker 1" gate={GATE} seat={{ harness, model }} sentinel="default (your login)"
        onHarness={noop} onModel={noop} setups={setups} onScoreboard={noop} role={role}
      />
    </ul>,
  );

const board = (focus: ScoreboardState["focus"]) =>
  renderToStaticMarkup(
    <Scoreboard
      state={{
        setups: VIEW, error: null, loading: false, filter: { repo: null, days: null },
        setFilter: noop, focus, setFocus: noop,
      }}
    />,
  );

process.stdout.write(
  JSON.stringify({
    enough: seat("claude", "claude-sonnet-4-6", VIEW),
    tokens_only: seat("opencode", "beam-free", VIEW),
    not_comparable: seat("codex", "gpt-5.6-terra", VIEW),
    not_available: seat("claude", "claude-haiku-4-5", VIEW),
    few: seat("cursor", "auto", VIEW),
    none: seat("codex", "gpt-9", VIEW),
    orch_few: seat("claude", "claude-opus-4-7", VIEW, "orch"),
    orch_enough: seat("claude", "claude-opus-5", VIEW, "orch"),
    sentinel: seat("claude", null, VIEW),
    not_loaded: seat("claude", "claude-sonnet-4-6", null),
    same_data_other_model: seat("claude", "claude-haiku-4-5", VIEW),
    same_data_other_harness: seat("codex", "claude-sonnet-4-6", VIEW),
    focused_scoreboard: board({ role: "worker", harness: "claude", model: "claude-sonnet-4-6" }),
    unfocused_scoreboard: board(null),
  }),
);
