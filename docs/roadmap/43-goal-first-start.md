# WP-43 — Goal-first start, scouts, seats and limits

status: not-started size: L
depends-on: 41 (prompt sections `scout`, `limits`); 42's approval event (stub until it lands) blocks: —
brief-cost: + two sections
session: S4 in [launch-sessions.md](launch-sessions.md)

## Outcome

A new user goes from opening the app to agents working in under two minutes: a folder, a goal, Start. Orch fills the seats from the operator's plans. Workers start as read-only scouts and switch to building when the order is approved. Hard limits on spend, time and attempts are enforced by the harness, not by the agents' good behaviour.

## Performance criteria

### Technical

- [ ] **First checkpoint: scout-mode spike** per harness (Claude Code, codex, opencode): can a worker be made read-only and later switched to write without a restart? Version-stamped notes in `docs/notes/scout-mode-notes.md`. If a harness can't, its workers spawn at approval instead (D-250's reverse condition).
- [ ] First screen: native folder picker with "new folder", a goal box, Start. The current seat pickers move behind "change" on one collapsed fleet line (D-250, D-194 amended). The all-not-installed state still renders (D-194 test).
- [ ] Start launches orch and the workers; the goal is delivered to orch as the operator's message. No other message is sent by the app (D-110).
- [ ] Seats filled by orch's pick from available plans and Scoreboard evidence (D-248); the operator can override on the fleet line.
- [ ] On the order's approval event (WP-42), scouts switch to build.
- [ ] Limits (D-259): per-run caps on spend, wall-clock and attempts, enforced outside the agent; a breach raises a needs-you item (S5's contract) and stops the block, never kills a message in flight.
- [ ] Measured: time from app open to first agent turn, on a machine with one CLI logged in.

- [ ] Browser access at setup (D-263): the fleet line's "change" offers network access per run: the D-233 defaults, plus hosts the operator adds (docs sites, localhost, github.com). Optionally a browser tool for workers; spike first which harnesses can take one inside the sandbox (`docs/notes/browser-access-notes.md`).

### Semantic

- [ ] A first-time user never sees a model picker unless they ask for it.

## Invariant guardrails

- D-110 is the main risk here: scouting starts because the operator pressed Start with a goal. Reviewers check that no code path sends a message without an operator action.
- Nothing may delay or drop a message (D-034): limits stop work at block boundaries and raise a needs-you item.
- Sandbox decisions D-232, D-233, D-239 stand; read-only mode is added on top, not instead.

## Current state (partially verified 2026-12-23)

- First screen: `ui/src/components/Homepage.tsx` (typed folder path at :189, seat pickers :215-232), `StartGate.tsx` (509 lines), `ui/src/ui/useSeatPickers.ts`.
- Launch: D-099, D-221 (`--launch <spec.json>`), placement in `src-tauri/src/placement/`.
- Sandbox: D-232, D-239; harness seam `src-tauri/src/placement/harness.rs`.

## Scope

**In:** first screen, Start, seat auto-fill, scout mode, approval switch, limits, browser access at setup.

**Out:** the order itself (WP-42), the running screen (WP-44), orch adding workers mid-run (WP-40, in S2's slot).

## Session prompt

```
You are S4 of eight parallel launch sessions. Read in full: CLAUDE.md, building.md §1 and §9, docs/roadmap/launch-sessions.md, this doc (docs/roadmap/43-goal-first-start.md), and decisions D-250, D-248, D-259, D-110, D-194, D-263. Own worktree and branch; FLEETOR_TEST_ROOT=~/harness/.fleetor-roots/<worktree>.
First checkpoint: the scout-mode spike per harness, spike-first (building.md §4); report before building. Live spend needs the operator's approval first (building.md §9.5). Edit prompts only inside the scout and limits sections. Finish with the exit checklist.
```

## Session exit checklist

- [ ] Spike notes committed, version-stamped, indexed in `docs/README.md`.
- [ ] Decision file for every default that moved.
- [ ] This doc: status → landed, "How it landed"; `00-index.md` row updated last.
