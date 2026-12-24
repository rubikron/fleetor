# WP-45 — After-run review and landing

status: in-progress size: L
depends-on: 42 (order schema), 44 (sheet; stub until landed) blocks: 46 (Continue seeds ideation with accepted findings)
brief-cost: + standing orders read into the next order (WP-42's section)
session: S6 in [launch-sessions.md](launch-sessions.md)

## Outcome

The loop closes. After a run, fLeetor lays the order beside what happened so the operator can critique the fleet like a general after an operation, the findings they accept become standing orders for the next run, and the operator lands the work into trunk in one action.

## Performance criteria

### Technical

- [x] Review sheet (D-256): order vs outcome per end-state line (receipt or named gap); rework; operator interventions; blocks never closed; s3 failure modes (duplicated work on the same files, seats that went silent, claims accepted without a receipt); process rated separately from outcome, with lucky passes flagged. Built only from data fLeetor keeps (archives, attention record D-207, task timelines, receipts, Scoreboard).
- [x] Accept a finding → it becomes a standing order (prose or, preferably, a check command) stored per project and included in the next order (WP-42 schema's standing-orders field).
- [x] Tests: review assembly on an archived fixture run; standing-order round trip; land refused on a predicted conflict.

- [x] Land to trunk (D-266): from the review sheet, one operator action merges `fleet/integration` into trunk, showing the conflict prediction (D-183) first and refusing on a predicted conflict. Trunk stays the operator's: only their action lands it.

### Semantic

- [x] The review reads as a debrief, not a grade: what was supposed to happen, what happened, why, what to keep or change.
- [x] No agent writes the review (D-092).

## Invariant guardrails

- No judge, no score of the operator or the fleet; counts and comparisons only (D-160 spirit).
- Run archives stay private, 0600/0700 (D-244).

## Current state (verify first)

- WP-27 landed for Claude Code; WP-29 gap 1 landed (D-089); WP-31 not started (`docs/roadmap/29-*.md`, `31-*.md`).
- `ui/src/components/RunHistory.tsx`, `Homepage.tsx`, `TaskPage.tsx`; `ui/src/fleet/useRuns.ts`; Scoreboard `crates/fleetor-core/src/scoreboard.rs`; conformance `src-tauri/tests/harness_conformance_8_14.rs`.

## Scope

**In:** review sheet, standing orders, land to trunk.

**Out:** home card, Continue and reopen (WP-46); a product-side agent retro or self-rewriting prompts (later, D-260 keeps that internal).

## How it landed

One branch, `s6/review-and-return`, in three slices, each with its UI: the review sheet (`fleetor_core::review`, `src-tauri/src/review.rs`, `RunReview`/`ReviewSheet`), standing orders (`fleetor_core::standing_orders`, `src-tauri/src/standing_orders.rs`), and Land (`src-tauri/src/land.rs`, `LandBar`). The review is a shell sheet opened from All runs and from the Run stopped panel; the look follows S1's hi-fi (D-305), built beside it in `docs/notes/design/wp-45/`. Decisions D-400 to D-405; D-400 amends building.md Tier 1.1.

Still open: the review reads the order from the archive once S3's order events reach master. Until then every run takes the no-order path (goals stand in), and the order rows are exercised only by `fleetor_core::review`'s tests and the dev route's sample. Unverified: a live run end to end (no real sessions were launched), and Land against a repository with hooks or signed commits (D-266's reversal condition).

## Session prompt

```
You are S6 of eight parallel launch sessions. Read in full: CLAUDE.md, building.md §1 and §9, docs/roadmap/launch-sessions.md, this doc (docs/roadmap/45-review-and-return.md), and decisions D-256, D-092, D-266. Own worktree and branch; FLEETOR_TEST_ROOT=~/harness/.fleetor-roots/<worktree>.
Start with the review on a fixture archive against the draft order schema; build components on a dev route until S5's shell lands. Finish with the exit checklist.
```

## Session exit checklist

- [x] Decision file for every default that moved.
- [ ] This doc: status → landed, "How it landed"; `00-index.md` rows updated last.
