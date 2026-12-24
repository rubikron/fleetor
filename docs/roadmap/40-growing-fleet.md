# WP-40 — A growing fleet: three workers by default, more when orch asks

status: landed size: L
depends-on: 39 (off seats, `live_workers`) blocks: —
brief-cost: + (orch and worker briefs gain the add-seat rule and the teammate request; guess low per D-053)

## Outcome

The fleet stops being a fixed five. It starts with orch and three workers. When the task tree widens, orch adds a seat, and a worker who needs help asks orch for a teammate. The operator sets a ceiling and never manages seats by hand.

## Performance criteria

### Technical

- [x] A fresh launch with gate defaults spawns orch + 3 workers.
- [ ] The gate's worker count is editable from 1 to the ceiling; the launch spawns exactly that many. *(Pending: S4's stepper, on `s4/goal-first-start`, not yet merged.)*
- [x] `fleet seat add --reason "<text>"` from orch spawns `worker-N` (N = next free slot) mid-run; from any other pane it is refused.
- [x] A spawned worker receives its brief and nothing else until orch messages it (D-110 tripwire test stays green).
- [x] `fleet seat add` at the ceiling is refused with a message orch can read and act on.
- [x] The Feed shows each added seat with its reason, harness, model and who requested it.
- [x] The terminal grid, Tasks, Scoreboard and archive handle any seat count from 1 to the ceiling. *(Terminal grid and overview: S5's #142. Tasks: #141, D-332.)*
- [x] `VERBS`, the clap enum, both prompt files and pinned tests move in one commit.

### Semantic

- [x] The operator talks to orch only; seat count follows the work, not the UI.
- [x] Every added seat is explainable in the deep dive: who asked, why, which model it got.

## Invariant guardrails

- **D-110.** Adding a seat is orch's act, after a message someone sent. The new pane gets its brief and waits; the app never prompts it.
- **D-099** fixes seats at launch. D-247 amends it: the gate fixes the *starting* seats; orch may append seats up to the ceiling. One live fleet at a time is unchanged.
- **D-126** settles every seat's model at launch. D-248 amends it: an added seat's model is settled at spawn, by the same rule.
- **D-123.** orch's brief names each worker's harness and model. An added seat must reach orch the same way (a roster update orch can read via `fleet roster`), never by rewriting orch's brief in place.
- A worker's teammate request is a normal `fleet send orch` message. No new path into the message log.

## Current state (verified 2026-12-22 — do not re-explore)

- `crates/fleetor-core/src/pane.rs:18` — `WORKER_SLOTS: [u8; 4] = [1, 2, 3, 4]`; `PaneId::roster(&[u8])` at `:77` already takes any count.
- `ui/src/fleet/types.ts:21` — `WORKER_SLOTS = [1, 2, 3, 4] as const`; read by 10 components (StartGate, TerminalGrid, TaskForm, TaskPage, MissionControl, useSeatPickers, …).
- `src-tauri/src/prompts.rs:121` — `live_workers: Vec<u8>`, set from live seats at `src-tauri/src/fleet.rs:1627`.
- `src-tauri/src/fleet.rs:1178` — `fleet_launch`.
- `crates/fleetor-core/src/brief.rs:42` — `VERBS: [&str; 9]`.
- Not verified: whether TerminalGrid's layout or any test assumes exactly four panes.

## Scope

**In:** default of three workers; editable count at the gate; ceiling; `fleet seat add` for orch; teammate request as a brief rule; Feed entry; any-count UI.

**Out:** removing seats mid-run; workers spawning seats directly; more than one fleet; cross-machine seats.

## Design sketch & open questions

Slices, each demoable end to end:

1. **Variable start.** Slots become a count (default 3, max = ceiling) in core and UI; gate edits it; grid lays out N panes.
2. **orch adds a seat.** `fleet seat add --reason`; spawn path reuses launch's per-seat spawn; roster update; Feed entry.
3. **Teammate request.** Worker brief: "need help → `fleet send orch` with what and why"; orch brief: when to add a seat vs reassign.
4. **Which model.** Added seat picks harness + model from the operator's available plans, by Scoreboard evidence (amends D-126; same rule the gate's pre-fill will use).

Open questions (recommended default first):

- **Ceiling default.** Fixed 8, editable at the gate. Later: derived from available plans.
- **Rate limits.** Seats on one plan share its limit; show the count per plan at the gate. No enforcement in this package.
- **Slot numbers.** Never reused within a run, so receipts and Scoreboard credit (D-161) stay unambiguous.
- **Reopen.** A reopen restores every seat the run ended with, added ones included (D-095).

## Session prompt

```
Implement WP-40 slice by slice. Read docs/roadmap/40-growing-fleet.md in full, then
building.md §1 and §9. Slice 1 first; checkpoint with the operator after each slice.
D-247 and D-248 record the design; amend them if the build differs. No live spend.
```

## Session exit checklist

- [x] D-247 and D-248 cited in commit subjects; how they landed is D-329.
- [x] Verb added: both prompt files + `VERBS` + clap enum + pinned tests in one commit.
- [x] `docs/fleet-comms-map.md` updated for the add-seat path.
- [x] This doc: status → landed, "How it landed" appended.
- [x] `00-index.md` status column updated — the last act of the session.

## How it landed (2026-12-23)

S2 owns the core seat model. S4 owns the gate's count control and the D-248 pick (`seat_pick::pick_seat` on #123). S5 owns the layout for any number of seats (`seats` in its slice 2a).

- **Seat model:** `FleetSeats.workers` takes 1 to `SEAT_CEILING` (8), and a fresh fleet has `DEFAULT_WORKERS` (3). Slots only append, so numbers never repeat and off seats keep theirs. `WORKER_SLOTS` now serves archive readers only.
- **`fleet seat add --reason "…" [--asked-by N]`** is the tenth verb (moved with both briefs, `VERBS`, clap and the pinned tests). The hub refuses it from anyone but orch and without a reason; the app refuses it at the ceiling. The hub logs `seat-added` only once the app holds the seat, and answers `recorded worker-N` (D-329).
- **Spawn:** an added seat spawns when the UI mounts its pane, through `spawn_pane`, so it gets its brief and waits (D-110) and `record_pane` records it for reopen. Reopen grows the seat list to cover every recorded worker. `BootSnapshot.seats` lists orch and the live workers for S5.
- **Feed:** one line per added seat — who added it, who asked, harness, model, reason.
- **Briefs:** orch adds a seat for parallel work or a worker's request, never to replace a stuck worker, and messages it first. A worker asks orch for a teammate and never spawns one.
- **Pick:** an added seat takes D-248's `pick_seat` over the Scoreboard rows and harnesses the gate read at launch; it copies the last live worker only when nothing is available (D-331).
- **Needs-you:** each added seat raises `seat:<pane>` with who added it, who asked, harness, model and reason (D-330).
- **Still S5's:** workers beyond worker-4 spawn once S5's seat list replaces the four fixed panes.
