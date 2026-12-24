# WP-44 — The running screen and the chat view

status: landed size: L
depends-on: S1 tokens (use D-208 until they land); 42's triggers (stub) blocks: 42 and 45 mounting into the shell
brief-cost: 0
session: S5 in [launch-sessions.md](launch-sessions.md)

## Outcome

While a fleet runs, the operator reads one calm screen: orch on the left, an overview on the right that answers "am I needed, is it moving, how close is the goal." Drill-ins open full view (D-384). Every pane can be read as a chat, like a desktop agent app, while staying the vendor's real TUI underneath.

## Performance criteria

### Technical

- [x] **First checkpoint: contracts.** The app shell (left rail, orch column, right-panel slot, sheet primitive) merged, and `docs/notes/needs-you.md` published ([launch-sessions.md](launch-sessions.md) contracts 2 and 3).
- [x] Overview (D-254): needs-you strip (only items waiting on the operator; empty when none), goal progress counts, one row per seat (harness and model, attention word, current task, stage strip), and who talks to whom.
- [x] Four actions only: message orch, resolve a needs-you item, drill in (terminal, task page, review as sheets), stop the fleet.
- [x] Not on the screen: live scrolling terminals, interrupts for working or idle, the full feed, diffs, model picking, settings. Feed, Tasks, Integration and Scoreboard stay reachable from the rail.
- [x] Right panel swaps from the order (WP-42) to the overview at approval.
- [x] **Chat | Terminal** per pane (D-255): first a spike per harness on reading the transcript live enough to render (`docs/notes/chat-view-notes.md`); then chat renders messages and tool-call cards; input still goes to the pty; when the TUI waits on something chat can't show, chat says so and offers the terminal.
- [x] Mockup first (HTML, working-loop style) for the shell and overview before React code.
- [x] Render tests for the empty needs-you state and for each attention word.

- [x] Leave a side-panel slot in the Chat view for WP-42's worktree viewer (D-264).
- [x] Overlap on the overview (D-265): seats whose declared files overlap are marked on their rows; the operator sees it, nobody is messaged.

### Semantic

- [x] A three-second glance answers the three questions in order.
- [x] Colour and motion appear only for needs-you (D-258).

## Invariant guardrails

- `accepted`, never `delivered`: no UI may imply a model read a message (README).
- Chat view is read-only over transcripts plus the existing pty write path; no new message path.
- D-110: no UI element sends anything without an operator action.

## Current state (verify first)

- `ui/src/App.tsx`, `components/MissionControl.tsx`, `TerminalGrid.tsx`, `TerminalPane.tsx`, `PaneHead.tsx`, `AttentionWord.tsx`, `Sidebar.tsx`, `TopBar.tsx`, `OperatorComposer.tsx`, `OperatorInbox.tsx`; hooks `ui/src/fleet/useAttention.ts`, `useFleet.ts`.
- Transcript readers: `src-tauri/src/placement/{claude_code,opencode,harness}.rs`, `src-tauri/src/timeline.rs` (D-214, D-151).

## Scope

**In:** shell, overview, needs-you strip and item model, sheets, Chat | Terminal, overlap display.

**Out:** the order panel's content (WP-42), the review's content (WP-45), design tokens (S1).

## Session prompt

```
You are S5 of eight parallel launch sessions. Read in full: CLAUDE.md, building.md §1 and §9, docs/roadmap/launch-sessions.md, this doc (docs/roadmap/44-running-screen.md), and decisions D-254, D-255, D-258, D-110, D-265. Own worktree and branch; FLEETOR_TEST_ROOT=~/harness/.fleetor-roots/<worktree>.
First checkpoint: merge the shell and publish needs-you.md; S3 and S6 are waiting on both. Start screens as HTML mockups. Chat view is spike-first per harness. Finish with the exit checklist.
```

## Session exit checklist

- [x] Spike notes committed and indexed (`docs/notes/chat-view-notes.md`, #134).
- [x] Decision file for every default that moved: D-380 to D-385.
- [x] This doc: status → landed, "How it landed"; `00-index.md` row updated last.

## How it landed (2026-12-24)

Built in eight PRs: #125 (shell, needs-you contract, mockup), #128 (needs-you end to end, seat rows), #131 (activity lanes, goal tiles), #134 (chat spike notes), #140 (the screen to the hi-fi prototype, Claude Code chat, full view), #142 (seats beyond worker-4), #143 (overlap tags, plan limits), #145 (opencode and codex chat), #146 (order panel and worktree viewer). Screens were checked against `docs/notes/design/prototype.html` (D-305) in dark and light; the pairs are in `docs/notes/design/wp-44/`.

- **The shell (D-381, D-384).** The rail holds the project, its runs and the views; it collapses to a tile with the needs-you badge while a fleet runs. Orch's column sits beside the right panel. The operator's live test reversed the sheets: every drill-in and rail view now opens full view with ← and Esc, and confirmations are inline (Stop fleet in the needs-you head). The sheet primitive's API stayed, so S3, S6 and S8 mounted unchanged.
- **Needs-you (D-380, D-385).** One item shape: pane and prompt items derived, triggers and limits logged in the run's `needs-you.jsonl` and raised through `needs_you::raise` or `AppCommand::RaiseNeedsYou`; plan limits from S4's reading are derived too. A choice's draft goes into orch's chat input, never sent by the app.
- **The overview (D-382).** Needs-you, activity lanes from `attention.jsonl` and message times, goal tiles (board tasks, then the approved order's blocks), seat rows with a talks-with line and overlap tags; ink everywhere but needs-you. A status bar carries plan usage and fleet totals.
- **Chat | Terminal (D-383).** Every supported harness is read live from its own transcript: Claude Code's JSONL, opencode's plugin event file, codex's rollout. Text arrives per block, not per token. No harness records a pending permission, so a quiet open turn offers Terminal rather than claiming a wait; Claude Code's questions are shown as such. The chat input sends through the hub as the operator (D-381): the existing write path, logged, only ever `accepted`.
- **Growth (D-247).** Panes, rows, lanes and ⌘-jumps follow one live seat list from the launch plus `seat-added`.

Since then, Claude Code permission prompts raise a pane item (D-453, #168). The `/clear` and compaction shapes for codex and opencode were measured live (`chat-view-notes.md`), except a successful opencode compaction, which no available model had the quota to run.

