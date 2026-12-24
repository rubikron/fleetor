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

## Plan (agreed 2026-12-23)

Verified first: WP-31's session level landed in `6ab8451` (worktrees `worktrees/<slug>/<sessions>/worker-N`, branches `fleet/<slug>/<sessions>/worker-N`) and its pane-config cascade in `2312bd1`. Still open: worktree and branch cascade, R27's row, docs. The integration worktree and branch are still shared by every session, and `with_recorded` (`fleet.rs:175`) restores only seats the gate has a slot for.

Decisions, numbered from S8's block D-440–D-459 (operator's allocation, launch-sessions.md):

- Continue reopens the same panes and pre-fills orch's message box with a draft built from the goal, open tasks and accepted findings. Nothing reaches a pane until the operator sends it (D-110). Once S3's order file exists, the same seed fills its standing-orders field. Amends D-257's "into ideation".
- A reopened seat comes back exactly as left, posture included. Continue does not start a new order round or switch workers to scouts.
- The integration worktree and branch are per-session. Since D-362 (S4), every fleet lives in a fleetor-owned clone at `projects/<repo-slug>/`, with worktrees under `projects/<repo-slug>/worktrees/<sessions>/` (workers, integration, orch) and branches `fleet/<repo-slug>/<sessions>/{worker-N,integration}`. S4 builds the layout, sets the integration env vars, and exposes `placement::lineage_footprint` for delete. S8 consumes it. Every pane gets `FLEETOR_INTEGRATION_BRANCH` and `FLEETOR_INTEGRATION_WORKTREE` at spawn; S2 owns `{integration_branch}` and `fleet merge`'s use of them.
- Lineages made before D-362 don't reopen; the History row says so (extends R27). Delete still removes their old worktrees and branches.
- Reopen places the seats the lineage recorded, whatever the gate has switched on or off. A worker-5 fixture test waits on S2's dynamic slots (WP-40).
- Live checks run as one combined mixed fleet in test mode after the backend work lands, with the agent sending messages as operator over the dev socket. Models and spend are named for approval before it runs.
- Home: the handoff is orch's last message to the operator plus counts from the log. Opening a History row is Continue on that lineage. New goal opens S4's first screen with the folder filled in. Delete keeps branches with commits not in trunk unless the operator ticks a box. Mockup: `docs/notes/wp-46-mockup.html`.

Slices, in order:

1. R12 refused in the backend.
2. Reopen places recorded seats.
3. WP-29 at zero spend: codex placement test, mixed manifest `session_id`, C39 measurement notes.
4. After S4's Layout API: lineage delete inside the clone and for the old layout (`git worktree remove`, `prune` fallback; branches not in the operator's trunk kept by default), the confirm in History, and the R15 test from WP-27. The pre-D-362 refusal row. The test that a reopen respawns with the same integration env vars.
6. Home card, Continue and the draft on a dev route (`ui/src/dev/`) until S5's shell lands; S4 owns `Homepage.tsx`.
7. The live run: codex trust and `resume_cwd`, quit archive, reopened guardrail, opencode reopen, vendor-tier codex arms.
8. Exit checklist.
