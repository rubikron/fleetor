# WP-38 — Tasks, Integration and Scoreboard, redesigned for reading

status: landed size: L
depends-on: 34, 35, 36 blocks: —
brief-cost: 0 (no prompt text, no verb)

## Outcome

The three operations screens each answer one question, and answer it at a glance. Tasks: what is the work, who did what, where is each task. Integration: what can I land in trunk right now. Scoreboard: which seat setup should I pick next, from evidence — shown in full on its own screen and as one line beside each model picker at the start gate. This is the moneyball thesis made usable: the operator chooses cheaper seats when the record says they hold up.

Designed in the 2026-12-01 grilling; the spec is the mockup `docs/notes/redesign-mockup.html` (v1 kept beside it), its critique `docs/notes/redesign-mockup-critique.md`, and the measures' research `docs/notes/team-evaluation-research.md`. Decisions D-200–D-208. Rendered screens: `scripts/mockup-shots.sh docs/notes/redesign-mockup.html .scratch/readable-operations/shots/mock` (mock index → screen in the PRD).

## Performance criteria

### Technical

- [x] Every new or changed screen has a render test that fails on a mutation (C63), including each empty and small-n state the mockup draws.
- [x] The Scoreboard's measures are pure functions in `fleetor_core::scoreboard`, unit-tested against hand-counted fixtures, including Wilson intervals and the n < 5 rule.
- [x] `tests/scoreboard_renders.rs` still fails on rank, best, winner or grade wording; it now allows a one-column sort (D-206).
- [x] Stage-strip and readiness reads write nothing to any repo (D-180's tripwire extended to them).
- [x] Attention transitions are recorded without touching the message path (D-170's tripwire still passes).
- [x] fmt, clippy `-D warnings`, both test suites, tsc and vite build green.

### Semantic

- [x] An operator can say which worker setup to pick next, and how sure the record is, from the gate line alone.
- [x] Nothing renders a guessed value: "not enough data", "not comparable", "not available", "collecting" appear where the data is missing.

## Invariant guardrails

- Tier 1.4: nothing here sits between `fleet send` and a pty. Interventions, messages-per-task and the task timeline read the log after the fact.
- Tier 1.5: messages in the task timeline say sent or accepted, never delivered.
- Tier 1.1: stage-strip trunk checks and the readiness card are `git` reads only (D-180, D-183).
- D-092 / D-160: counts and ratios only; no composite, grade or rank number. D-206 allows a single-column sort.
- D-110: recording attention starts nothing and wakes nothing.

## Current state (verified 2026-12-01, branch `feat/production-pass`)

- Screens: `ui/src/components/TaskBoard.tsx`, `TaskPage.tsx`, `IntegrationView.tsx`, `Scoreboard.tsx`, `ScoreCompare.tsx`, `ScoreSpend.tsx`, `StartGate.tsx`.
- Scoreboard fold: `fleetor_core::scoreboard` (WP-34); spend through `Harness::read_spend` (D-164). Today's view is a per-lineage seat table (D-160), which D-204 replaces.
- Attention: `src-tauri/src/attention.rs`, UI-only (D-170, now amended by D-207).
- Guardrail log: `~/.fleetor/_shell/guardrail.jsonl` exists on the operator's machine.
- Trunk resolution: D-182. Merged-ness: D-184.

## Scope

**In:** D-200–D-207 as drawn in the mockup; the gate hint line; recording attention transitions per run.

**Out:** a merge button (D-180); per-session integration branches (WP-31); task difficulty tags; MAST-style failure annotation; post-merge revert detection beyond "reached trunk".

## Design sketch & open questions

Slices, each demoable end to end on archived runs or the fake-pane run. The implementable form is the 14 tickets in `.scratch/readable-operations/` (README first); they supersede this list's order:

1. Scoreboard · Setups: rows role · harness · model, the seven columns from existing data, the small-n rule, one-column sort.
2. Start gate hint line from the same fold.
3. Scoreboard drill-in: tasks behind the numbers, context, reviewer reliability, guardrail blocks, survival "collecting", head-to-head when a pair exists.
4. Scoreboard · Teams.
5. Tasks · Now and the stage strip (incl. the trunk step) on both tabs.
6. Task page timeline: messages, commits, worker actions.
7. Integration: readiness card and state-word rows.
8. Availability: record attention transitions, then show them in the drill-in.

Open — need the operator before the slice that uses them:

1. ~~Style sign-off~~ — approved 2026-12-01 as D-208.
2. **Where attention transitions are stored** (slice 8, D-207): sidecar `attention.jsonl` per run (recommended) or a new `FleetEvent` variant.
3. The mockup's closing questions (stage strip on By goal, per-stage stale thresholds, what interventions and guardrail blocks count).

## Session exit checklist

- [x] Decisions for any default that moved, in the D-20x range.
- [x] Render tests for every state drawn in the mockup.
- [x] This doc: status → landed, "How it landed" appended.
- [x] `00-index.md` status column updated — the last act of the session.

## How it landed

All 14 tickets in `.scratch/readable-operations/` landed on `feat/production-pass` (2026-12-01), each verified against the mockup with `scripts/ui-shots.sh` (headless, fixtures; ticket 01). Tasks opens on Now with the stage strip (D-201, D-209, D-212); the task page adds messages, commits and worker actions (D-210, D-214) and follows mock 2; Integration leads with the readiness card and one-state incoming rows (D-213); the Scoreboard is Setups and Teams across runs with a drill-in and availability (D-211, D-215, D-217–D-219), and the gate hints each seat's record (D-216). Open: whether D-108 should allow ticks from a receipt (mock 2 draws them; the page follows D-108); per-task cost in the drill-in waits on a per-task spend.
