# WP-34 — The Scoreboard: what each seat did, counted

status: landed size: L
depends-on: 11, 27, 30 (History, lineages, the harness interface) blocks: —
brief-cost: 0 — no verb, no prompt text. Decisions D-160–D-167 (D-164–D-166 are the spend and comparison slices); the mockup is [`wp-34-mockup.html`](../notes/wp-34-mockup.html).

## Outcome

An operator who runs several harnesses can see, per seat, what it did and what it spent, for the live run, one archived lineage, or every archive, and compare two Sonnet workers with one Opus worker. The view counts and shows ratios. It never grades, ranks or produces a score (D-160), because D-092 removed the judge and this is not its return.

## Performance criteria

### Technical

- [x] `cargo test -p fleetor-core scoreboard` covers owner-at-time credit, accepted, receipt only, rework, a reopened log counted once.
- [x] `tests/scoreboard_reads_nothing.rs` and `crates/fleetor-server/tests/scoreboard_send.rs` pass (Tier 1.4, D-167).
- [x] `tests/scoreboard_renders.rs` fails on a mutation that sorts seats by result or drops the accepted denominator.
- [x] `read_spend` is answered by every registered harness and the conformance suite checks it.
- [x] The cold open over every archive is measured and recorded in [`scoreboard-notes.md`](../notes/scoreboard-notes.md).

### Semantic

- [x] Every figure is counted from the log, the task chain or a vendor file; none is estimated (D-054). A missing figure says why, in words that differ per cause, and is never zero.
- [x] Nothing in the view can be read as a ranking.

## Invariant guardrails

- **Tier 1.4**: nothing on the message path reads or names the Scoreboard (D-167).
- **Tier 1.5**: fleet-sent `/clear` and `/compact` are "sent". The vendor's own compaction count sits beside them as a separate figure.
- **Tier 1.6**: counts come from the record, never from what the fleet asserted.
- **D-110**: the view runs only when opened or on Refresh and starts nothing.
- **D-092**: counts and ratios only (D-160).

## Current state (verified 2026-12-01)

- The log already holds every count: `FleetEvent::Message`, `Command` (`crates/fleetor-core/src/event.rs`), `Handoff`, and `PaneState` spawns carrying harness and model.
- `ChainEntry` (`crates/fleetor-core/src/task.rs`) records `TakenUp`, `Released`, `Reviewed`, `Receipt`. `board()` keeps only the current owner, so credit needs its own replay.
- A reopen copies the parent's `state.db` (`src-tauri/src/runs.rs` `seed_reopen`), so a child's log repeats its parent's; `collapse_lineages` already shows one History row per lineage.
- Each archive has `tasks.json` (`archive_tasks`), the tasks that run touched with their whole chains across lineages.
- Claude Code writes a `cost-state` line only at session end, cumulative across reopens. Codex keeps `threads.tokens_used`; opencode's plugin stream has `session.step.ended` tokens; cursor writes no local figure.

## Scope

**In:** the Scoreboard rail view (this run, a lineage, all archived); `fleetor_core::scoreboard`; read-only commands; `Harness::read_spend` and its four answers; the comparison by fleet composition and by goal.

**Out:** any ranking, score or recommendation; plan-usage percentages (no local source found); inferred task types; a persisted ledger or cache (slice 6, skipped unless the cold open measures over 2 s); a new event variant.

## Design sketch

Slices, each demoable:

1. Seat counts for one archived lineage (`scoreboard_lineage`).
2. The live run (`scoreboard_live`), read on open.
3. Claude Code spend through `Harness::read_spend`: cost-state child minus parent per (seat, session), "list price at session end".
4. codex and opencode spend, in separate per-harness cards.
5. The comparison: by fleet composition per run and by goal.
6. A cache. Skipped.

## How it landed

Slices 1 to 5 landed in order; slice 6 (a cache) was not built because the cold open measured 0.5 s against the 2 s gate ([`scoreboard-notes.md`](../notes/scoreboard-notes.md)).

1. **Seat counts for a lineage** (D-160 to D-163, D-167): `fleetor_core::scoreboard::tally` folds the log and chain into per-seat counts with owner-at-time credit and a per-run split; `scoreboard::archived` reads a lineage once however often it was reopened.
2. **The live run**: `scoreboard_live` reads the live log and the target's task store when the view opens; a reopened fleet's inherited work stays with its parents' runs.
3. **Claude Code spend** (D-164): `Harness::read_spend`, no default; cost-state child minus parent per (seat, session), "list price at session end", tokens only while live. `tests/harness_conformance_spend.rs` runs every registered harness.
4. **codex and opencode spend** (D-165): separate per-harness cards; cursor answers unavailable with its reason.
5. **The comparison** (D-166): lineages grouped by fleet composition, one lineage's tasks by goal with tokens in task windows.

Departures from the mockup, each updated in it: chip and seat labels read the History label and the harness name; the loading screen is one message (counts and spend arrive in one read); the goal view shows tokens in task windows, not a price per goal, because no vendor writes a price per call.

Not verified: a cold disk read of all 874 MB; the app window itself (the Tauri webview was not launched, only the render tier and the commands' tests ran).
