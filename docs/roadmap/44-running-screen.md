# WP-44 — The running screen and the chat view

status: not-started size: L
depends-on: S1 tokens (use D-208 until they land); 42's triggers (stub) blocks: 42 and 45 mounting into the shell
brief-cost: 0
session: S5 in [launch-sessions.md](launch-sessions.md)

## Outcome

While a fleet runs, the operator reads one calm screen: orch on the left, an overview on the right that answers "am I needed, is it moving, how close is the goal." Drill-ins slide over as sheets. Every pane can be read as a chat, like a desktop agent app, while staying the vendor's real TUI underneath.

## Performance criteria

### Technical

- [ ] **First checkpoint: contracts.** The app shell (left rail, orch column, right-panel slot, sheet primitive) merged, and `docs/notes/needs-you.md` published ([launch-sessions.md](launch-sessions.md) contracts 2 and 3).
- [ ] Overview (D-254): needs-you strip (only items waiting on the operator; empty when none), goal progress counts, one row per seat (harness and model, attention word, current task, stage strip), and who talks to whom.
- [ ] Four actions only: message orch, resolve a needs-you item, drill in (terminal, task page, review as sheets), stop the fleet.
- [ ] Not on the screen: live scrolling terminals, interrupts for working or idle, the full feed, diffs, model picking, settings. Feed, Tasks, Integration and Scoreboard stay reachable from the rail.
- [ ] Right panel swaps from the order (WP-42) to the overview at approval.
- [ ] **Chat | Terminal** per pane (D-255): first a spike per harness on reading the transcript live enough to render (`docs/notes/chat-view-notes.md`); then chat renders messages and tool-call cards; input still goes to the pty; when the TUI waits on something chat can't show, chat says so and offers the terminal.
- [ ] Mockup first (HTML, working-loop style) for the shell and overview before React code.
- [ ] Render tests for the empty needs-you state and for each attention word.

- [ ] Leave a side-panel slot in the Chat view for WP-42's worktree viewer (D-264).
- [ ] Overlap on the overview (D-265): seats whose declared files overlap are marked on their rows; the operator sees it, nobody is messaged.

### Semantic

- [ ] A three-second glance answers the three questions in order.
- [ ] Colour and motion appear only for needs-you (D-258).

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

- [ ] Spike notes committed and indexed.
- [ ] Decision file for every default that moved.
- [ ] This doc: status → landed, "How it landed"; `00-index.md` row updated last.
