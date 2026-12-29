# WP-43 — Goal-first start, scouts, seats and limits

status: landed (#123, #155, #156, #157) size: L
depends-on: 41 (prompt sections `scout`, `limits`); 42's approval event (stub until it lands) blocks: —
brief-cost: + two sections
session: S4 in [launch-sessions.md](launch-sessions.md)

## Outcome

A new user goes from opening the app to agents working in under two minutes: a folder, a goal, Start. Orch fills the seats from the operator's plans. Workers start as read-only scouts and switch to building when the order is approved. Hard limits on spend, time and attempts are enforced by the harness, not by the agents' good behaviour.

## Performance criteria

### Technical

- [x] **First checkpoint: scout-mode spike** per harness (Claude Code, codex, opencode): can a worker be made read-only and later switched to write without a restart? Version-stamped notes in `docs/notes/scout-mode-notes.md`. If a harness can't, its workers spawn at approval instead (D-250's reverse condition). Dropped (D-361).
- [x] First screen: native folder picker with "new folder", a goal box, Start. The current seat pickers move behind "change" on one collapsed fleet line (D-250, D-194 amended). The all-not-installed state still renders (D-194 test). The goal moved to orch's chat (D-360).
- [x] Start launches orch and the workers; the goal is delivered to orch as the operator's message. No other message is sent by the app (D-110). The goal is the operator's first message in orch's chat (D-360).
- [x] Seats filled by orch's pick from available plans and Scoreboard evidence (D-248); the operator can override on the fleet line.
- [x] On the order's approval event (WP-42), scouts switch to build. Dropped (D-361).
- [x] Limits (D-259): per-run caps on spend, wall-clock and attempts, enforced outside the agent; a breach raises a needs-you item (S5's contract) and stops the block, never kills a message in flight. Needs-you items: D-366.
- [x] Measured: time from app open to first agent turn, on a machine with one CLI logged in. About 11 s of machine time (`first-turn-timing-notes.md`).

- [x] Browser access at setup (D-263): the fleet line's "change" offers network access per run: the D-233 defaults, plus hosts the operator adds (docs sites, localhost, github.com). Optionally a browser tool for workers; spike first which harnesses can take one inside the sandbox (`docs/notes/browser-access-notes.md`). No browser tool (D-365).

### Semantic

- [x] A first-time user never sees a model picker unless they ask for it.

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

- [x] Spike notes committed, version-stamped, indexed in `docs/README.md`.
- [x] Decision file for every default that moved.
- [x] This doc: status → landed, "How it landed"; `00-index.md` row updated last.

## How it landed

Six slices on `s4/goal-first-start` (#123), then three follow-ups (#155–#157). The operator changed the plan three times while it was built, each recorded:

- **D-360:** the goal is the operator's first message in orch's chat, not a field on the first screen; the app sends nothing at Start.
- **D-361:** no scout mode. Workers write from Start in their own worktrees, so the scout spike and the approval switch were dropped.
- **D-362:** every fleet lives in a fLeetor-owned clone under `projects/<slug>/repo`, per-fleet branches and worktrees; the operator's folder is untouched until landing. This delivered WP-31's per-session worktrees.

What shipped:

- **First screen** (S1's hi-fi, D-305): folder row with Choose and New folder, one fleet line, Start with ⌘↩ and its plain-words line, the dirty-folder note, "Logged in:", and the no-CLI state in place of Start (D-194 render test kept). "change" opens the fleet panel inline under the fleet line (no overlay, D-384), with seats, a worker stepper from 1 to 8 (default 3, D-247), models on request, network and limits. Colours come from `tokens.css` only (D-300, #157).
- **Seat pre-fill** (D-248): `seat_pick::pick_seat` takes the best confirmed rate among Scoreboard rows with `enough`, ties to lower rework then lower cost; otherwise it spreads seats round-robin across logged-in plans, orch only on a harness that may take its seat. Overrides are remembered per folder and win over the pick, and each seat shows a "why" line. Each run's `run.json` records `picked` beside `panes`, so D-248's reverse condition can be counted. `fleet seat add` (WP-40) reuses `pick_seat`.
- **Limits** (D-259, D-363, D-492): $25 / 3 failed attempts per task by default, no time limit; a breach halts panes at their next tool call, every tool but `fleet`. Verified live.
- **Network at setup** (D-263): hosts per run join `[fence] host`. No browser tool: headless Chrome runs in none of the sandboxes (D-365, `browser-access-notes.md`).
- **Plan usage** for S5 (D-304, D-364): Claude Code status-line and codex rollout `rate_limits`; opencode exposes nothing (`plan-usage-notes.md`).
- **Measured:** about 11 s of machine time from app open to orch's first turn (`first-turn-timing-notes.md`).

- **Needs-you** (#155, D-366): a limit breach raises an item: raise the limit or keep the pause. Halts follow the breaches at every check.
- **The order's limits** (#155, D-367): at approval and each accepted amendment, the limits the order names replace the run's.
- **Network for launch** (D-368): opencode workers stay offline; loopback binding is off on every harness; a filtering proxy waits until after launch.
- **Eight workers** (#156): the stepper and pre-fill reach `SEAT_CEILING`; spend and plan usage read every slot.

Not run live: the breach→needs-you and order-limits paths have unit tests only. `codex_trust_gate` and `vendor_binary_tier` fail on codex drift (recorded against 0.153.4, this machine 0.167.0), not on this work.

