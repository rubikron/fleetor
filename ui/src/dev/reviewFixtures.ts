import type { LandingTrace, Review } from "../fleet/review";

export const withOrder: Review = {
  run: "2026-12-22T20-56-00Z",
  order: {
    purpose: "Config files stop failing on hand-written JSON.",
    end_state: "A config with trailing commas, comments or duplicate keys either loads, or fails with a file and line.",
    check: "cargo test -p parser && ./scripts/config-smoke.sh",
    shelved: false,
    predicted: "Three parser changes, no API change. Only error.rs is shared.",
    blocks: ["Trailing commas and comments parse", "Errors name the file and line", "Duplicate keys are reported"],
    amendments: ["YAML support dropped", "duplicate keys moved to worker-4"],
  },
  rows: [
    { id: "check", label: "The order's own check", tasks: [], receipts: [], missing: "No receipt ran this exact command and passed.", outcome: "not-run", process: [], lucky: false },
    { id: "B1", label: "Trailing commas and comments parse", tasks: [14, 16], receipts: [{ task: 16, check: "cargo test -p parser", status: "exit 0", commit: "1d6e9a0f" }], missing: null, outcome: "passed", process: [], lucky: false },
    { id: "B2", label: "Errors name the file and line", tasks: [15], receipts: [{ task: 15, check: "cargo test -p parser error", status: "exit 0", commit: "c3a91b2e" }], missing: null, outcome: "passed", process: ["1 rework round", "src/parser/error.rs also changed by another seat"], lucky: true },
    { id: "B3", label: "Duplicate keys are reported", tasks: [17], receipts: [], missing: "#17 was still in progress with no receipt.", outcome: "gap", process: ["never closed", "worker-4 quiet 41 m"], lucky: false },
  ],
  findings: [
    { kind: "rework", text: "#15 needed 1 rework round after a failed check or a reopen.", template: "Run the task's check before claiming it with fleet done." },
    { kind: "interventions", text: "You stepped in 3 times.", template: "Say in the order what the fleet decides without asking you." },
    { kind: "never-closed", text: "#17 was still in progress when the run ended.", template: "Before the run ends, every open task is released or dropped with a note." },
    { kind: "duplicated-files", text: "worker-1 and worker-3 both changed src/parser/error.rs.", template: "Only one seat at a time changes src/parser/error.rs; others ask its owner first." },
    { kind: "silent-seat", text: "worker-4 was quiet for 41 m while holding #17.", template: "A seat holding a task that goes quiet for 20 m posts a status note." },
    { kind: "outside-the-order", text: "#19 \"Bump serde\" matches no block in the order.", template: "Work outside the order is proposed as an amendment first." },
  ],
  started_ms: Date.UTC(2026, 11, 22, 19, 37),
  ended_ms: Date.UTC(2026, 11, 22, 20, 56),
  seats: 5,
  counts: { rework: 1, interventions: 3, never_closed: 1, duplicated_files: 1, silent_seats: 1, no_receipt: 0, moved: 0, outside_the_order: 1 },
};

export const noOrder: Review = {
  run: "2026-12-08T09-14-58Z",
  order: null,
  rows: [
    { id: "G3", label: "Parser accepts relaxed JSON", tasks: [5, 6, 7], receipts: [
      { task: 5, check: "cargo test", status: "exit 0", commit: "aa11" },
      { task: 6, check: "cargo test", status: "exit 0", commit: "bb22" },
      { task: 7, check: "cargo test", status: "exit 0", commit: "cc33" },
    ], missing: null, outcome: "passed", process: [], lucky: false },
    { id: "G4", label: "Config path may be relative", tasks: [18], receipts: [], missing: "#18 was closed with no receipt.", outcome: "gap", process: ["closed without a passing receipt"], lucky: false },
  ],
  findings: [{ kind: "no-receipt", text: "#18 was closed without a passing receipt.", template: "A task is done only when fleet done records its check passing." }],
  counts: { rework: 0, interventions: 0, never_closed: 0, duplicated_files: null, silent_seats: 0, no_receipt: 1, moved: 0, outside_the_order: null },
};

import type { LandState } from "../fleet/review";

export const landStates: Record<string, LandState> = {
  ready: { state: "ready", from: "fleet/parser-config-1a2b/s1/integration", from_tip: "9ac2f10", into: "main", into_tip: "4d1e07a", commits: [{ sha: "e07f4d1", subject: "trailing commas" }, { sha: "c3a91b2", subject: "error spans" }, { sha: "1d6e9a0", subject: "comments" }, { sha: "aa11bb2", subject: "merge #14" }, { sha: "cc33dd4", subject: "merge #15" }], files: 6 },
  conflict: { state: "refused", why: "Landing would conflict in 2 files. Resolve it in your folder, or ask orch to resolve it in the fleet, then check again.", paths: ["src/parser/comments.rs", "tests/parser_comments.rs"], conflict: true },
  dirty: { state: "refused", why: "main has uncommitted changes in 3 files. Commit or stash them first; Land never touches uncommitted work.", paths: [], conflict: false },
  detached: { state: "refused", why: "Your folder is on a detached HEAD. Check out the branch to land into, then check again.", paths: [], conflict: false },
  missed: { state: "refused", why: "Git stopped on a conflict the prediction missed. The merge was aborted and main is still at 4d1e07a.", paths: [], conflict: false },
  hook: { state: "refused", why: "A hook in your folder stopped the merge commit: lint failed in src/parser/comments.rs. Nothing changed: main is still at 4d1e07a.", paths: [], conflict: false },
  moved: { state: "refused", why: "main moved from 4d1e07a to 9f20c1b since you read this. Check again to see what would land now.", paths: [], conflict: false },
  untracked: { state: "refused", why: "1 file that git doesn't track in your folder sits where this land adds files. Move or remove it, then check again.", paths: [".env"], conflict: false },
  gone: { state: "refused", why: "The fleet's clone is gone, so there's nothing to land from.", paths: [], conflict: false },
  landed: { state: "landed", into: "main", before: "4d1e07a0", after: "b81c3e9f", commits: 5 },
  nothing: { state: "nothing", into: "main" },
  older: { state: "unavailable", why: "This fleet has a newer run. Land from that run's review, since it includes this work." },
};

export const trace: LandingTrace = {
  workers: [
    { pane: "worker-1", commits: 3, receipts: 2 },
    { pane: "worker-3", commits: 2, receipts: 1 },
    { pane: "worker-4", commits: 1, receipts: 1 },
  ],
  integration: "fleet/parser-config-1a2b/s1/integration",
  commits: 6,
  receipts_passed: 4,
  receipts: 4,
  into: "main",
  into_tip: "a1b2c3d4",
  into_at_ms: Date.UTC(2026, 11, 22, 13, 41),
};
