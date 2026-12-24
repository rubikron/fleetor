# WP-45 — After-run review and landing

status: not-started size: L
depends-on: 42 (order schema), 44 (sheet; stub until landed) blocks: 46 (Continue seeds ideation with accepted findings)
brief-cost: + standing orders read into the next order (WP-42's section)
session: S6 in [launch-sessions.md](launch-sessions.md)

## Outcome

The loop closes. After a run, fLeetor lays the order beside what happened so the operator can critique the fleet like a general after an operation, the findings they accept become standing orders for the next run, and the operator lands the work into trunk in one action.

## Performance criteria

### Technical

- [ ] Review sheet (D-256): order vs outcome per end-state line (receipt or named gap); rework; operator interventions; blocks never closed; s3 failure modes (duplicated work on the same files, seats that went silent, claims accepted without a receipt); process rated separately from outcome, with lucky passes flagged. Built only from data fLeetor keeps (archives, attention record D-207, task timelines, receipts, Scoreboard).
- [ ] Accept a finding → it becomes a standing order (prose or, preferably, a check command) stored per project and included in the next order (WP-42 schema's standing-orders field).
- [ ] Tests: review assembly on an archived fixture run; standing-order round trip; land refused on a predicted conflict.

- [ ] Land to trunk (D-266): from the review sheet, one operator action merges `fleet/integration` into trunk, showing the conflict prediction (D-183) first and refusing on a predicted conflict. Trunk stays the operator's: only their action lands it.

### Semantic

- [ ] The review reads as a debrief, not a grade: what was supposed to happen, what happened, why, what to keep or change.
- [ ] No agent writes the review (D-092).

## Invariant guardrails

- No judge, no score of the operator or the fleet; counts and comparisons only (D-160 spirit).
- Run archives stay private, 0600/0700 (D-244).

## Current state (verify first)

- WP-27 landed for Claude Code; WP-29 gap 1 landed (D-089); WP-31 not started (`docs/roadmap/29-*.md`, `31-*.md`).
- `ui/src/components/RunHistory.tsx`, `Homepage.tsx`, `TaskPage.tsx`; `ui/src/fleet/useRuns.ts`; Scoreboard `crates/fleetor-core/src/scoreboard.rs`; conformance `src-tauri/tests/harness_conformance_8_14.rs`.

## Scope

**In:** review sheet, standing orders, land to trunk.

**Out:** home card, Continue and reopen (WP-46); a product-side agent retro or self-rewriting prompts (later, D-260 keeps that internal).

## Session prompt

```
You are S6 of eight parallel launch sessions. Read in full: CLAUDE.md, building.md §1 and §9, docs/roadmap/launch-sessions.md, this doc (docs/roadmap/45-review-and-return.md), and decisions D-256, D-092, D-266. Own worktree and branch; FLEETOR_TEST_ROOT=~/harness/.fleetor-roots/<worktree>.
Start with the review on a fixture archive against the draft order schema; build components on a dev route until S5's shell lands. Finish with the exit checklist.
```

## Session exit checklist

- [ ] Decision file for every default that moved.
- [ ] This doc: status → landed, "How it landed"; `00-index.md` rows updated last.
