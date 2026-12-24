# WP-41 — Open fleet protocol: mentor orch, self-claim, receipts only

status: landed size: L
depends-on: — blocks: 42, 43, 45 (prompt sections), 40 (next in this slot), S7's tuning loop
brief-cost: net negative expected (review rules removed; claim, backbrief and owner rules added). Measure, don't guess (D-053).
session: S2 in [launch-sessions.md](launch-sessions.md)

## Outcome

The fleet works like an open team, not a chain of command. Orch captures the operator's ideas and mentors; workers claim blocks, broadcast a backbrief and split the work themselves. Peer review is gone; a `fleet done` receipt is the one proof, and the task board is a tool agents use and the operator reads, never a gate.

## Performance criteria

### Technical

- [x] `--reviewer`, `fleet task review` and met / not-met verdicts are removed from the CLI, `VERBS`, the clap enum, the hub and the prompts, with pinned tests updated in the same commit.
- [x] `fleet task post` requires only `--outcome`; criteria, check and kill criterion (`--kill`, D-259) are optional. A block records its owner as the seat that claimed it.
- [x] Workers can claim a block (`fleet task take` or the existing take-up path, whichever exists; verify) and the board shows the owner.
- [x] Scoreboard "accepted" = the latest receipt passed and its commit is merged (D-253, D-184). `crates/fleetor-core/src/scoreboard.rs` tests updated; old runs with verdicts still load.
- [x] Stage strip is claimed › receipt › integration › trunk (`ui/src/fleet/stages.ts`, D-201, D-209 amended).
- [x] Integration view drops "waiting on review" (`ui/src/fleet/integration.ts`, `IntegrationView.tsx`, D-213 amended); a task page never shows verdict ticks (D-224 amended).
- [x] `prompts/orch.md` and `prompts/worker.md` rewritten: orch as mentor (D-252); workers claim, broadcast one backbrief before editing (goal, approach, files, out of scope), may message the operator directly, may ask a peer to look as an ordinary message. Marked sections `order`, `scout`, `limits` exist for S3 and S4 (first commit). *(Landed as `order`, `limits`, `diagrams`; scout went with scout mode, D-327, D-361.)*
- [x] `cargo test`, `cargo clippy -D warnings`, frontend build all green (D-124).

- [x] Overlap data (D-265): a claim and a backbrief declare the files a worker expects to touch; the board stores them. A query verb (working name `fleet overlap`) lets any agent see who else touches those files, on its own initiative. The app never messages agents about overlap (D-110).
- [x] Diagram rule in both briefs (D-264): diagrams are self-contained HTML files saved in the worktree (no Mermaid, no external scripts or fonts), named so the viewer lists them.

### Semantic

- [x] Read as a worker: nothing in the brief tells you to wait for orch's assignment or a reviewer's verdict.
- [x] Read as the operator: the board still tells you who owns what and what has a receipt.

### Then, in the same slot: WP-40

- [x] Once this package lands, build [WP-40](40-growing-fleet.md) as written (D-247, D-248, D-267): orch adds a seat with `fleet seat add --reason` up to the ceiling; a worker asks orch, never spawns; reopen restores every seat. Seat auto-fill at Start (D-248) is S4's; coordinate on the shared seat model.

## Invariant guardrails

- Nothing may delay, refuse or reorder a message (README, D-034). Claiming is a board event, not a gate on messages.
- D-110: no new verb may wake an agent.
- Removing verdicts must not break archived runs: they are history; readers ignore unknown events rather than fail.

## Current state (partially verified 2026-12-23 — re-verify anchors first)

- Review in briefs: `prompts/worker.md:52-67`, `prompts/orch.md:70` (`--reviewer` on post), `:95-109` (review and merge).
- Reviewer code: `crates/fleetor-core/src/task.rs`, `crates/fleetor-cli/src/main.rs`, `crates/fleetor-server/src/hub.rs`, `crates/fleetor-core/src/brief.rs`, `crates/fleetor-cli/src/done.rs`, `crates/fleetor-core/src/wire.rs`; tests `crates/fleetor-server/tests/task_board.rs`.
- Scoreboard verdict logic: `crates/fleetor-core/src/scoreboard.rs` (e.g. `reopen` at :531).

## Scope

**In:** verbs, hub, board model, Scoreboard accepted, stage strip, Integration states, task page, both briefs, overlap data and query verb, the diagram brief rule.

**Out:** the order (WP-42), scout mode and limits enforcement (WP-43), UI layout (WP-44). Don't add new review-like structure under another name.

## Design sketch & open questions

- Claim verb: reuse what exists if a take-up path is already on the board; else add `fleet task take <n>`. Recommended: reuse.
- Old verdict events: keep the parser, drop the producers.
- Owner field: derived from the claim event, not a separate write.

## Session prompt

```
You are S2 of eight parallel launch sessions. Read in full: CLAUDE.md, building.md §1 and §9, docs/roadmap/launch-sessions.md, this doc (docs/roadmap/41-open-fleet-protocol.md), and decisions D-252, D-253, D-259, D-264, D-265, D-267. When this package lands, continue with docs/roadmap/40-growing-fleet.md in the same session. Work in your own git worktree and branch; use FLEETOR_TEST_ROOT=~/harness/.fleetor-roots/<worktree>.
First commit: add the marked prompt sections (order, scout, limits) so S3 and S4 can start. Then work in checkpoints, surfacing each to the operator. Any default that moves gets a decision file. Finish with the exit checklist.
```

## Session exit checklist

- [x] Decision file for every default that moved; D-numbers in commit subjects.
- [x] Verb changes: both prompt files + `VERBS` + clap enum + pinned tests in one commit.
- [x] `docs/fleet-comms-map.md` updated for anything on the message path.
- [x] This doc: status → landed, "How it landed" appended; `00-index.md` row updated last.

## How it landed (2026-12-23)

Built as planned except where the operator moved a default during the session. Each change has its own decision file:

- **Claim** is `fleet task take <n> --files … --approach … [--out …]`: it records the owner and declared files and broadcasts one backbrief (D-322). The overlap query is `fleet task overlap` under `task`, so `VERBS` stays at nine.
- **The board is visibility, not an enforcer** (D-323). It refuses only what breaks its shape or the operator's records. `--to` is gone, and post needs only `--outcome`; `--kill` and `release --kill` are added (D-320).
- **Integration:** workers never merge. A worker tags the task `integrate` and asks orch, and orch merges (D-326). A spike showed two concurrent merges into one worktree left it dirty in 17 of 20 runs, so a single merger replaced the planned worker-run `fleet merge`.
- **Action tags** on comments, with an open vocabulary and `fleet task tags` (D-324). This is the operator's addition.
- **Receipts:** `fleet done` sends orch one line, and the tail stays on the task (D-321).
- **Accepted** = the latest receipt passed and its commit is in integration or trunk; a task with nothing to merge counts on its receipt (D-325). Every review measure is gone, and old `reviewed` entries parse and count toward nothing.
- **UI:** the strip, Integration and task page are ink only (D-328, D-258). Marked sections are order, limits and diagrams; scout went with scout mode (D-327, D-361). The diagram rule is static HTML, CSS and SVG with no JavaScript (D-347).
- **Brief size:** orch +36 bytes, worker −96. Without the new diagram rule, −154 and −277.
- **After S4 and S5 merged:** accepted reads integration in fLeetor's clone and trunk in the operator's folder (D-325, D-362). A release whose kill criterion tripped raises needs-you `kill:<task>`, and taking the task again withdraws it (D-330).
- **Tests:** five src-tauri tests fail identically on master (vendor binaries, test-root layout) and are not from this package.

Plan and screens: [`docs/notes/wp-41-mockup.html`](../notes/wp-41-mockup.html).
