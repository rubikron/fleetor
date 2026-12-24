import type { DeletePlan, RunCard, RunCounts, RunRecord } from "../fleet/types";

export const CARD: RunCard = {
  id: "2026-12-21T16-26-00Z",
  label: "parser-config — trailing commas",
  goal: "Hand-written config files load without errors",
  target: "/Users/me/code/parser-config",
  started_ms: Date.parse("2026-12-21T16:26:00Z"),
  ended_ms: Date.parse("2026-12-21T18:40:00Z"),
  reopened: 1,
  handoff:
    "Trailing commas and error locations are merged into integration. #14 (nested arrays) is still failing on worker-3's branch, and #16 has no owner yet. I'd start the next round there.",
  counts: { done: 4, open: 2, dropped: 1, receipts_passed: 3 },
  open_tasks: [
    { number: 14, outcome: "The parser accepts trailing commas in nested arrays", status: "in progress", owner: "worker-3", last_receipt: "exit 1" },
    { number: 16, outcome: "Comments are allowed after values", status: "planned", owner: null },
  ],
  seats: [
    { pane: "orch", harness: "claude-code", model: "opus" },
    { pane: "worker-1", harness: "codex" },
    { pane: "worker-2", harness: "opencode" },
    { pane: "worker-3", harness: "claude-code", model: "sonnet" },
  ],
  findings: ["Run `cargo test -p parser` before `fleet done`."],
  sittings: [
    {
      id: "2026-12-20T09-02-00Z",
      started_ms: Date.parse("2026-12-20T09:02:00Z"),
      ended_ms: Date.parse("2026-12-20T10:21:00Z"),
      seats: ["orch", "worker-1", "worker-2", "worker-3"],
      accepted: ["Trailing commas at the top level", "Error lines name the column"],
      left_open: ["The parser accepts trailing commas in nested arrays", "Comments are allowed after values"],
      landed: 4,
    },
    {
      id: "2026-12-21T16-26-00Z",
      started_ms: Date.parse("2026-12-21T16:26:00Z"),
      ended_ms: Date.parse("2026-12-21T18:40:00Z"),
      seats: ["orch", "worker-1", "worker-2", "worker-3"],
      accepted: ["Empty files load as an empty config", "Duplicate keys are reported"],
      left_open: ["The parser accepts trailing commas in nested arrays", "Comments are allowed after values"],
    },
  ],
};

const row = (over: Partial<RunRecord>): RunRecord => ({
  id: "x",
  label: "",
  events: 40,
  messages: 12,
  tasks: 3,
  bytes: 1,
  transcripts: 5,
  reopened: 0,
  state: "archived",
  ...over,
});

export const RUNS: RunRecord[] = [
  row({ id: CARD.id, label: CARD.label, reopened: 1, ended_ms: CARD.ended_ms ?? undefined }),
  row({
    id: "2026-12-18T09-12-00Z",
    label: "Fuzz target runs nightly in CI",
    reopened: 2,
    ended_ms: Date.parse("2026-12-18T10:04:00Z"),
    landed: { into: "main", before: "4d1e07a", after: "b81c3e9", commits: 3, at_ms: Date.parse("2026-12-18T10:10:00Z") },
  }),
  row({
    id: "2026-09-10T10-00-00Z",
    label: "Release 3.3.0 smoke run",
    ended_ms: Date.parse("2026-09-10T10:40:00Z"),
    cannot_reopen: "made before fleets had their own copy of the repo (D-447)",
  }),
];

export const PLAN: DeletePlan = {
  sittings: 3,
  worktrees: 4,
  branches: 4,
  repo: "~/.fleetor/projects/billing-api-3f1c/repo",
  kept: [
    { name: "fleet/billing-api-3f1c/2026-12-18T09-12-00Z/worker-2", why: "3 commits not in your branches" },
    { name: "fleet/billing-api-3f1c/2026-12-18T09-12-00Z/integration", why: "5 commits not in your branches" },
  ],
};

export const COUNTS: Record<string, RunCounts> = {
  "2026-12-18T09-12-00Z": { done: 3, open: 1, dropped: 0, receipts_passed: 3 },
  "2026-09-10T10-00-00Z": { done: 2, open: 0, dropped: 0, receipts_passed: 2 },
};
