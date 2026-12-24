# WP-46 — Continue: the returning user and reopen

status: landed size: L
depends-on: 29, 31, 45, 44 blocks: —
brief-cost: 0
session: S8 in [launch-sessions.md](launch-sessions.md)

## Outcome

A returning user lands on their last run and continues the same fleet: same seats, same conversations, clean worktrees for this session, ready for the next round of ideation.

## Performance criteria

### Technical

- [x] Home (D-257): last-run card with the handoff, a link to its review (WP-45), **Continue this goal** and **New goal**; history below.
- [x] Continue reopens the same fleet into ideation, seeded with open items and accepted findings; orch can compact panes with a carry-forward (D-152).
- [x] WP-29 closed: codex reopen's remaining gaps (four measurements and a test that drives codex through reopen).
- [x] WP-31 closed: worktrees belong to a session, not a repo; lineage-scoped delete (R15) included.
- [x] R12 backend enforcement closed.
- [x] opencode reopen verified live through the reopen path (D-151).
- [ ] Reopen restores every seat the run ended with, including seats orch added (D-247).
- [x] Tests: reopen per harness; a reopened pane keeps every posture argument a fresh one gets (D-089).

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

- [x] Decision file for every default that moved.
- [x] WP-29, WP-31 docs: status → landed, "How it landed".
- [x] This doc: status → landed, "How it landed"; `00-index.md` rows updated last.

## Plan (agreed 2026-12-23)

Verified first: WP-31's session level landed in `6ab8451` (worktrees `worktrees/<slug>/<sessions>/worker-N`, branches `fleet/<slug>/<sessions>/worker-N`) and its pane-config cascade in `2312bd1`. Still open: worktree and branch cascade, R27's row, docs. The integration worktree and branch are still shared by every session, and `with_recorded` (`fleet.rs:175`) restores only seats the gate has a slot for.

Decisions, numbered from S8's block D-440–D-459 (operator's allocation, launch-sessions.md):

- Continue reopens the same panes and pre-fills orch's message box with a draft built from the goal, open tasks and accepted findings. Nothing reaches a pane until the operator sends it (D-110). Once S3's order file exists, the same seed fills its standing-orders field. Amends D-257's "into ideation".
- A reopened seat comes back exactly as left, posture included. Continue does not start a new order round or switch workers to scouts.
- The integration worktree and branch are per-session. Since D-362 (S4), every fleet lives in a fleetor-owned clone at `projects/<repo-slug>/`, with worktrees under `projects/<repo-slug>/worktrees/<sessions>/` (workers, integration, orch) and branches `fleet/<repo-slug>/<sessions>/{worker-N,integration}`. S4 builds the layout and exposes `placement::lineage_footprint` for delete. S8 consumes it. Orch merges with git; the briefs render `{integration}` and `{integration_branch}` from S4's placement functions (S2).
- Lineages made before D-362 don't reopen; the History row says so (extends R27). Delete still removes their old worktrees and branches.
- Reopen places the seats the lineage recorded, whatever the gate has switched on or off. A seat orch added mid-run (worker-5 and up, WP-40) comes back too.
- Live checks run as one combined mixed fleet in test mode after the backend work lands, with the agent sending messages as operator over the dev socket. Models and spend are named for approval before it runs.
- Home: the handoff is orch's last message to the operator plus counts from the log. Opening a History row is Continue on that lineage. New goal opens S4's first screen with the folder filled in. Delete keeps branches with commits not in trunk unless the operator ticks a box. Mockup: `docs/notes/wp-46-mockup.html`.

Slices, in order:

1. R12 refused in the backend.
2. Reopen places recorded seats.
3. WP-29 at zero spend: codex placement test, mixed manifest `session_id`, C39 measurement notes.
4. After S4's Layout API: lineage delete inside the clone and for the old layout (`git worktree remove`, `prune` fallback; branches not in the operator's trunk kept by default), the confirm in History, and the R15 test from WP-27. The pre-D-362 refusal row. The test that a reopened fleet's briefs name the same integration worktree and branch as the original launch.
6. Home card, Continue and the draft on a dev route (`ui/src/dev/`) until S5's shell lands; S4 owns `Homepage.tsx`.
7. The live run: codex trust and `resume_cwd`, quit archive, reopened guardrail, opencode reopen, vendor-tier codex arms.
8. Exit checklist.

## How it landed

PR #129, merging after S4's #123. Decisions D-440 to D-451.

- **Continue** (D-440, D-441): `continueRun(id, { open, setDraft })` reads the lineage's card, reopens, and leaves a draft in orch's message box: the goal, open tasks, and the project's active standing orders, which are the findings accepted in a review (D-404). Nothing reaches a pane until the operator sends it. A reopened seat comes back exactly as it was left.
- **Home** (D-445): `continuing::card` gives orch's last message to the operator, the newest goal, counts, open tasks and seats. `LastRunCard` (normal, can't-continue and running states), `ReturningHome` and `DeleteConfirm` (asked in place in the history row, D-384) are render-tested (`continue_renders.rs`). Home shows them whenever a past run exists, and New goal opens S4's start screen. The rail, History and Home all open a run through `continueRun`, which leaves a draft only after a reopen that succeeded. `scripts/ui-shots.sh returning` renders Home. Mockup: `docs/notes/wp-46-mockup.html`. S1's hi-fi (`prototype.html`, D-305) is the visual spec.
- **The order on reopen:** Continue keeps the approved order and starts no new round (D-441). The reopened log carries its events (R1), so the panel and `fleet order show` fold it back approved (`a_reopen_keeps_the_approved_order`). Regenerating `_shell/order.md` at startup is S3's.
- **Reopen:** an older sitting is refused in the backend (R12). Reopen places the seats the lineage recorded, whatever the gate holds (D-443). A reopen names the same integration tree as its first launch (D-442). A spec can reopen a run (D-451).
- **Review:** the card's "Read the review" opens S6's `RunReview` for the lineage's newest sitting. `run_card` fills `findings` from `standing_orders::active` (`findings_are_the_projects_active_standing_orders`).
- **WP-29 and WP-31:** see their "How it landed". Live: `reopen-live-notes.md` (D-444).

**Pending, each with its owner:**
- The codex orch startup hang (WP-29), which needs an operator decision.
