# Decision Index

> Standing defaults (Tier 2, as of project start) — from the top of the original `decisions.md`:
> Append-only. One entry per changed Tier-2 default (see building.md §1). Three lines each: what changed, why the default lost, what would reverse it. Tier-1 changes don't belong here — those go through max.
>
> *[historical — pre-pivot. Most of these died with D-030; the living Tier 2 list is building.md §1.]* Worker count 4 · rusqlite/WAL · report schema per handoff §4 · gate retry cap 3 · 60% context checkpoint · fluid roles with home areas · React + Vite UI · MCP tool names per handoff §4 · `~/.fleetor/<repo-key>/` layout · macOS-first · warm two-accent theme (coral attention / gold awareness, no blue).

Note: D-005 is referenced elsewhere in this file (e.g. D-009, D-011) but has no `## D-005` heading of its own in the source, so it has no entry here.

| ID | Phase | Status | Title |
|----|-------|--------|-------|
| [D-001](D-001.md) | meta | alive | Working name: fleetor |
| [D-002](D-002.md) | 0 | superseded by D-118 | DeepSeek reached via Anthropic-compatible endpoint, not LiteLLM |
| [D-003](D-003.md) | 0 | alive | Workers run under an isolated `CLAUDE_CONFIG_DIR` |
| [D-004](D-004.md) | meta | amended by D-118 | `total_cost_usd` ignored; cost computed from token counts |
| [D-006](D-006.md) | 0.5 | alive | Phase 0.5 pty spike: PASS (GO); no companion-window fallback |
| [D-007](D-007.md) | 4 | alive | Spike shell: standalone `src-tauri` package, plain-TS frontend |
| [D-008](D-008.md) | 1 | alive | Phase 1 report ingested from a transcript block, not MCP |
| [D-009](D-009.md) | 1 | alive | Phase 1 crates: added `fleetor-core`, `fleetor-db`, `fleetor-server` |
| [D-010](D-010.md) | meta | alive | Assign-first: don't gate the first stdin write on the `init` event |
| [D-011](D-011.md) | 2 | alive | Phase 2 adopts tokio for the socket + hub (D-005/D-009 deferral resolved) |
| [D-012](D-012.md) | meta | alive | New `Transport` seam lives in its own crate `fleetor-ipc`; wire types in `fleetor-core` |
| [D-013](D-013.md) | meta | alive | One socket, two faces; worker/lead op split enforced structurally |
| [D-014](D-014.md) | 2 | alive | Mid-turn mail framing: coordination, not commands (spike-derived) |
| [D-015](D-015.md) | 2 | reversed | Report-over-MCP and the idle/opportunistic delivery paths deferred within Phase 2 |
| [D-016](D-016.md) | 3 | reversed | Phase 3 quality loop is supervisor-level; report-over-MCP wired at the hub, primary in Phase 4 |
| [D-017](D-017.md) | 4 | alive | GateRunner seam takes config, not discovery; two retry caps default 3; `claim_file` carries the ticket |
| [D-018](D-018.md) | 4a | alive | Phase 4a fleet runner lives in `fleetor-server::runner`; sync supervisor bridged to the async hub via `spawn_blocking`; `WorkerSpec` carries the `AgentProcess` seam so fake and real share one path |
| [D-019](D-019.md) | 4b | alive | Phase 4b: report-over-MCP is the supervisor's primary done-signal; the sync↔async bridge is the shared event log; quality loop stays transcript-scrape; D-015 idle/piggyback deferred to 4c/4d |
| [D-020](D-020.md) | 4c | alive | Phase 4c: the live event bus is a `Store` decorator (`BroadcastStore`) in `fleetor-server`, not a new emit path; persist-then-publish; lag recovers from the DB |
| [D-021](D-021.md) | 4d | alive | Phase 4d: orchestrator-as-lead drives a *dynamic* fleet over the lead MCP face; the lead seat becomes external; `run_fleet` stays for the static path |
| [D-022](D-022.md) | 4e-1 | alive | Phase 4e-1: the fleet server is embedded in the Tauri backend and pushed to a React shell; a scripted `demo` stands in for the live fleet (no tokens) |
| [D-023](D-023.md) | 4e-1 | alive | Phase 4e-1 redesign pass: impeccable-critiqued de-slop, a live Fleet topology view, and resizable/collapsible panels |
| [D-024](D-024.md) | 4e-2 | alive | Phase 4e-2: the real `claude` lead drives a *dynamic* fleet from the pty; the worker factory is backend-selectable (fake→real); the `demo` stand-in is deleted; live spend stays behind a start gate |
| [D-025](D-025.md) | 4f | alive | Phase 4f: the lead can interrupt / restart a worker; the async→sync yank is a kill-by-pid over one `RunnerCommand` channel; a deliberate kill is `Interrupted`, not `Crashed` |
| [D-026](D-026.md) | 4g | alive | Phase 4g (D-015 reversal): the last two mail-delivery paths land — idle→stdin (supervisor) and opportunistic piggyback (shim); mail framing single-sourced in `fleetor-core` |
| [D-027](D-027.md) | 4h | alive | Phase 4h: the shell types worker→lead traffic into the orchestrator TUI (a free pump owns lead ingestion; the app owns the pty, so the "human owns stdin" limit doesn't bind) |
| [D-028](D-028.md) | 4i | reversed | Phase 4i: worker transcripts in the shell; worker stderr finally captured (was dropped), surfacing the reason a headless worker dies |
| [D-029](D-029.md) | 4i | reversed | Phase 4i: a persistent worker pool — 4 headless workers spawned idle at startup, messaged/broadcast by the orch; `session = ticket` relaxed to `session = worker` |
| [D-030](D-030.md) | meta | superseded | The 5-TUI messaging pivot: MCP and the headless supervision model are deleted; all five agents become live `claude` TUIs |
| [D-031](D-031.md) | 1 | alive | Phase 1: the pane contract lands additively alongside the headless one; delivery becomes request/response so the log can never claim a send that didn't happen |
| [D-032](D-032.md) | 1 | alive | Delivery-path audit: only a dead pane may refuse a message, and membership has exactly one source of truth |
| [D-033](D-033.md) | 1 | alive | A message body can escape the bracketed paste that carries it; framing now sanitizes at the pty boundary |
| [D-034](D-034.md) | meta | alive | Delivery is unbounded: every timeout, ceiling and success-heuristic removed from the message path |
| [D-035](D-035.md) | 2 | alive | Phase 2: the headless fleet is unwired from the app, and the socket half of messaging is proven |
| [D-036](D-036.md) | 3 | alive | Phase 3: the pane registry and the `fleet` CLI |
| [D-037](D-037.md) | 4 | alive | Phase 4: the shell becomes five terminals and a message record |
| [D-038](D-038.md) | 5 | alive | Phase 5: the deletion |
| [D-039](D-039.md) | meta | alive | concurrent messages to one pane: a serial writer that drains |
| [D-040](D-040.md) | 6 | alive | Phase 6 (part): the docs stop describing a system that does not exist |
| [D-041](D-041.md) | meta | alive | startup orphan sweep: the teardown that runs when teardown can't |
| [D-042](D-042.md) | meta | alive | the briefs stop being Rust and become `prompts/*.md` |
| [D-043](D-043.md) | meta | alive | the panes stop appending to Claude Code's system prompt and replace it |
| [D-044](D-044.md) | meta | alive | the orchestrator becomes a vision partner, and the workers get a culture |
| [D-045](D-045.md) | meta | alive | `fleet cmd`: a command channel that is not the message path |
| [D-046](D-046.md) | WP-04 | amended by D-125 | WP-04: the context gauge is `AppCommand::Roster`'s job, not a new channel; the window is our own 128k, not CC's 200k guess; the live gauge never estimates |
| [D-047](D-047.md) | WP-05 | amended by D-100, D-252, D-330, D-501 | WP-05: the task board is a fold over the event log, and the one arm that never reaches a terminal |
| [D-048](D-048.md) | WP-06 | alive | WP-06: the worktrees stay, because the object database was already shared |
| [D-049](D-049.md) | WP-06 | amended by D-108, D-252, D-253 | WP-06: the reviewer is named in the assignment message, not in a field on the block |
| [D-050](D-050.md) | WP-06 | alive | WP-06: `fleet done` runs the check locally, and its exit code still means delivery |
| [D-051](D-051.md) | WP-07 | amended by D-515 | WP-07: the operator is a name in the record, and `recorded` is one word rather than two |
| [D-052](D-052.md) | WP-08 | superseded | WP-08: the fence is `HOME`, seeded with one file, and the PATH leak it would have left open |
| [D-053](D-053.md) | WP-09 | reversed | WP-09 (budget half): the ledger closes, a Tier 2 cap is set slightly above measured reality, and a conservative prune recovers what little was left |
| [D-054](D-054.md) | meta | superseded by D-125 | the worker window is 500k, stated once, and Claude Code is told rather than left to guess |
| [D-055](D-055.md) | meta | alive | shakedown finding 1: purpose before implementation, said outright |
| [D-056](D-056.md) | meta | alive | the tenets go in as the operator wrote them, and orch finally gets the three attitudes |
| [D-057](D-057.md) | meta | alive | the docs get four homes, an index, and a root CLAUDE.md |
| [D-058](D-058.md) | WP-11 | alive | WP-11: a run is a database, rotated at start, and history is a directory of frozen files |
| [D-059](D-059.md) | meta | alive | the archive is written for an agent to read, and it takes the workers' transcripts with it |
| [D-060](D-060.md) | WP-12 | alive | the self-improving loop: an answer key the orchestrator cannot see, and a grader it cannot change |
| [D-061](D-061.md) | WP-16 | reversed | WP-16: dev mode is a key in the operator's config, not a webview preference |
| [D-062](D-062.md) | WP-14 | alive | WP-14: `orch` gets a config dir of its own, and D-059's named gap closes |
| [D-063](D-063.md) | WP-12 | reversed | the answer key is absent, not unobtainable, and a frozen grader is not enough |
| [D-064](D-064.md) | WP-13 | amended by D-103 | WP-13: the done verb is spelled `handoff`, it answers `recorded`, and the orch cap moves to 3,800 |
| [D-065](D-065.md) | WP-17 | alive | WP-17: the write guardrail is a `PreToolUse` hook, writes only, and its Bash half enforces stated intent |
| [D-066](D-066.md) | WP-15 | reversed | WP-15: the evaluator is a `PaneId` in no enumeration, its wake is a bus subscriber, and it reads the live run in place |
| [D-067](D-067.md) | meta | alive | worktrees namespaced by target repo |
| [D-068](D-068.md) | meta | alive | orch answers with `fleet reply`, including to names it does not know |
| [D-069](D-069.md) | meta | amended by D-480 | the Fence learns about rustup: both toolchain homes are the fleet's own |
| [D-070](D-070.md) | meta | alive | an improve run targets a clone, never the live checkout |
| [D-071](D-071.md) | meta | amended by D-099 | the target is fixed once a pane exists, and the backend is what says so |
| [D-072](D-072.md) | meta | alive | the layout and the host: a pane's bring-up is a function of values, not of the operator's machine |
| [D-073](D-073.md) | meta | amended by D-494 | the evaluator is a view in the rail, not a second window (supersedes the window half of D-066) |
| [D-074](D-074.md) | meta | alive | the evaluator is placed, dev mode is read through the layout, and the target is one cell |
| [D-075](D-075.md) | meta | amended by D-118 | the process-shaping module becomes an internal of placement, and the layout goes on the fleet |
| [D-076](D-076.md) | meta | reversed | the Critic: a fourth pane identity, a fifth brief, and a sixth finding category the spike earned |
| [D-077](D-077.md) | meta | alive | `fleet reply` refuses a recipient at parse, and the discriminator is the argv element rather than the first word |
| [D-078](D-078.md) | meta | alive | `fleet broadcast` refuses a recipient too, and the two message verbs move together |
| [D-079](D-079.md) | meta | reversed | the Critic gets a socket and a switch, and the switch is in the hub |
| [D-080](D-080.md) | meta | reversed | the Critic's brief learns the interview: a remit line, a third citation form, and testimony that can corroborate but never anchor |
| [D-081](D-081.md) | meta | alive | the vendor-binary tier is wired into the conformance suite, runs by default, and shouts when it skips |
| [D-082](D-082.md) | meta | alive | a fenced worker is handed `DISABLE_AUTOUPDATER=1`, because its private HOME had become four Claude Code installations nobody runs |
| [D-083](D-083.md) | meta | alive | the light/dark switch morphs every colour together, the way Mintaka's page turns dark, instead of snapping |
| [D-084](D-084.md) | meta | amended by D-504 | a target that is not a git repository is `git init`-ed when its first worker starts, instead of sharing one checkout |
| [D-085](D-085.md) | meta | alive | the last session is archived when the app opens, not only when the next fleet starts |
| [D-086](D-086.md) | WP-28 | alive | quitting the app archives the session; launch keeps archiving as the crash net |
| [D-087](D-087.md) | meta | alive | Claude Code first, codex after: the suite is finished on one harness before the second is made to match |
| [D-088](D-088.md) | meta | alive | pane terminals run at line-height 1.0, because a pane holds a TUI and a TUI draws boxes |
| [D-089](D-089.md) | WP-29 | alive | a reopened pane keeps the posture a fresh one gets, and checkpoint 15 now asserts it |
| [D-090](D-090.md) | WP-30 | alive | harness.rs becomes interface-only, and machine-probing joins the trait |
| [D-091](D-091.md) | meta | alive | the orchestrator seat spawns `--permission-mode auto` |
| [D-092](D-092.md) | meta | alive | the Critic and the Evaluator are removed from the product |
| [D-094](D-094.md) | meta | alive | dev mode and the live-run snapshot helpers are removed |
| [D-095](D-095.md) | WP-27 | amended by D-118, D-443 | a reopened run comes back on the harness, model and credential it recorded, not on what the gate holds |
| [D-096](D-096.md) | meta | alive | panes wake at once: `pty_spawn` leaves the main thread, and placement alone is one at a time |
| [D-097](D-097.md) | meta | alive | a pane's colour query is answered at the pty, by the registry, and xterm is told not to answer |
| [D-098](D-098.md) | meta | alive | the wake waits for quiet first, and presses only a pane that will not settle by itself |
| [D-099](D-099.md) | meta | alive | a new fleet and a reopen are one launch: tear down, stage the old run, fix seats and target at launch |
| [D-100](D-100.md) | S1 | alive | tasks live in a per-target store as chain entries; the run log's task event is read-only |
| [D-101](D-101.md) | S1 | alive | `fleet task post --goal` is a flag; a task names its goal with `--parent` |
| [D-102](D-102.md) | S1 | alive | the hub takes the task store through `Hub::with_tasks`; `Hub::new` is unchanged |
| [D-103](D-103.md) | S1 | alive | an edit replaces a whole field and keeps both texts; a comment changes nothing else; the briefs say task, not block |
| [D-104](D-104.md) | S1 | amended by D-117, D-121 | S1 wiring: the store sits under `targets/<slug>/`, the UI reads it through one snapshot command, and the operator writes through the hub |
| [D-105](D-105.md) | S2 | alive | a release is one chain entry with four required fields; the hub settles "where" and who it is on behalf of |
| [D-106](D-106.md) | S2 | amended by D-109 | the startup setting is one key in config.json, read through `{startup_tasks}`; an owner from another lineage reads as an earlier run |
| [D-107](D-107.md) | S3 | amended by D-122 | a receipt is a chain entry recorded after `fleet done` sends its message; the latest one tells a release where the work sits |
| [D-108](D-108.md) | S3 | amended by D-253 | the reviewer has its own rule, a verdict and a goal handoff are chain entries, and monitor flags are read off the chain in the UI |
| [D-109](D-109.md) | S2 | alive | a reopen follows the startup setting: its owners are told to continue, or the operator is asked first |
| [D-110](D-110.md) | meta | amended by D-513 | STANDING RULE: nothing starts an agent at launch — an agent acts only after a message someone sent it |
| [D-111](D-111.md) | S2 | alive | a reopened pane is given this launch's brief again; WP-27's rule R13 is reversed for the brief |
| [D-112](D-112.md) | meta | alive | the write guardrail does not treat a standard stream device as a write target |
| [D-113](D-113.md) | S4 | amended by D-121 | flag, remove, restore and attach are chain entries; `removed` is a fifth status set only by a removal; brief tripwire restated to 20,000 / 10,300 |
| [D-114](D-114.md) | S4 | alive | the release and remove forms offer to message the owner to stop; the not-taken-up clock ignores earlier-run owners |
| [D-115](D-115.md) | meta | alive | a codex worker in a linked worktree gets four git writable roots, never the whole `.git` |
| [D-116](D-116.md) | meta | alive | every codex pane is seeded with `model_context_window = 872000`, a constant; the operator's own value is kept |
| [D-117](D-117.md) | meta | alive | with no fleet running the Tasks view shows no tasks; the store is kept and returns with the next fleet on that target |
| [D-118](D-118.md) | meta | alive | the gate offers one credential: every worker seat runs the operator's login; slice 1 of removing the DeepSeek key path |
| [D-119](D-119.md) | meta | amended by D-208 | the UI is all SF Mono except agent prose (overriding the mockup's sans); the sidebar keeps its icons |
| [D-120](D-120.md) | meta | alive | orch and worker cards also on Home while a fleet is live; orch pinned atop the column; restyled to the mockup |
| [D-121](D-121.md) | meta | alive | the Tasks screens follow the mockups: Open/Closed/All tabs, a run filter, and a full task page |
| [D-122](D-122.md) | meta | alive | a receipt carries `tail`, the last lines of its check's output |
| [D-123](D-123.md) | meta | alive | orch's brief names each worker's harness and model for assigning by difficulty and intent; workers still aren't told (M25) |
| [D-124](D-124.md) | meta | alive | CI on macOS: fmt, clippy -D warnings, both suites, frontend build; guards G1–G4 follow |
| [D-125](D-125.md) | meta | alive | the gauge divides by the window Claude Code runs: 1M with no model, 200k for an unrecognised slug |
| [D-126](D-126.md) | meta | amended by D-488, D-508 | every seat's model is settled at launch, and Claude Code drops a slug it does not recognise |
| [D-127](D-127.md) | WP-30 | alive | the probe's facts are `MachineFacts { home, path }`; codex's probe still inherits `CODEX_HOME` |
| [D-128](D-128.md) | WP-24 | superseded by D-238 | a cursor worker runs on the operator's own HOME and central login; it gets no private HOME |
| [D-129](D-129.md) | WP-24 | superseded by D-238 | a cursor worker is contained by the write guardrail as Claude Code's PreToolUse hook in the worktree; every shell command is allowlisted |
| [D-130](D-130.md) | WP-24 | superseded by D-238 | a cursor worker's brief is a worktree rule appended under cursor's prompt (amends D-043); cursor takes worker seats only |
| [D-131](D-131.md) | WP-24 | amended by D-245 | a worker never inherits a variable whose name looks like a secret (TOKEN, SECRET, KEY, AUTH, …), whatever its harness |
| [D-140](D-140.md) | WP-32 | alive | an opencode seat runs on the operator's existing opencode providers and login; fleetor enforces no login |
| [D-141](D-141.md) | WP-32 | alive | the gate picks an opencode seat's model; it reaches the pane as `model` in `OPENCODE_CONFIG_CONTENT` |
| [D-142](D-142.md) | WP-32 | alive | an opencode pane is contained by a guardrail plugin calling `write_guardrail.py`, plus `external_directory: deny` |
| [D-143](D-143.md) | WP-32 | amended by D-146 | an opencode seat runs on the operator's real data dir; only its configuration is relocated |
| [D-144](D-144.md) | WP-32 | amended by D-149 | every opencode pane runs `--standalone --auto`; orch mirrors D-091 |
| [D-145](D-145.md) | WP-32 | alive | an opencode pane's brief is the prompt of a custom default agent `fleetor` |
| [D-146](D-146.md) | WP-32 | alive | an opencode seat's config dir is a snapshot of the operator's `opencode.json`; `OPENCODE_CONFIG` dropped (amends D-143) |
| [D-147](D-147.md) | WP-32 | alive | `Harness::pane_env` carries per-pane env; opencode's is `OPENCODE_CONFIG_CONTENT` with model, agent, deny rule |
| [D-148](D-148.md) | WP-32 | amended by D-151 | opencode registers in slices: slice 1 has no resume, gauge or archived transcript |
| [D-149](D-149.md) | WP-32 | alive | an opencode seat's posture is `permission` config read back by `debug agents`; `--auto` dropped (amends D-144) |
| [D-150](D-150.md) | WP-32 | alive | checkpoint 14 gains `first_run_gate`; opencode answers `false` and writes no trust record |
| [D-151](D-151.md) | WP-32 | alive | opencode slice 2 reads a plugin's own files (`sessions/<id>.jsonl`, `current.json`), never the operator's database (amends D-148) |
| [D-152](D-152.md) | WP-32 | alive | `/compact <what to keep>` is one bare `/compact` then a carry-forward message, every harness |
| [D-160](D-160.md) | WP-34 | amended by D-206 | the Scoreboard counts and shows ratios; it never grades, ranks or sums into a score |
| [D-161](D-161.md) | WP-34 | amended by D-253 | accepted work is a task whose last review is met after its last receipt, credited to the seat that last took it up |
| [D-162](D-162.md) | WP-34 | alive | a reopened run counts once per lineage, with per-run deltas on expand |
| [D-163](D-163.md) | WP-34 | amended by D-495 | the Scoreboard is derived on demand from existing files and persists nothing |
| [D-164](D-164.md) | WP-34 | alive | Harness::read_spend reads what the vendor wrote; Claude Code spend is cost-state, child minus parent per session, labelled list price at session end |
| [D-165](D-165.md) | WP-34 | amended by D-495 | spend columns stay separate per harness: codex shows tokens used, opencode its tokens, cursor unavailable |
| [D-166](D-166.md) | WP-34 | superseded by D-204 | the comparison groups by fleet composition and by goal; the goal view spreads tokens over task windows and shows no per-task price |
| [D-167](D-167.md) | WP-34 | alive | Tier 1.4 for the Scoreboard is pinned by a source tripwire and a byte-identical send test |
| [D-170](D-170.md) | WP-35 | amended by D-207 | attention is observation only: a pure fold in the shell, read on demand, UI only |
| [D-171](D-171.md) | WP-35 | alive | attention words are working, quiet, rate-limited, errored, exited; no signal renders nothing |
| [D-172](D-172.md) | WP-35 | alive | attention is polled every 3 s, by the UI and by the shell's dock watcher |
| [D-173](D-173.md) | WP-35 | alive | quiet means no paint for 30 s; QUIET_AFTER_MS is a named constant |
| [D-174](D-174.md) | WP-35 | alive | errored and rate-limited are read from the last turn of a Claude Code transcript |
| [D-175](D-175.md) | WP-35 | alive | a change into rate-limited, errored or exited bounces the dock once, with no new dependency |
| [D-176](D-176.md) | WP-35 | alive | needs-operator and the exit code are deferred: they need measured strings |
| [D-180](D-180.md) | WP-36 | amended by D-266 | the Integration view is read-only: orch keeps merging, the view writes nothing to any repo |
| [D-181](D-181.md) | WP-36 | alive | per-session integration branch and worktree deferred to WP-31; `fleet/integration` and the flat path stay |
| [D-182](D-182.md) | WP-36 | alive | trunk is the target's HEAD branch; main/master only for an unborn HEAD; detached shows unknown |
| [D-183](D-183.md) | WP-36 | alive | conflict prediction is `git merge-tree --write-tree` with objects quarantined outside the target |
| [D-184](D-184.md) | WP-36 | amended by D-328 | "merged" is tip-is-ancestor; "merged, no verdict" and "merged, no receipt" show in the Integration view only |
| [D-185](D-185.md) | WP-36 | alive | the Integration view refreshes on open and every 10 s, counts first then predictions; no watcher |
| [D-190](D-190.md) | WP-37 | alive | the install is the Tauri bundle finished in place: fleetor.app, `fleet` sidecar, ad-hoc signed, Apple Silicon only |
| [D-191](D-191.md) | WP-37 | alive | `smoke-bundle.sh` proves the built app launches and its `fleet` runs in a Finder-like environment; it cannot start a fleet |
| [D-192](D-192.md) | WP-37 | alive | a Finder launch resolves the login-shell PATH once in host discovery, for orch and the gate; static rungs gain opencode, cargo, npm-global |
| [D-193](D-193.md) | WP-37 | alive | a worker PATH gains only each harness binary's directory, equal to what a terminal launch gives it |
| [D-194](D-194.md) | WP-37 | amended by D-250 | first run is the existing start gate, no welcome screen; the all-not-installed state is render-tested |
| [D-195](D-195.md) | WP-37 | alive | the DMG is built with `hdiutil`, lands in `release/`, and is named by git short sha |
| [D-200](D-200.md) | WP-38 | alive | Tasks has two tabs, Now and By goal; Now is open tasks by latest activity, By goal is today's history view |
| [D-201](D-201.md) | WP-38 | amended by D-253 | a task's stage strip is claimed › receipt › review › integration › trunk; trunk lights when trunk contains the commit |
| [D-202](D-202.md) | WP-38 | alive | the task page timeline adds messages quoting the task, commits in its window, and a collapsed, approximate worker-actions line |
| [D-203](D-203.md) | WP-38 | alive | Integration leads with a readiness card for fleet/integration; incoming worker branches show one state word and a detail line |
| [D-204](D-204.md) | WP-38 | alive | the Scoreboard exists to choose seat models from evidence: a full screen plus a one-line hint beside each model picker at the gate |
| [D-205](D-205.md) | WP-38 | amended by D-211 | the Scoreboard's measures: seven columns, a drill-in, and a small-sample rule |
| [D-206](D-206.md) | WP-38 | alive | the Scoreboard sorts by one column at a time; rows under n = 5 stay below a divider (amends D-160) |
| [D-207](D-207.md) | WP-38 | alive | availability is measured: attention transitions are recorded per run in a sidecar attention.jsonl (amends D-170) |
| [D-208](D-208.md) | WP-38 | amended by D-258, D-307 | the redesign's look: sans for names, labels and prose; tinted status washes; green and gold as Scoreboard measures (amends D-119) |
| [D-209](D-209.md) | WP-38 | amended by D-253 | the stage strip reads git through one batched fleet_stage_git call, polled every 15 s while Tasks is open; green means a met review on the latest receipt |
| [D-210](D-210.md) | WP-38 | alive | a message quotes a task when #n is a whole token; a task's commit window runs from its owner's last take-up to done or dropped, or now |
| [D-211](D-211.md) | WP-38 | amended by D-253 | Scoreboard counting rules: only a worker's release is rework; an orch goal is met when its last status is done (amends D-205) |
| [D-212](D-212.md) | WP-38 | alive | Tasks · Now lists in-progress tasks; stale is strictly over 15 minutes; a receipt with no verdict after it gets a gold pill |
| [D-213](D-213.md) | WP-38 | amended by D-253 | an incoming branch's state: conflict > receipt stale > merged > nothing to land > waiting on review > ready; ready needs a clean prediction |
| [D-214](D-214.md) | WP-38 | alive | worker actions come from Harness::read_actions over the transcripts the spend reader already finds; one collapsed line per stretch, six calls when open |
| [D-215](D-215.md) | WP-38 | alive | Setups cost, interventions, time, sort and filters: spend follows the runs a seat was credited in; no-number cells sort last; archived lineages are cached in memory |
| [D-216](D-216.md) | WP-38 | alive | the gate hint keys on the slug a launch would record, reads the setups once when Home mounts, and never prints a cost that is not a price |
| [D-217](D-217.md) | WP-38 | alive | the drill-in's evidence rules: no per-task cost; survival and contradictions count only checkable commits; guardrail lines go to the newest lineage's seats |
| [D-218](D-218.md) | WP-38 | alive | a team is a run's recorded seats; its name lists orch then workers by count; Teams counts worker tasks and draws the overlap line between adjacent rows |
| [D-219](D-219.md) | WP-38 | alive | the attention record closes each pane with its last word; seat time ends at a pane's first exited line; availability's share is rate-limited plus errored over seat time |
| [D-220](D-220.md) | WP-39 | alive | test mode: `FLEETOR_TEST_ROOT` is the state root; panes never see it; webview storage and the integration path move too |
| [D-221](D-221.md) | WP-39 | amended by D-451 | `fleetor-shell --launch <spec.json>` sets target and seats, then the UI runs the Start button's own launch at boot |
| [D-222](D-222.md) | WP-39 | alive | a worker seat can be `off`: not spawned, skipped by the gate, not named in briefs; hub unchanged |
| [D-223](D-223.md) | WP-39 | amended by D-362 | orch's integration worktree path is rendered from `Layout` via `{integration}` |
| [D-224](D-224.md) | WP-38 | amended by D-253 | a met verdict ticks every criterion on the task page; a receipt shows its exit in a chip and never ticks |
| [D-225](D-225.md) | #90 | alive | fleetor stores no login token anywhere; a lost login is fixed by logging in from any terminal, never a fleetor pane |
| [D-226](D-226.md) | #90 | alive | every pane reaches the operator's existing login by link: Claude workers get a Keychains link in their private HOME, codex panes an auth.json link |
| [D-227](D-227.md) | release | amended by D-249 | release path: invite-only beta shared directly, then public download; repo stays public; all four harnesses ship |
| [D-228](D-228.md) | release | superseded by D-232 | every worker runs in a macOS sandbox profile blocking credential reads and limiting network to vendor hosts; spike first |
| [D-229](D-229.md) | release | superseded by D-234 | headline claim is value per dollar: cheaper team beats pricier solo on the same past tasks, hidden tests; design deferred |
| [D-230](D-230.md) | #95 | alive | fleetor refuses to `git init` HOME, its ancestors and its dot-directories, and keeps secret files out of the initial commit |
| [D-231](D-231.md) | #96 | alive | the fleet cargo bin is the worker PATH's last rung, and release builds drop the cwd-relative fleet rungs |
| [D-232](D-232.md) | release | amended by D-239 | #92 is closed per harness by its own command sandbox: Claude Code settings and a codex permission profile; cursor and opencode open |
| [D-233](D-233.md) | #92 | amended by D-263 | worker commands reach only package registries and their harness API host; `[fence] host` adds more; not github.com |
| [D-234](D-234.md) | release | amended by D-253, D-261 | headline is verification (proof, not self-report), backed by coordination across vendors; four draft selling points; software only (supersedes D-229) |
| [D-235](D-235.md) | #94 | alive | the hub binds each socket connection to the pane its process descends from; `Hello.pane` is only a claim; release builds refuse operator over the socket |
| [D-236](D-236.md) | #108 | alive | a codex pane is announced only after it emits its idle status OSC, not merely when it goes quiet; quiet without it is waited on, never pressed |
| [D-237](D-237.md) | #109 | alive | idle is a pane whose transcript says its last turn ended; it replaces working and quiet, and nothing else does (amends D-171) |
| [D-238](D-238.md) | release | alive | cursor is not a supported harness; fleetor ships Claude Code, codex and opencode (amends D-227; supersedes D-128, D-129, D-130) |
| [D-239](D-239.md) | #92 | alive | an opencode worker's shell calls run under fleetor's seatbelt profile, wrapped by the guardrail plugin; its only network is the fleet socket (amends D-232) |
| [D-240](D-240.md) | #96 | alive | each harness is launched by the absolute path discovery resolved, never by bare name; candidates inside the fleet root are skipped |
| [D-242](D-242.md) | release | alive | a codex worker runs commands without a login shell (`allow_login_shell = false`), so they keep the pane's PATH |
| [D-243](D-243.md) | release | alive | a Finder-launched app writes its stderr to `~/.fleetor/_shell/logs/fleetor.log` (0600, rotated at 2 MB), so testers have a log to send |
| [D-244](D-244.md) | #98 | alive | run archives are private (files 0600, directories 0700) and the transcript harvest never follows symlinks |
| [D-245](D-245.md) | #97 | alive | the env scrub is a deterrent, not a boundary (`ps -E` reads other processes' env); it also withholds `PGPASSWORD`, `MYSQL_PWD`, `OP_SESSION_*`, `BW_SESSION`, npm `authToken`, `*_PAT` and `DATABASE_URL` |
| [D-246](D-246.md) | #93 | alive | codex seeding writes into a private staging dir and renames it into place, so a swapped config dir cannot redirect it |
| [D-247](D-247.md) | WP-40 | amended by D-329, D-498 | a fleet starts with orch and three workers; orch adds seats mid-run up to a ceiling, and a worker asks orch for a teammate (amends D-099) |
| [D-248](D-248.md) | WP-40 | amended by D-329, D-507 | orch fills the seats from the operator's available plans, picking by Scoreboard evidence; the operator can override (amends D-126) |
| [D-249](D-249.md) | release | alive | launch is a public website and a public download; it happens when every launch goal is met, and the goal list is kept outside the repo |
| [D-250](D-250.md) | launch | amended by D-360, D-361 | the first screen is goal-first: a folder, "what are you taking on?", and Start, which launches orch and the workers in read-only scout mode |
| [D-251](D-251.md) | launch | amended by D-503 | ideation ends in a one-page order: the operator writes the intent, orch drafts the rest beside the conversation, and one approval switches the workers to building |
| [D-252](D-252.md) | launch | amended by D-501, D-515 | orch is a mentor, not a controller: it captures the operator's ideas and gives workers a starting point; workers claim blocks, broadcast a backbrief and split the work themselves |
| [D-253](D-253.md) | launch | amended by D-512 | peer review is removed; the task board is a tool for coordination and visibility; `fleet done` receipts are the one proof; accepted means the receipt passed and the commit merged |
| [D-254](D-254.md) | launch | alive | while a fleet runs, orch stays on the left and an overview fills the right: needs-you, goal progress, one row per seat; four actions |
| [D-255](D-255.md) | launch | superseded by D-484 | each pane gets a Chat | Terminal toggle; chat is rendered from the session's transcript and input still goes to the real TUI; agents never run headless |
| [D-256](D-256.md) | launch | alive | after a run, fleetor assembles a review the operator reads; accepted findings become standing orders carried into the next order |
| [D-257](D-257.md) | launch | amended by D-440, D-441 | a returning user lands on the last run; Continue reopens the same fleet, so codex and opencode reopen and per-session worktrees become launch blockers |
| [D-258](D-258.md) | launch | amended by D-384, D-307 | the visual direction keeps D-208's warm identity and adds layers: canvas, panels and sheets; colour and motion only mean needs-you; screens start as mockups |
| [D-259](D-259.md) | launch | amended by D-510 | every block has one owner and an optional kill criterion; hard limits on spend, time and attempts are enforced by the harness; the order states a predicted result |
| [D-260](D-260.md) | launch | alive | brief and orchestration changes are tuned on a private dev set with hidden tests, kept only if a held-out half improves, and frozen before any published measurement |
| [D-261](D-261.md) | release | alive | the headline is a swarm you talk to through one agent, backed by receipts; published numbers come only from a run fixed in advance and published whatever the result |
| [D-262](D-262.md) | release | alive | no signup at launch: the website downloads the app directly, and the app has no account |
| [D-263](D-263.md) | launch | amended by D-365 | network access is chosen at setup: the D-233 defaults plus hosts the operator adds, and optionally a browser tool for workers |
| [D-264](D-264.md) | launch | amended by D-347, D-502 | diagrams are self-contained HTML files in the worktree, shown beside the chat in a side-by-side viewer with the worktree's markdown; no Mermaid |
| [D-265](D-265.md) | launch | alive | a claim and a backbrief declare the files a worker expects to touch; overlaps show on the overview and agents can query them; the app never messages agents about overlap |
| [D-266](D-266.md) | launch | alive | the operator lands fleet/integration into trunk with one action from the review sheet, after the conflict prediction |
| [D-267](D-267.md) | launch | alive | the growing fleet is a launch goal: orch adds workers mid-run, built after the open-fleet protocol in the same session |
| [D-268](D-268.md) | launch | alive | CI runs off arm64 macOS: crates and shell on macos-15-intel, frontend on ubuntu-latest |
| [D-300](D-300.md) | launch | alive | design tokens are role names in ui/src/tokens.css; names land before values, so sessions code against them once |
| [D-301](D-301.md) | launch | alive | the app and website use system fonts only: SF Pro, SF Mono, and New York for the order's typeset accents |
| [D-302](D-302.md) | launch | amended by D-384, D-307 | the visual direction is IDE density on the warm palette, with the typeset look kept for the order; the rail collapses while a fleet runs and a status bar holds plan usage |
| [D-303](D-303.md) | launch | amended by D-500, D-506 | the wordmark is "fLeetor" typeset in ink: SF Pro semibold in the app, New York semibold allowed on the website hero; the icon stays |
| [D-304](D-304.md) | launch | alive | plan usage per harness is shown while a fleet runs: grey normally, gold near the limit, coral at the limit, where it also becomes a needs-you item |
| [D-305](D-305.md) | launch | amended by D-307 | the launch screens' look follows docs/notes/design/prototype.html; each screen's owner keeps its behaviour |
| [D-306](D-306.md) | launch | alive | the receipt card is drawn on a canvas in the webview and saved through the native dialog; it shows only recorded facts and ticks only accepted work |
| [D-307](D-307.md) | launch | amended by D-309, D-310, D-312, D-484 | the UI follows the approved restyle: three resizable columns, seats as tabs, a right panel over a bottom strip, New fleet as a dialog, a warm-tinted dark palette with a muted orange accent |
| [D-308](D-308.md) | launch | alive | a UI change is verified against the spec state by state in both themes, through three layers (code, headless shots, the real app), and the PR names the layer for each state |
| [D-309](D-309.md) | launch | amended by D-310 | the UI's neutrals are plain dark shades with no orange tint; orange stays only in the muted accent and needs-you |
| [D-310](D-310.md) | launch | amended by D-311, D-312; look superseded by D-483 | the UI is neutral grey with a neutral main action; one attention colour is used as text only; no tinted fills, coloured edges or dots; Needs you opens the blocking item first |
| [D-311](D-311.md) | launch | amended by D-312; look superseded by D-483 | an urgent needs-you item carries a thin outline in the attention colour, with no fill |
| [D-312](D-312.md) | launch | amended by D-313, D-314; look superseded by D-483 | the overview is lists of identical rows on an 8px grid; a blue accent marks the main action, selection and focus; green is success text |
| [D-313](D-313.md) | launch | amended by D-314, D-483 | a focused overview row's ring takes the urgent outline's shape and is always closed; a busy action shows on its button; busy and success never change a row's height; the Stop card reads top to bottom |
| [D-314](D-314.md) | launch | amended by D-483 | the seat strip's left edge lands on a whole tab with no fade; the urgent outline and row ring sit 4px in on every side; Integration and Landing rows follow the overview's row pattern; the palette's cut row fades |
| [D-315](D-315.md) | launch | alive | New fleet picks a seat's harness and model in one menu; one menu sets every worker; the prototype is changed with it |
| [D-316](D-316.md) | launch | superseded by D-484 | a slash command typed in a seat's chat runs in that seat's terminal; the operator is not bound by the panes' allowlist; the composer has a / menu |
| [D-317](D-317.md) | launch | superseded by D-484 | in a chat, a seat's message is an outlined card on the left led by the seat and its harness; a claim or receipt is one fact row; three or more in a row fold |
| [D-318](D-318.md) | launch | alive | the sidebar, Home and the history call a lineage of sittings a fleet, not a goal; Home's summary shows two lines |
| [D-320](D-320.md) | WP-41 | alive | a task needs only an outcome; its owner comes only from a claim (`--to` is gone); a task may carry a kill criterion, and a release says when it tripped |
| [D-321](D-321.md) | WP-41 | alive | `fleet done` sends orch one line; the full receipt (check, exit, branch, commit, output tail) lives only on the task |
| [D-322](D-322.md) | WP-41 | amended by D-501 | a claim is `fleet task take <n> --files … --approach … [--out …]`: it records the owner and the declared files, then broadcasts one backbrief; `fleet task overlap` reads who else holds those files |
| [D-323](D-323.md) | WP-41 | alive | the board refuses only what breaks its shape or the operator's records; anyone may take over, finish, drop, edit, move or remove any other task |
| [D-324](D-324.md) | WP-41 | alive | action tags: a comment may carry free tags (`fleet task comment 14 --tag integrate "…"`); the vocabulary is open and nothing reads a tag to act |
| [D-325](D-325.md) | WP-41 | alive | accepted = the latest receipt passed and its commit is in the fleet's integration branch or trunk; the Scoreboard drops every review measure |
| [D-326](D-326.md) | WP-41 | superseded by D-512 | workers never merge: a worker asks orch to integrate, and orch merges its branch into the fleet's integration worktree |
| [D-327](D-327.md) | WP-41 | alive | the briefs carry `<!-- section:NAME -->` markers for order, limits and diagrams; render drops the marker lines |
| [D-328](D-328.md) | WP-41 | alive | the stage strip is claimed › receipt › integration › trunk in ink; Integration states drop review; a task page never ticks criteria |
| [D-329](D-329.md) | WP-40 | amended by D-331, D-498, D-507 | `fleet seat add` is orch's tenth verb; the app appends slot len+1 up to the ceiling; an added seat copies the last live worker until `pick_seat` lands |
| [D-330](D-330.md) | WP-41 | amended by D-515 | a release whose kill criterion tripped raises needs-you `kill:<task>`, withdrawn when the task is taken again; an added seat raises `seat:<pane>` (amends D-047) |
| [D-331](D-331.md) | WP-40 | amended by D-507 | `fleet seat add` picks with D-248's `pick_seat` over what the gate read at launch; the copy of the last worker is the fallback only |
| [D-332](D-332.md) | WP-40 | alive | the Tasks owner chips are anyone, unowned, orch, each worker that owns a task here, and operator |
| [D-333](D-333.md) | WP-41 | alive | every seat has its harness's in-pane question dialog off (CC `--disallowedTools AskUserQuestion`, opencode `permission.question` deny, codex `default_mode_request_user_input` false); questions go through `fleet send operator` |
| [D-334](D-334.md) | L1 | alive | `package.yml` builds the ad-hoc DMG on `macos-26` arm64 and uploads it with its sha256; a stuck runner falls back to `npm run package` locally; `signed` is a stub that names missing Apple secrets |
| [D-336](D-336.md) | launch | amended by D-481, D-472 | a worker's commands read nothing under the operator's HOME but its worktree, the clone, its own `_shell` paths, the `fleet` binary and its measured toolchains; credential paths stay closed even there |
| [D-337](D-337.md) | launch | alive | the orphan sweep reaps only a pid whose recorded start time matches and which leads its own session; a bare pid is never acted on |
| [D-338](D-338.md) | launch | alive | a worker writes under `_shell` only the fleet's cargo and rustup homes and its own HOME, by command or file tool |
| [D-339](D-339.md) | launch | alive | a worker's git writes are its worktree's git dir, the objects, and its own branch's ref, lock and reflog; the clone never packs refs |
| [D-335](D-335.md) | WP-40 | amended by D-508 | orch or the operator suspends a seat with `fleet seat suspend` and `resume`: the process stops, worktree, slot and session stay, open claims release; resume restarts on its session and acts only on the next message |
| [D-340](D-340.md) | WP-42 | alive | the order's record is the run's event log; order.md is regenerated from it and written as Markdown with a typed TOML header |
| [D-341](D-341.md) | WP-42 | amended by D-346, D-503 | `fleet order` has three subcommands: draft replaces the whole draft, amend proposes a numbered amendment naming seats, show prints the order; no agent can approve |
| [D-342](D-342.md) | WP-42 | amended by D-503 | an amendment waits for the operator's Accept or Reject; only an accepted amendment changes the order's body and limits |
| [D-343](D-343.md) | WP-42 | alive | Approve names the draft it approves and broadcasts one operator message to every seat; an accepted amendment messages orch and the seats it names |
| [D-344](D-344.md) | WP-42 | alive | Shelve records the order as shelved, then stops the fleet through the existing teardown, archiving the run |
| [D-345](D-345.md) | WP-42 | amended by D-502 | the UI renders Markdown with react-markdown and remark-gfm, shared by the order panel and the worktree viewer; raw HTML in Markdown is not rendered |
| [D-346](D-346.md) | WP-42 | alive | hidden `fleet order intent` and `fleet order approve` let a scripted operator act in debug builds; agents are never taught them and the hub refuses them from any pane (amends D-341) |
| [D-347](D-347.md) | WP-42 | amended by D-349 | the worktree viewer runs no scripts: agent HTML renders in `sandbox=""` with a no-network CSP, so diagrams are static HTML, CSS and inline SVG (amends D-264) |
| [D-348](D-348.md) | WP-42 | alive | a pending amendment is an `amend:<n>` needs-you item; picking Accept or Reject there decides it through the hub and pre-fills the message to orch, which the operator sends |
| [D-349](D-349.md) | WP-42 | alive | the viewer drops every link out of agent HTML except in-page anchors, because a clicked link navigates the sandboxed frame past its CSP (amends D-347) |
| [D-350](D-350.md) | WP-42 | amended by D-517 | while an amendment from orch is pending, the right panel is the order again, with its diff and Accept or Reject; the needs-you strip shows a prompt item's choices when it carries them |
| [D-360](D-360.md) | WP-43 | amended by D-484 | the first screen is a folder and Start; the goal is the operator's first message in orch's chat (amends D-250) |
| [D-361](D-361.md) | WP-43 | alive | no scout mode: workers start with write access in their own worktrees; approval changes no permissions (amends D-250) |
| [D-362](D-362.md) | WP-43 | alive | every fleet lives in a fleetor-owned clone under ~/.fleetor/projects; the operator's folder is untouched until landing |
| [D-363](D-363.md) | WP-43 | superseded by D-510 | run limits default to $25, 4 h, 3 failed attempts per task; a breach halts panes at their next tool call (every tool but `fleet`) and asks the operator |
| [D-364](D-364.md) | WP-43 | alive | every Claude Code pane saves its status-line input so plan usage can be read; an operator's own status line is never replaced |
| [D-365](D-365.md) | WP-43 | alive | no browser tool for workers at launch: headless Chrome does not start inside any harness sandbox, so only the host allow-list ships (amends D-263) |
| [D-366](D-366.md) | WP-43 | superseded by D-510 | a limit breach is a needs-you item: raise the limit or keep the pause; halts follow the breaches at every check |
| [D-367](D-367.md) | WP-43 | superseded by D-510 | the approved order's limits replace the first screen's where the order names one; a limit the order leaves out keeps its value |
| [D-368](D-368.md) | WP-43 | alive | launch keeps opencode workers offline and loopback binding off on every harness; a local filtering proxy waits until after launch |
| [D-369](D-369.md) | WP-43 | alive | hidden `fleet resolve` and `fleet order decide` let a scripted operator answer needs-you items and amendments in debug builds |
| [D-380](D-380.md) | WP-44 | amended by D-516 | a needs-you item has one shape: derived for pane states and prompts, logged in needs-you.jsonl for triggers and limits; producers declare choices and a draft for orch is never sent by the app |
| [D-381](D-381.md) | WP-44 | amended by D-384, D-307 | the running shell: a rail of project, runs and views; orch's column with a hub composer; drill-ins and rail views open as sheets, one at a time with a back stack; the terminal grid stops being a view |
| [D-382](D-382.md) | WP-44 | alive | the overview reads top to bottom: needs-you, activity lanes, block tiles, seat rows; the stage strip, receipt chips and Integration states are ink everywhere |
| [D-383](D-383.md) | WP-44 | amended by D-453; superseded by D-484 | the chat view tails each harness's live transcript in Rust and polls it while open; Chat is a pane's default view; a quiet turn offers Terminal and never claims a wait |
| [D-384](D-384.md) | WP-44 | amended by D-307 | drill-ins and rail views open full view over the whole workspace, with ← and Esc to go back; no overlay, slide or sliver of orch; confirmations are inline |
| [D-385](D-385.md) | WP-44 | amended by D-508 | a reached plan limit is a derived needs-you item, plan:<harness>, naming the seats it stops and when it resets; it clears itself when the reading does |
| [D-400](D-400.md) | launch | alive | Tier 1.1 amended: only the operator's Land action writes trunk |
| [D-401](D-401.md) | launch | alive | Land fetches the fleet's integration tip by sha and merges --no-ff in the operator's folder, refusing on any doubt |
| [D-402](D-402.md) | launch | alive | Land is offered only on the newest run of a fleet and lists every commit it merges |
| [D-403](D-403.md) | launch | alive | the review's rows and counts: what each one measures |
| [D-404](D-404.md) | launch | alive | standing orders live in targets/<slug>/standing-orders.json, start from templates, and are retired not deleted |
| [D-405](D-405.md) | launch | alive | the review opens as a shell sheet from All runs and from the stopped run's panel; a dev route shows it with sample data |
| [D-406](D-406.md) | launch | alive | the Land press merges exactly what the bar showed; refuses on a mid-merge folder or a file in the way; undoes a merge git stops and reports why |
| [D-407](D-407.md) | launch | alive | a reopened goal's newest sitting reviews its whole lineage; an older sitting reviews itself |
| [D-440](D-440.md) | WP-46 | alive | Continue reopens the same panes and pre-fills orch's message box with a draft from the goal, open tasks and accepted findings; nothing is sent until the operator sends it |
| [D-441](D-441.md) | WP-46 | alive | a reopened seat comes back exactly as it was left, posture and phase included; Continue starts no new order round |
| [D-442](D-442.md) | WP-46 | alive | integration worktrees and branches are per session; S4's clone layout (D-362) builds them and S8 consumes it |
| [D-443](D-443.md) | WP-46 | alive | a reopen places the seats its lineage recorded, whatever the gate holds; seats beyond the fixed slots wait on WP-40 |
| [D-444](D-444.md) | WP-46 | alive | S8's live checks run as one combined mixed fleet in test mode, after the backend work and S4's clone land |
| [D-445](D-445.md) | WP-46 | alive | Home leads with the last lineage's card: orch's last message plus counts as the handoff; opening any History row is Continue on that lineage |
| [D-446](D-446.md) | WP-46 | alive | deleting a lineage removes its archives, sessions, worktrees and branches, but keeps branches with unlanded work unless the operator ticks a box |
| [D-447](D-447.md) | WP-46 | alive | a lineage made before D-362's per-fleet clone does not reopen; its History row says so |
| [D-448](D-448.md) | WP-29 | alive | codex workers also turn off the features 0.167.0 enables by default: in-app and external browser, browser annotation, apps, multi_agent_v2 and the daemon |
| [D-449](D-449.md) | WP-29 | alive | a codex worker's guardrail runs only with --dangerously-bypass-hook-trust, so a reopened worker keeps it (answers D-089's open question) |
| [D-450](D-450.md) | WP-29 | alive | C22's fast-typing negative control is dropped: codex 0.167.0 submits typed text at every startup delay measured |
| [D-451](D-451.md) | WP-46 | alive | a launch spec can reopen an archived run, {"reopen": "<run id>"}, through the same launch a History click uses |
| [D-452](D-452.md) | WP-29 | alive | a codex orchestrator gets no fleetor write hook, and a pane stopped at `Hooks need review` is refused by name |
| [D-453](D-453.md) | WP-44 | alive | a Claude Code seat's open permission dialog is seen through a seeded PermissionRequest hook and raised as a pane item until the transcript records an answer |
| [D-454](D-454.md) | WP-44 | alive | a webview that reloads mid-run reattaches to the live fleet from fleet_current, and a pending --launch never runs over it |
| [D-455](D-455.md) | WP-45 | alive | the Landing tab reads a trace of the run's branches against the folder's branch; conflicts come from Land's own preview |
| [D-456](D-456.md) | WP-45 | alive | a Land writes landed.json in the run's folder, and History reads it into the run's row |
| [D-457](D-457.md) | WP-44 | alive | an opencode seat's provider refusal is read from its session events and raised as a rate-limited or errored pane item until a later step moves |
| [D-458](D-458.md) | WP-44 | amended by D-466 | the operator suspends a worker from its tab's top bar, asked in place with an optional reason, and resumes it in one click; nothing is typed into the pane |
| [D-460](D-460.md) | launch | amended by D-313 | ⌘K (Ctrl+K off macOS) opens a command palette of what the UI already does; a goal goes to its review or running fleet, Stop only asks, nothing messages or starts an agent |
| [D-480](D-480.md) | launch | alive | each fleet toolchain shim links to the operator's same-named proxy beside rustup, else rustup; Homebrew's rustup wrapper loses argv[0] (amends D-069) |
| [D-481](D-481.md) | launch | amended by D-482 | a worker's own file tools meet its commands' HOME fence: a Claude Code read hook, opencode's plugin, symlinks resolved; codex needs none |
| [D-482](D-482.md) | launch | alive | the read fence compares the path the kernel opens (symlinks before `..`, F_GETPATH for case and firmlinks); a search holding HOME or a glob climbing after a wildcard is refused |
| [D-461](D-461.md) | WP-44 | amended by D-313 | every control on the running screen shares one set of hover, pressed, focus and disabled states; each action shows busy and then its own result in its row; a tooltip shows what is cut off |
| [D-462](D-462.md) | WP-44 | amended by D-463, D-313 | on the running screen j and k move focus through the overview's rows, Enter takes the focused row's main action, and r replies to its seat; none fire in a text field, a terminal or a dialog |
| [D-463](D-463.md) | WP-44 | alive | a hub item's destructive choice is a bordered error button even when it comes first, so its row has no filled button; Enter finds the main choice by its mark and still skips it |
| [D-464](D-464.md) | WP-44 | amended by D-314, D-467 | a disabled control's opacity is a per-theme token (0.45 dark, 0.55 light) so it reads about 3.9:1 in both; a panel tab with a count holds one width; the seat strip fades only an edge with tabs past it, over 2.5rem |
| [D-465](D-465.md) | launch | alive | Tasks filters are one row of 28px controls (Run segmented, Owner a dropdown); Tasks and Scoreboard row text shares the toolbar edges on one baseline, one hairline per break, Scoreboard words sans |
| [D-466](D-466.md) | WP-44 | amended by D-467 | the Feed's cards, inbox and composer share the column's edges, cards sit on the row surface and Send is filled like the chat's; the limits line is sans; Suspend names its seat |
| [D-470](D-470.md) | launch | alive | the task page never breaks text per character: head buttons wrap under a 20rem title, a criterion's side column fits its text, a centre under 36rem stacks the facts under the main column |
| [D-471](D-471.md) | launch | alive | Tasks and Scoreboard carry no glyphs, markers or dashed boxes: Scoreboard Time is segmented and Repo a dropdown, empty states and failed exits are plain, task status a coloured word, criteria prose sans |
| [D-483](D-483.md) | launch | amended by D-506, D-514 | the app matches the D-309 prototype to the pixel: docs/notes/design/prototype.html at e2fedc4 is the standard for layout, spacing, type and colour |
| [D-467](D-467.md) | WP-44 | alive | an empty send is grey and a ready one the accent, as the prototype draws it, in the Feed and the chat alike; seat names in the Feed and its inbox are sans like the prototype's Feed rows |
| [D-468](D-468.md) | launch | alive | a share card's title wraps to a second line before it is cut; the fleet's title beside "Share card" is sans |
| [D-472](D-472.md) | launch | alive | a worker's sandbox opens its harness binary's link chain under the operator's HOME: the real folder of each link and the binary's install root |
| [D-473](D-473.md) | launch | alive | a codex seat that opens on the model switch screen is refused by name, never answered: the refusal names the model from the seat config and the fix |
| [D-484](D-484.md) | launch | alive | the chat is removed for now: a seat's centre is its live terminal alone; drafts for orch wait in the Feed's composer; the strip drops Terminal |
| [D-485](D-485.md) | launch | amended by D-486, D-511 | a harness dialog open in a pane refuses messages and commands, raises a needs-you row, and is answered only by the operator; fleetor never presses keys into one |
| [D-486](D-486.md) | launch | amended by D-487 | a seat's dialog row reads "<seat> is showing a dialog", and its detail names the dialog and says messages to it are refused until the operator answers |
| [D-487](D-487.md) | launch | alive | the permission row's detail also says messages to the seat are refused until the operator answers |
| [D-488](D-488.md) | launch | alive | every harness is asked for its models, and the harness menus carry the vendors' logos |
| [D-489](D-489.md) | launch | alive | a terminal's text is white in the dark theme and full ink in the light one, not the dim grey |
| [D-490](D-490.md) | launch | alive | clicking anywhere on an old fleet's row reopens it, on Home and All fleets |
| [D-491](D-491.md) | launch | alive | a launch leaves the window's thread and shows its steps; the harness check runs at app open, all harnesses at once |
| [D-492](D-492.md) | launch | superseded by D-510 | a run has no time limit by default; one applies only when the operator or an approved order sets it |
| [D-493](D-493.md) | launch | amended by D-502, D-517 | a new HTML or Markdown file opens beside the chat of the seat that wrote it, without a click |
| [D-494](D-494.md) | launch | alive | a document can fill the app or open in a window of its own, any number at once, and the side panel drags as wide as the window allows |
| [D-495](D-495.md) | launch | alive | the Scoreboard opens with the current run's tokens, by seat and summed over every harness |
| [D-496](D-496.md) | launch | alive | a worker that disagrees with orch or finds a better way says so at any point; the approach is its call within the order, and an unsettled disagreement goes to the operator |
| [D-497](D-497.md) | launch | alive | orch proposes a short first split and then holds the operator's intent; workers go deep, reshape the split under the goal and say which part of the end state they serve |
| [D-498](D-498.md) | launch | amended by D-507 | a fleet has no cap on worker seats; a worker's number is 16 bytes, so numbers never run out (amends D-247, D-329) |
| [D-499](D-499.md) | launch | amended by D-514 | a running fleet has a Fleet tab, a Map and a Timeline of who works on which part read from the record, and a worker's question takes a typed answer |
| [D-500](D-500.md) | launch | amended by D-505 | the product is spelled "Fleetor"; the wordmark's capital carries the accent, and the app file, binary and disk image take the name (supersedes D-303's spelling) |
| [D-501](D-501.md) | launch | alive | a claim is no longer broadcast: the board is the one place to see who is doing what, orch gets a line for each change a worker makes, and workers read it when they need to (amends D-047, D-252, D-322) |
| [D-502](D-502.md) | launch | alive | every Markdown file the app shows is edited where it is read: a formatted page you click into and type in, saved by itself and only if the file is still what you started from |
| [D-503](D-503.md) | launch | alive | the order is one page the operator edits in place: a draft saves as they type, an approved order saves only as their own amendment |
| [D-504](D-504.md) | launch | alive | a fleet starts in any ordinary folder: fleetor makes the repository or the first commit it needs, and New fleet says so first |
| [D-505](D-505.md) | launch | amended by D-506 | the product is spelled "fleetor", lowercase even at the start of a sentence, as on the website's wordmark (supersedes D-500's spelling) |
| [D-506](D-506.md) | launch | alive | the app's wordmark is drawn in square blocks, as on the website, with no accent |
| [D-507](D-507.md) | launch | alive | orch picks each worker's harness and model: the first set is approved with the order, workers added mid-run (in batches) need no approval, and a new fleet starts with one worker |
| [D-508](D-508.md) | launch | amended by D-509 | orch moves a worker at its usage limit to another harness or model in place, keeping its worktree, branch and tasks, with a handover fleetor writes |
| [D-509](D-509.md) | launch | amended by D-513 | the usage-limit move as built: the handover rides in the new brief, the `fleet` command tells orch of a limit, and a harness that reports none is moved on orch's word |
| [D-510](D-510.md) | launch | alive | a run has no limits of its own; only a used-up plan stops a seat |
| [D-511](D-511.md) | launch | alive | pop-ups that would cut a seat off are turned off at launch on every seat, orch included |
| [D-512](D-512.md) | launch | alive | workers merge their own finished work with `fleet merge`, which the app runs one at a time; they check each other's work when it matters, and nobody has to approve it |
| [D-513](D-513.md) | launch | alive | fleetor tells orch when a worker's plan runs out and when it resets; it is the one message fleetor sends by itself |
| [D-514](D-514.md) | launch | alive | the Map moves on springs: cards, parts and frames slide from wherever they are, and message lines grow from sender to receiver in the accent |
| [D-515](D-515.md) | launch | amended by D-516 | workers settle questions inside the fleet; only orch asks the operator, and only when the approved order is at stake |
| [D-516](D-516.md) | launch | alive | asks and pop-ups share one number series per fleet, and the run's log keeps both, with refused asks, starting instructions and plan usage |
| [D-517](D-517.md) | launch | alive | Option and Cmd with the arrows move by word and line, Shift+Enter adds a line, and the order opens when it waits on the operator |
