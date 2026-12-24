# WP-46 — Continue: the returning user and reopen

status: not-started size: L
depends-on: 29, 31; 45 (accepted findings, stub until landed); 44 (home slot, stub) blocks: —
brief-cost: 0
session: S8 in [launch-sessions.md](launch-sessions.md)

## Outcome

A returning user lands on their last run and continues the same fleet: same seats, same conversations, clean worktrees for this session, ready for the next round of ideation.

## Performance criteria

### Technical

- [ ] Home (D-257): last-run card with the handoff, a link to its review (WP-45), **Continue this goal** and **New goal**; history below.
- [ ] Continue reopens the same fleet into ideation, seeded with open items and accepted findings; orch can compact panes with a carry-forward (D-152).
- [ ] WP-29 closed: codex reopen's remaining gaps (four measurements and a test that drives codex through reopen).
- [ ] WP-31 closed: worktrees belong to a session, not a repo; lineage-scoped delete (R15) included.
- [ ] R12 backend enforcement closed.
- [ ] opencode reopen verified live through the reopen path (D-151).
- [ ] Reopen restores every seat the run ended with, including seats orch added (D-247).
- [ ] Tests: reopen per harness; a reopened pane keeps every posture argument a fresh one gets (D-089).

### Semantic

- [ ] Continue feels like resuming a conversation, not restarting an app.

## Invariant guardrails

- D-110: reopening restores panes; nothing is sent to them until the operator or orch sends a message.
- Run archives stay private, 0600/0700 (D-244).

## Current state (verify first)

- WP-27 landed for Claude Code; WP-29 gap 1 landed (D-089); WP-31 not started. Read `27-reopening-a-run.md`, `29-codex-history-parity.md`, `31-per-session-worktrees.md`.
- `ui/src/components/RunHistory.tsx`, `Homepage.tsx`; `ui/src/fleet/useRuns.ts`; conformance `src-tauri/tests/harness_conformance_8_14.rs`.

## Scope

**In:** home card, Continue, WP-29, WP-31, R12, opencode reopen, restoring added seats.

**Out:** the review (WP-45), the first screen for new users (WP-43).

## Session prompt

```
You are S8 of eight parallel launch sessions. Read in full: CLAUDE.md, building.md §1 and §9, docs/roadmap/launch-sessions.md, this doc (docs/roadmap/46-continue-and-reopen.md), docs/roadmap/27-reopening-a-run.md, 29-codex-history-parity.md, 31-per-session-worktrees.md, and decisions D-257, D-089, D-151, D-152, D-247. Own worktree and branch; FLEETOR_TEST_ROOT=~/harness/.fleetor-roots/<worktree>.
Start with WP-31 and WP-29 (no UI dependency). Live harness runs need the operator's approval for spend first. Build the home card on a dev route until S5's shell lands. Finish with the exit checklist.
```

## Session exit checklist

- [ ] Decision file for every default that moved.
- [ ] WP-29, WP-31 docs: status → landed, "How it landed".
- [ ] This doc: status → landed, "How it landed"; `00-index.md` rows updated last.
