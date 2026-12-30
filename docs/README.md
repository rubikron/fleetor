# docs/ — the index

The map a fresh session reads instead of launching explore agents. Every documentation change updates this file as its last act — a doc that isn't listed here doesn't exist.

## The taxonomy — five kinds of document, five homes

| Kind | Home | Mutability |
|---|---|---|
| **Root logs** — the constitution, the decision log, the front door | `building.md` · `decisions.md` · `README.md` (repo root) | building.md surgically; decisions.md **append-only entries**; README kept current |
| **As-built reference** — what the code does now | `docs/*.md` | updated in the same PR as the change it describes |
| **Measurement notes** — spike evidence, version-stamped | `docs/notes/` | append findings; **never rewritten** — where a note and a plan disagree, the note wins (building.md §4) |
| **Roadmap** — future work as executable work packages | `docs/roadmap/` | statuses move `not-started → landed`; "How it landed" appended at close |
| **Archive** — superseded systems and moments that passed | `docs/archive/` | banner-only edits; never edited below the banner, never deleted |

## As-built reference (`docs/`)

| File | The question it answers | Status |
|---|---|---|
| [`fleet-comms-map.md`](./fleet-comms-map.md) | How does a message travel from `fleet send` to a terminal? §8 is the code walk. | current |
| [`context-architecture.md`](./context-architecture.md) | *What* is a pane told, and who decided each piece? | current |
| [`context-injection-flow.md`](./context-injection-flow.md) | *When* does each piece of context arrive, and where does it land in the window? | current |
| [`runtime-layout.md`](./runtime-layout.md) | What lives under `~/.fleetor` and what bites? | current |
| [`developing.md`](./developing.md) | How do I run the dev loop, the zero-token run, the tests and the probes? | current |
| [`release-signing.md`](./release-signing.md) | How do I ship a Developer ID-signed, notarized DMG? (L1) | checklist, 2026-12 |
| [`ui-testing.md`](./ui-testing.md) | How do I verify a UI change against the spec, state by state, without stalling on permissions? (D-308) | protocol, 2026-12 |
| [`CLAUDE.template.md`](./CLAUDE.template.md) | What goes in a project's `CLAUDE.md` to make a session a collaborator rather than an executor? A template to copy. | template |

`prompts/README.md` (beside the prompt files, not here) is the account of the briefs themselves. The `ui/` frontend has no map yet — that is WP-10 on the roadmap.

## Measurement notes (`docs/notes/`)

Each is stamped with the Claude Code version it measured; re-measure on a CC update (the risk register names this).

| File | What it measured | Stamp |
|---|---|---|
| [`tui-spawn-notes.md`](./notes/tui-spawn-notes.md) | What an interactive `claude` pane needs before it reaches a prompt | CC 2.1.220 |
| [`system-prompt-notes.md`](./notes/system-prompt-notes.md) | What `--system-prompt` removes vs `--append-system-prompt` (D-043) | CC 2.1.223 |
| [`command-channel-notes.md`](./notes/command-channel-notes.md) | What a pasted `/clear` / `/compact` actually does — empty box, queued text, mid-turn (D-045) | CC 2.1.223 |
| [`context-gauge-notes.md`](./notes/context-gauge-notes.md) | The worker transcript path and usage schema the gauge reads (D-046) | CC 2.1.223 |
| [`peer-review-notes.md`](./notes/peer-review-notes.md) | Plain-git proof a peer can review a branch from its own worktree (D-048) | git only |
| [`fence-notes.md`](./notes/fence-notes.md) | What a private worker HOME stops, and the breakage catalogue (D-052); the Rust toolchain arms (D-069) | 2026-08-06; toolchain arms 2026-08-08 |
| [`blackboard-shakedown.md`](./notes/blackboard-shakedown.md) | The WP-09 live-run findings | **live log** — CC 2.1.223, ongoing |
| [`run-rotation-notes.md`](./notes/run-rotation-notes.md) | Which files an archived run has to take, measured against a crashed WAL (D-058) | 2026-08-07, SQLite/macOS 15 |
| [`orch-config-dir-notes.md`](./notes/orch-config-dir-notes.md) | Why a fleet-owned `CLAUDE_CONFIG_DIR` silently logs `orch` out, and the variable that keeps its login (D-062) | CC 2.1.224 |
| [`write-guardrail-notes.md`](./notes/write-guardrail-notes.md) | That a `PreToolUse` deny really stops `Bash`, and where a real build and a real commit actually write (D-065) | CC 2.1.224 |
| [`live-run-snapshot-notes.md`](./notes/live-run-snapshot-notes.md) | That a run still being written reads whole through a read-only connection, and that copying `state.db` alone loses it (D-066) — feature removed (D-092, D-094) | 2026-08-07, sqlite3 3.43.2 |
| [`critic-spike-notes.md`](./notes/critic-spike-notes.md) | Whether a judge with no answer key finds anything worth reading, and the prompt that became the Critic's brief (WP-20 D15) — feature removed (D-092) | 2026-09-02, archives CC 2.1.224 |
| [`codex-spike-notes.md`](./notes/codex-spike-notes.md) | What codex honours as a brief, what its sandbox refuses, and the one key that reaches the hub (C3, C5, C7, C22) — **re-runnable**: `examples/codex-spike/probe.py` | `codex-cli 0.153.4` |
| [`codex-ready-notes.md`](./notes/codex-ready-notes.md) | What signal means a codex pane reads input: its idle status OSC, not its header or a quiet window, measured on the product path (#108, D-236) | `codex-cli 0.167.0` |
| [`codex-clear-notes.md`](./notes/codex-clear-notes.md) | Whether the brief carried as `model_instructions_file` survives a `/clear` — yes, on both carriers; and what C22's "startup wait" actually was (C37) — **re-runnable**: `examples/codex-spike/probe_clear.py` | `codex-cli 0.153.4` |
| [`codex-c39-notes.md`](./notes/codex-c39-notes.md) | Whether `sqlite_home` and `log_dir` relocate codex's stores (C39, WP-29 gap 4): six stores do, the operator's `~/.codex` is untouched, and the thread store is created only on a turn, so the live reopen measures it. Resume flags re-read on 0.167.0. **Re-runnable**: `examples/codex-spike/c39_probe.py` | `codex-cli 0.167.0` |
| [`codex-trust-key-notes.md`](./notes/codex-trust-key-notes.md) | How codex resolves the project trust key — canonical cwd or git root, matched exactly; what a linked worktree resolves to; what an unseeded pane parks on (C34) — **re-runnable**: `examples/codex-spike/trust_probe.py` | `codex-cli 0.153.4` |
| [`codex-usage-notes.md`](./notes/codex-usage-notes.md) | Whether per-turn token usage is in codex's thread store — **no**; where the vendor does write it, and the window it reports being 5% under its own catalog (C61) — **re-runnable, and the one probe that spends real money**: `examples/codex-spike/usage_probe.py` | `codex-cli 0.153.4` |
| [`reopen-live-notes.md`](./notes/reopen-live-notes.md) | A mixed Claude Code, codex and opencode fleet reopened live: every seat resumed its own session and remembered; the archive is clean; the codex guardrail holds after reopen (D-444, D-151, C39) | `2.1.358 (Claude Code)`, `codex-cli 0.167.0`, `opencode v2.2.5` |
| [`continue-e2e-notes.md`](./notes/continue-e2e-notes.md) | Continue end to end in a debug build with stand-in panes: Home card, Continue, History's Open and delete in place; the lineage-tasks bug it found (#173) | debug build, stand-in panes, 2026-12-24 |
| [`plan-usage-notes.md`](./notes/plan-usage-notes.md) | Where each harness exposes remaining plan usage: Claude Code status-line `rate_limits`, codex rollout `rate_limits`, nothing in opencode (D-304) | spike, 2026-12 |
| [`browser-access-notes.md`](./notes/browser-access-notes.md) | Whether a headless browser runs inside each harness sandbox: it does not, so only the per-run host allow-list ships (D-263, D-365) | spike, 2026-12 |
| [`first-turn-timing-notes.md`](./notes/first-turn-timing-notes.md) | App open to the first agent turn: about 11 s of machine time; and the run-limit halt verified live (WP-43) | measurement, 2026-12 |
| [`reopen-spike-notes.md`](./notes/reopen-spike-notes.md) | Whether a past run's panes can be reopened from local logs — **neither vendor forks on resume**; Claude Code's id is its filename; codex's cwd picker is cwd-*dependent*, correcting a carried claim (WP-27, R3/R4/R6) — re-runnable: `examples/reopen-spike/probe.py` | `2.1.263 (Claude Code)`, `codex-cli 0.153.4` |
| [`opencode-spike-notes.md`](./notes/opencode-spike-notes.md) | What an opencode seat needs: config-only model and agent, `--standalone`, config-dir layering, the v2 plugin shape (WP-32, D-140–D-145) — re-runnable, zero tokens: `examples/opencode-spike/tui_probe.py` | `opencode v2.2.5` |
| [`chat-view-notes.md`](./notes/chat-view-notes.md) | Reading Claude Code, codex and opencode transcripts live for the Chat view: where, format, lag, waiting states (WP-44, D-255) | CC 2.1.358, codex 0.167.0, opencode 2.2.5 |
| [`design/wp-43/`](./notes/design/wp-43/) | The first screen and its "change" sheet as built beside the mockups: `built-first.png`, `built-first-light.png` and `prototype-first.png` (S1's hi-fi, D-305); `built-sheet.png`; `built-sheet-8.png` and `built-sheet-8-light.png` (the stepper at the ceiling, D-247) beside `mockup-sheet.png` (WP-43); `built-first-names.png` (the real app, harness display names) | screenshots, 2026-12 |
| [`design/wp-44/`](./notes/design/wp-44/) | The running screen as built beside the prototype: `built-run.png`, `prototype-run.png`, `built-seat.png`, `prototype-seat.png` and their `-light` twins `built-run-light.png`, `prototype-run-light.png`, `built-seat-light.png`, `prototype-seat-light.png`; `built-run-grown.png` (six workers, D-247); `built-run-overlap.png` (overlap tags and a plan limit, D-265, D-385); codex and opencode chat: `built-seat-codex.png`, `built-seat-codex-light.png`, `built-seat-opencode.png`, `built-seat-opencode-light.png`; `built-seat-viewer.png` (the worktree viewer, D-264) and `built-run-order.png` (the order before approval, WP-42); the focused composer before and after its ring went to an ink border: `composer-before.png`, `composer-after.png`, `composer-before-light.png`, `composer-after-light.png`, `composer-feed-before.png`, `composer-feed-after.png`, `composer-feed-before-light.png`, `composer-feed-after-light.png`; a seat waiting on a permission dialog (D-453): `permission-run.png`, `permission-run-light.png`, `permission-seat.png`, `permission-seat-light.png`; the S1 sweep fixes: seat names, the wordmark, the Stop card and a reload that reattaches (D-454): `sweep-run.png`, `sweep-run-light.png`, `sweep-stop.png`, `sweep-stop-light.png`, `sweep-reload.png`, `sweep-reload-light.png`, and the rail before any run, `sweep-norun.png`, `sweep-norun-light.png` (WP-44, D-305, D-384) | screenshots, 2026-12 |
| [`design/d486/`](./notes/design/d486/) | A seat showing a harness dialog in Needs you (D-485, D-486, D-487): `dialog-row.png`, `dialog-row-light.png`; the permission row with the same refusal clause: `permission-row.png`, `permission-row-light.png` | screenshots, 2026-12 |
| [`design/d488/`](./notes/design/d488/) | New fleet with the vendors' logos (D-488): `orch-menu.png`, `orch-menu-light.png`, `advanced.png`, `advanced-light.png`; a seat's terminal text (D-489): `terminal.png`, `terminal-light.png` | screenshots, 2026-12 |
| [`design/d491/`](./notes/design/d491/) | A fleet's row under the pointer (D-490): `row-hover.png`, `row-hover-light.png`; a reopen's steps (D-491): `reopening.png`, `reopening-light.png` | screenshots, 2026-12 |
| [`design/d493/`](./notes/design/d493/) | A new document beside the chat (D-493): `opened.png`, `opened-light.png`; filling the app and in a window of its own (D-494): `full.png`, `full-light.png`, `window.png`; New fleet with no time limit (D-492): `no-time-limit.png`, `no-time-limit-light.png` | screenshots, 2026-12 |
| [`design/d495/`](./notes/design/d495/) | The Scoreboard with the current run's tokens, one seat unread (D-495): `tokens.png`, `tokens-light.png` |
| [`design/d506/`](./notes/design/d506/) | The Fleet tab (D-499): `fleet-map.png`, `fleet-map-light.png`, `fleet-timeline.png`, `fleet-timeline-light.png`; the order and a Markdown file edited in place (D-502, D-503): `order-draft.png`, `order-draft-light.png`, `order-approved.png`, `order-approved-light.png`, `markdown-edit.png`, `markdown-edit-light.png`; New fleet in any folder (D-504): `newfleet-norepo.png`, `newfleet-norepo-light.png`, `newfleet-part.png`, `newfleet-part-light.png`; the name in blocks, sidebar at 200 px (D-506): `sidebar-narrow.png`, `sidebar-narrow-light.png` | screenshots, 2026-12 |
| [`design/d507/`](./notes/design/d507/) | Orch picks the workers (D-507, D-508): `mockup.html`; the order listing them: `order-workers.png`, `order-workers-light.png` | mockup and screenshots, 2026-12 |
| [`design/d510/`](./notes/design/d510/) | Ask cards, a stuck orch, plan limits and the network switch: `mockup.html`; the Map mid-message (D-514): `map.png`, `map-light.png` | mockup and screenshots, 2026-12 |
| [`design/wp-43/`](./notes/design/wp-43/) | The first screen and its "change" sheet as built beside the mockups: `built-first.png`, `built-first-light.png` and `prototype-first.png` (S1's hi-fi, D-305); `built-sheet.png`; `built-sheet-8.png` and `built-sheet-8-light.png` (the stepper at the ceiling, D-247) beside `mockup-sheet.png` (WP-43) | screenshots, 2026-12 |
| [`design/wp-45/`](./notes/design/wp-45/) | The after-run review as built beside the prototype: `built-review.png`, `built-review-lineage.png` (a reopened goal's newest sitting, D-407), `prototype-review.png`, `built-standing-land.png` (a standing order being made and a refused Land), `prototype-land.png`; Land refusals with Check again: `built-land-hook.png`, `built-land-moved.png`, `built-land-in-the-way.png` (WP-45, D-305, D-401, D-406) | screenshots, 2026-12 |
| [`codex-hook-trust-notes.md`](./notes/codex-hook-trust-notes.md) | Whether a hook delivered with `-c hooks.PreToolUse=[…]` fires without a trust record, which decided the codex write-guardrail fix (C46, C48) — **re-runnable**: `examples/codex-spike/hook_probe.py` | `codex-cli 0.153.4` |
| [`plan-worker-notes.md`](./notes/plan-worker-notes.md) | Why a plan-backed worker cannot authenticate from inside the Fence (WP-25 #49) — **re-runnable**: `examples/plan-worker-spike/` | `2.1.263 (Claude Code)` |
| [`cursor-spike-notes.md`](./notes/cursor-spike-notes.md) | Where cursor keeps its login (keychain only), that `CURSOR_CONFIG_DIR` relocates config and keeps it, the trust gate and `--trust`, the chat and process layout (D-128) — **re-runnable**: `examples/cursor-spike/tui_probe.py` | `cursor-agent 2026.10.22-27dcf5f` |
| [`live-baseline.md`](./notes/live-baseline.md) | The checks a new harness must pass in a running fleet — message, commit, guardrail refusals, clean repo, clear/compact/resume — with results per harness | checklist; cursor-agent 2026.10.22-27dcf5f |
| [`test-mode-notes.md`](./notes/test-mode-notes.md) | Whether a Tauri window on macOS can get its own `localStorage` — `data_store_identifier` yes, `data_directory` no (D-220) | macOS 27.0.1, Tauri 2.11.5 |
| [`fleetor-working-loop.html`](./notes/fleetor-working-loop.html) | The working-loop design and its UI mockups, which the Tasks screens and the cards follow (D-119–D-121) | mockup, 2026-10 |
| [`design/live-fleet/`](./notes/design/live-fleet/) | The approved design of the Fleet view, its Map and Timeline on a sample run: `index.html`, `run.js`, `drafts.js`, `app.js`, `style.css`; open `index.html?draft=a\|b&theme=dark\|light&t=45&paused=1` (D-499) | mockup, 2026-12 |
| [`wp-36-mockup.html`](./notes/wp-36-mockup.html) | The read-only Integration view: populated, empty, loading, unavailable, error and non-git states (WP-36, slices 1, 2, 4) | mockup, 2026-12 |
| [`wp-46-mockup.html`](./notes/wp-46-mockup.html) | WP-46 Continue: Home's last-run card and its states, the unsent draft after Continue, and the lineage delete confirm (D-445, D-446) | mockup, 2026-12 |
| [`wp-41-mockup.html`](./notes/wp-41-mockup.html) | WP-41 open fleet protocol: decisions, a worker's loop, verb surface, ink-only strip, task page, Integration and Scoreboard (D-320..D-328) | mockup, 2026-12 |
| [`wp-43-mockup.html`](./notes/wp-43-mockup.html) | The goal-first first screen: folder, fleet line and Start; the "change" panel, the no-CLI state, the landing on orch (WP-43, D-360, D-362) | mockup, 2026-12 |
| [`redesign-mockup.html`](./notes/redesign-mockup.html) | Tasks (Now, By goal, task page), Integration and Scoreboard redesigned for reading, plus the gate's seat hint (WP-38, D-200–D-207) | mockup, 2026-12 |
| [`redesign-mockup-critique.md`](./notes/redesign-mockup-critique.md) | The design critique behind the mockup's second draft, with the style departures that need sign-off (WP-38) | critique, 2026-12 |
| [`team-evaluation-research.md`](./notes/team-evaluation-research.md) | What to measure when choosing seat models: metrics, small-sample rule, difficulty, what to avoid (WP-38, D-205) | research, 2026-12 |
| [`wp-35-mockup.html`](./notes/wp-35-mockup.html) | The WP-35 attention words on cards, heads and the sidebar, every state, and the questions it raises | mockup, 2026-12 |
| [`wp-44-mockup.html`](./notes/wp-44-mockup.html) | The running screen: shell, overview (needs-you, activity lanes, block tiles, seat rows), sheets, chat sketch and Stop fleet (WP-44, D-381, D-382) | mockup, 2026-12 |
| [`wp-45-mockup.html`](./notes/wp-45-mockup.html) | The after-run review's behaviour: the order, order against outcome, outcome and process, findings and standing orders, every Land state (WP-45, D-403, D-404) | mockup, 2026-12 |
| [`needs-you.md`](./notes/needs-you.md) | Launch contract 2: the needs-you item, its kinds and keys, the log and the producer API (WP-44, D-380) | contract, 2026-12 |
| [`wp-34-mockup.html`](./notes/wp-34-mockup.html) | The WP-34 Scoreboard mockup: eight screens, every state, and the questions it raises | mockup, 2026-12 |
| [`orchestration-flow.html`](./notes/orchestration-flow.html) | A run from launch to handoff: what each brief asks for at each step, what the code enforces, and the gaps between them (D-497) | current, 2026-12 |
| [`order-schema.md`](./notes/order-schema.md) | The order's fields, syntax and verb: launch contract 1 for S4–S7 (WP-42, D-340–D-344) | contract, 2026-12 |
| [`wp-42-mockup.html`](./notes/wp-42-mockup.html) | The order panel (drafting, small fix, pending amendment, Shelve) and the worktree viewer (WP-42, D-345) | mockup, 2026-12 |
| [`viewer-sandbox-notes.md`](./notes/viewer-sandbox-notes.md) | A sandboxed `srcdoc` frame blocks app access but not the network; the prepended CSP tag blocks the network (WP-42, D-264) | WebKit, Safari 27.0.1 |
| [`design/brief.md`](./notes/design/brief.md) | The launch design brief: the user, each screen's jobs, the principles and constraints (D-258) | brief, 2026-12 |
| [`design/wireframes.html`](./notes/design/wireframes.html) | Greyscale layout of the five launch screens and the drill-in sheet, agreed with their owners | wireframes, 2026-12 |
| [`design/style-tiles.html`](./notes/design/style-tiles.html) | The three visual directions the operator picked from (D-302) | style tiles, 2026-12 |
| [`design/prototype.html`](./notes/design/prototype.html) | Every launch screen and state in dark and light, resizable and clickable; the visual spec (D-307) | hi-fi, 2026-12 |
| [`design/review-brief.md`](./notes/design/review-brief.md) | What a design-review agent checks in a UI PR, and how it reports (D-308) | brief, 2026-12 |
| [`design/receipt-card.html`](./notes/design/receipt-card.html) | The shareable task and run receipt cards and their rules (L12) | design, 2026-12 |
| [`design/fleet-messages-mockup.html`](./notes/design/fleet-messages-mockup.html) | Seats' messages in a chat: outlined cards, fact rows, folded bursts, against the old bubbles (D-317) | mockup, 2026-12 |
| [`checkpoint-2026-12-05.html`](./notes/checkpoint-2026-12-05.html) | Release checkpoint: problems solved, harness parity, beta and public blockers, security issues, roadmap state (D-227, D-228) | snapshot, 2026-12-05 |
| [`beta-stress-test.md`](./notes/beta-stress-test.md) | What to break before the first beta tester: core loop, harness parity, safety, resilience, views | checklist, 2026-12-05 |
| [`sandbox-spike-notes.md`](./notes/sandbox-spike-notes.md) | Whether a macOS profile around a worker can block its keychain read and limit hosts (D-228, #92) | macOS 27.0.1, CC 2.1.337 |
| [`cursor-opencode-sandbox-notes.md`](./notes/cursor-opencode-sandbox-notes.md) | opencode has no command sandbox; fleetor's seatbelt profile around each shell call blocks #92 and keeps the fleet socket; cursor's helper measured before cursor was dropped (D-239) | opencode v2.2.5 |
| [`scoreboard-notes.md`](./notes/scoreboard-notes.md) | What each vendor writes about spend, that Claude Code's cost-state is cumulative across reopens, and the measured cold-open time over every archive (WP-34, D-163–D-166) | 2026-12 |

## Roadmap (`docs/roadmap/`)

[`00-index.md`](./roadmap/00-index.md) is the hub: package table with statuses, dependency graph, contention warning, standing tensions. To file new work: copy [`TEMPLATE.md`](./roadmap/TEMPLATE.md) to the next zero-padded number, fill it in, add a row and a graph edge to `00-index.md`. Statuses in the index move **as the last act of the session that lands a package**.

[`12-self-improving-loop.md`](./roadmap/12-self-improving-loop.md) is an **arc doc**, not a
package: it carries the self-improvement design (both flow diagrams, the hiding model, the
four invariant arguments) and files WP-13..19, each written from `TEMPLATE.md` when picked
up. The rewind harness it names lives in a separate repo by design.

[`17-write-guardrail.md`](./roadmap/17-write-guardrail.md) landed the write guardrail
(D-065) and is also its as-built record: the per-pane roots, the `PreToolUse` hook that
enforces them, what it deliberately does not stop, and why narrowing auto-approve does not
trip Tier 1.7. It blocks any improve run.

[`13-done-verb.md`](./roadmap/13-done-verb.md) landed the ninth `fleet` verb (D-064):
`fleet handoff`, by which `orch` declares the confirmed goal met. The message path's
account of it is [`fleet-comms-map.md`](./fleet-comms-map.md) §3e; the package doc carries
why the verb is not called `done`, why it answers `recorded`, and the nine places a verb
list is written down.

`roadmap/source/` is the raw upstream material — the operator's vision-tenets essay (`vision_tenets.md`; the shipped copy is `prompts/vision-tenets.md`, D-056) and the "Autonomy Designs" catalogue (`fleetor-autonomy.html` and `fleetor-autonomy-plain.html` — two renders of one document).

## Archive (`docs/archive/`)

Kept as the record behind decisions still in force, or as handoffs that were acted on — never as a description of the code. Each opens with a banner saying what superseded it.

| File | What it was |
|---|---|
| `handoff.md` | The pre-pivot headless architecture (MCP shim, supervisor, ticket board) — all deleted by D-030 |
| `phase2-spikes.md` | MCP-handshake and Stop-hook spikes; both mechanisms deleted (D-030), D-014 survives |
| `phase0-report.md` + `phase0-report.json` | DeepSeek Flash tool-call fidelity through headless CC — historical; workers now run the operator's own login (D-118) |
| `tui-pivot-plan.md` | The executed pivot plan, Phases 0–6, deviations recorded inline |
| `MORNING-HANDOFF.md` | The overnight Blackboard build's handoff to the operator |
| `OVERNIGHT-QUESTIONS.md` | Q-1..Q-4 — unattended judgment calls, all closed by measurement |
| `prompt-budget-menu.md` | Six costed prompt-cut candidates; overtaken by D-054/D-056 |
| `15-evaluator-window.md` | WP-15, the evaluator — removed by D-092 |
| `16-dev-mode.md` | WP-16, dev mode — removed by D-094 |
| `21-the-critic-interviews.md` | WP-21, the Critic's interview gate — removed by D-092 |

## Adding or updating a doc

1. Decide its kind from the taxonomy table — that decides its home.
2. Notes are new files (`docs/notes/<topic>-notes.md`, version-stamped); as-built docs are edited in place, in the same PR as the code change; roadmap items come from `TEMPLATE.md`.
3. A doc that stops being true is **archived, not fixed**: move it to `docs/archive/`, add the banner (what superseded it, where current truth lives), repoint every live reference.
4. Add or update this file's row for it. Last act, every time.

Never write the same fact in two places — link to its canonical home instead. The stale-budget-numbers episode (one measurement quoted in four docs, three of them wrong within a day) is why.

## Warnings

- `.claude/worktrees/*` may contain stale checkouts of this repo — grep hits under it are old copies, not the live docs.
- `docs/CLAUDE.template.md` is the operator's own untracked file. Never edit, move, or commit it.
