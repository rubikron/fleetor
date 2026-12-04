# WP-39 — Test mode: an isolated state root, a headless launch, and `off` worker seats

status: landed size: M
depends-on: — blocks: — (fleetor-tester's live slices wait on it)
brief-cost: small, in `orch.md` only: `{integration}` renders an absolute path where `~/.fleetor/...` stood (D-223). The worker brief is unchanged at four live seats, and shrinks as seats go `off`.

Decisions D-220–D-223. Requested by fleetor-tester (`~/harness/fleetor-tester/docs/PRD.md`, "What fleetor must provide first"; its D-003, D-005, D-013, D-025).

## Outcome

fleetor can run a fleet while the operator's own fleet stays in use, with nothing shared between them. A test harness starts that fleet from a file, with no click, and can run it with fewer than four workers. The operator can still watch the window. The fleet itself behaves no differently: the briefs, the delivery path and D-110 are unchanged, and no pane can tell from fleetor that it is under test.

## Performance criteria

### Technical

- [x] `cargo test --workspace` and the frontend build are green; so are `cargo fmt --check` and `cargo clippy -- -D warnings` (D-124).
- [x] With `FLEETOR_TEST_ROOT=<dir>`, `Layout::for_operator().root() == <dir>`. Unset, it is `$HOME/.fleetor` (the existing test at `placement/mod.rs:1660` still passes).
- [x] A test asserts `get_env("FLEETOR_TEST_ROOT").is_none()` on the orch command and a worker command, with the variable set in the test process. This is the same pattern as `every_pane_knows_its_name_and_where_the_fleet_is` (`spawn.rs`).
- [x] `fleetor-shell --launch spec.json` with a spec that has one worker `off` brings up orch and three workers with no click. The `off` worker has no pty, and `fleet send 4 hi` from orch returns `undelivered`.
- [x] A malformed spec (unknown harness, wrong worker count, missing target) exits non-zero before the window opens, naming what is wrong.
- [x] `StartVerdict::for_seats` has a test showing that an `off` seat on a harness with no login produces no refusal and no cost line.
- [x] With two workers `off`, the rendered orch brief's `{workers}` and seat list (D-123) name only the live two, and a live worker's `{peers}` omits the `off` ones. The pinned literals for four live seats are unchanged.
- [x] `src-tauri/tests/no_launch_typing.rs` passes unmodified. The headless launch adds no new way to write to a pty.
- [x] Under a test root, nothing is written to the operator's `~/.fleetor` during the demo run (D-220): compare its file count before and after.

### Semantic

- [x] A tester trial and an operator fleet run side by side, and neither sees the other's History, Tasks, socket, worktrees or UI prefs.
- [x] A fleet started from a spec is the fleet the Start button would have started from the same picks. A reviewer reading the diff finds one launch path, not two.

## Invariant guardrails

- **D-110 (standing rule).** The headless launch spawns panes and types nothing into them. Spawning is not prompting, and orch still waits for the operator's first message. Its guard, `no_launch_typing.rs`, must pass without its `ALLOWED` list growing.
- **Tier 1.4 (delivery path).** Untouched. `off` changes nothing in the hub, the router, `deliver.rs` or the roster `AppCommand`. A send to an `off` seat fails through the existing no-pty refusal (D-222). If the design starts to want the hub to know about `off`, stop and ask.
- **The start gate's refusal logic.** The operator approved exactly one change to it (2026-12-01): skip `off` seats in `for_seats`. Any other change to refusals, ask first.
- **Tier 1.1.** Under a test root, `rm -rf $FLEETOR_TEST_ROOT && git worktree prune` must undo the fleet the same way `rm -rf ~/.fleetor` does today.
- **Eval-awareness (fleetor-tester D-013).** No pane env, brief or path that fleetor generates may contain `FLEETOR_TEST_ROOT` or the word "test". The test root path itself is the tester's to make neutral.

## Current state (verified 2026-12-01 on master `b5b398d` — do not re-explore)

- `src-tauri/src/placement/mod.rs:132` — `Layout::for_operator` reads `HOME`. Its doc comment says a relocatable root is out of scope (amended by D-220).
- `src-tauri/src/fleet.rs:1053` — `fleet::layout()`, the pre-bootstrap accessor. The gate, History and the orphan sweep (`orphans.rs:20`) all go through it, so they follow D-220 automatically.
- `src-tauri/src/lib.rs:53–74` — `setup`: `orphans::sweep()` at :59 and `archive_previous_run` at :64. **Without a test root, a second instance's sweep reaps the first instance's panes.** That is why every run in this session sets one.
- `src-tauri/src/placement/spawn.rs:453` — `base_command_with` creates every pane's `CommandBuilder`, which inherits the parent env (comment at :139). `env_remove` goes here. Workers also go through `worker_command_with` (:288) and orch through `orch_command_with` (:202). Both call `base_command_with`.
- `src-tauri/src/placement/spawn.rs:107` — `roster()` is `PaneId::roster(&WORKER_SLOTS)`, static. Briefs render `{workers}` and `{peers}` from it. `PaneContext.worker_seats` carries the D-123 list.
- `crates/fleetor-core/src/brief.rs:180` `render_orch_at`, :205 `render_worker`, :300 `orch_peer_list`. `crates/fleetor-core/src/pane.rs:77` `PaneId::roster(workers: &[u8])` already takes a slot list.
- `prompts/orch.md:104` — `I=~/.fleetor/_shell/worktrees/integration` (D-223). The placeholder table is `prompts/README.md:11`.
- `src-tauri/src/fleet.rs:118` `FleetSeats { orch, workers: Vec<SeatChoice> }`, :145 `validated` (requires exactly 4 workers), :201 `spec_for`, :426 `StartVerdict::for_seats` (worker loop checks every seat's login), :595 `settle_models`, :1137 `fleet_launch` → `launch`, :1223 `verdict`, :1477 `spec_without_a_choice`, :1503 `spawn_pane`, :2044 `fleet_set_target`, :2129 `fleet_set_seats`.
- `ui/src/fleet/types.ts:154–166` — `SeatChoice` and `FleetSeats` (`workers: SeatChoice[]`). Readers of `seats.workers`: `useSeatPickers.ts`, `Homepage.tsx`, `StartGate.tsx`.
- `ui/src/App.tsx:160` — `launch(source)`, the function the Start button calls. `ui/src/fleet/useFleet.ts:166` wraps it. Listeners are attached in the mount effect that follows (`listenerReady`).
- `ui/src/components/TerminalPane.tsx:373` — each pane spawns itself on mount via `spawnPane`.
- `src-tauri/tauri.conf.json:5` — identifier `dev.fleetor.pty-spike`. The webview's `localStorage` (17 uses under `ui/src`) is keyed by it, so two instances share it today. There is no single-instance lock.
- Harness names `by_name` resolves: `claude-code`, `codex`, `cursor`, `opencode`.

## Scope

**In:** D-220 (the root, `env_remove`, the webview storage); D-221 (the spec, the pending-launch flag, the UI's boot-time call); D-222 (`off` through seats, gate, spawn, briefs, grid and band); D-223 (`{integration}`). A `docs/developing.md` section on running in test mode.

**Out:**
- Offering `off` in the gate's pickers.
- A windowless mode.
- Reopening a run that had `off` seats (D-222 "Not built").
- Prompt-override sets per launch. The tester places them in the test root's `prompts/`, which D-220 already relocates.
- Anything that sends the kickoff message. That is the tester's, over the socket, as `operator`.
- Changes to the hub, router or roster command.

## Design sketch & open questions

**Spec format (D-221).** JSON, every field required:

```json
{
  "target": "/abs/path/to/repo",
  "orch": { "harness": "claude-code", "model": null },
  "workers": [
    { "harness": "claude-code", "model": "claude-sonnet-5-5" },
    { "harness": "codex", "model": null },
    "off",
    "off"
  ]
}
```

`model: null` is the `default (your login)` sentinel. Exactly four `workers` entries, and orch cannot be `off`. Read `--launch <path>` from `std::env::args` before `tauri::Builder`. `src-tauri` has no `clap` dependency, so don't add one for one flag.

**Representation of `off` (D-222).** Use `FleetSeats.workers: Vec<Option<SeatChoice>>`, with `None` meaning `off`. It serializes as `null`, so the TS type becomes `(SeatChoice | null)[]`. `validated` keeps its four-entry check and checks only the `Some` entries. `spec_for` returns `None` for an `off` seat, and `spawn_pane` refuses it with "`worker-N` is off in this fleet" before reaching `spec_without_a_choice`. `PaneContext` gains the live slot list, and `roster()` becomes `PaneId::roster(&live_slots)`. Do not change `WORKER_SLOTS`: the hub and the CLI parse against it.

**Pending launch (D-221).** Use a `Mutex<bool>` in managed state and a `fleet_take_pending_launch` command that returns `true` once. In `App.tsx`, after `listenerReady`, if it returns `true`, call `launch({kind: "fresh"})`. The spec is applied in `setup`, through the same functions the two setter commands call (extract them if they are inlined in the `#[tauri::command]`s). A spec target goes through `fleet_set_target`'s validation, so it writes `config.json` under the test root.

**Webview storage (D-220): spike first.** The open question is whether Tauri 2 on macOS (WKWebView) can give a window its own data store. Candidates are `WebviewWindowBuilder::data_store_identifier` (macOS 14+) and `data_directory`, which may be ignored on macOS. Write `examples/test-mode-webview/` and record the answer in `docs/notes/test-mode-notes.md`, version-stamped. If no per-window store works on macOS, the fallback is to prefix every `localStorage` key in test mode. A backend command tells the UI it is in test mode. That reveals the mode to the webview only, never to a pane.

**Integration path (D-223).** `render_orch_at` gains an `integration: &str` argument, rendered from `layout.shell().join("worktrees/integration")`. Update `prompts/README.md`'s table. The pinned orch-brief literals in `brief.rs` and the override fixture in `src-tauri/src/prompts.rs` move in the same commit.

## Session prompt

```
Read docs/roadmap/39-test-mode.md in full, then building.md §1 and §9, then decisions D-110,
D-123, D-220, D-221, D-222 and D-223. You are building WP-39.

Constraints:
- Work only in a git worktree on a feature branch (this one is feat/wp-39-test-mode at
  ~/harness/fleetor-wp39). Never build, run `tauri dev`, or touch target/ in
  ~/harness/fleetor: another session runs the binary built there.
- Every fleetor instance you start sets FLEETOR_TEST_ROOT to a fresh neutral directory
  (e.g. under $TMPDIR, not named "test"). An instance without it runs the startup orphan
  sweep against the operator's real ~/.fleetor and reaps their live panes. Until D-220 is
  built, do not start fleetor-shell at all.
- If another session is running `tauri dev`, the Vite dev-server port may collide. Check
  first; if it does, run a built debug binary instead.
- Stop and ask before anything that touches the delivery path (hub, router, deliver.rs,
  the roster AppCommand) or the start gate's refusal logic beyond skipping `off` seats.
- D-110 binds: the headless launch spawns panes and types nothing. no_launch_typing.rs
  must pass without its ALLOWED list changing.
- The webview-storage half is spike-first (examples/ + docs/notes/test-mode-notes.md).

Order: D-220 root + env_remove (with tests) → D-223 → D-222 → D-221 → webview spike and
its fix. Commit after each, citing the D-number.

Done when every Technical criterion in the doc is checked, and you have shown a run:
FLEETOR_TEST_ROOT set, FLEETOR_PANE_CMD=tests/fake-pane/fake-pane.sh (zero tokens), and
`fleetor-shell --launch spec.json` with worker-4 `off`. The window comes up with orch and
three workers and no click. Capture `fleet roster`, a `fleet send 4` returning
undelivered, `ps eww` of a pane showing no FLEETOR_TEST_ROOT, and the operator's
~/.fleetor file count unchanged. A run on real `claude` is live spend: ask first.
Finish with the exit checklist.
```

## Session exit checklist

- [x] A decision entry for every Tier 2 default that moved beyond D-220–D-223 (cite the D-number in the commit subject).
- [x] No verb was added. If one was, both prompt files, `VERBS`, the clap enum and the pinned tests move in one commit.
- [x] Spike notes committed to `docs/notes/test-mode-notes.md`, version-stamped, with a `docs/README.md` index row.
- [x] `docs/developing.md` has a test-mode section. `docs/fleet-comms-map.md` is unchanged, because the message path did not move.
- [x] This doc: status → landed, "How it landed" appended.
- [x] `00-index.md` status column updated. This is the last act of the session.

## How it landed

Built 2026-12-01 on `feat/wp-39-test-mode`, one commit per decision: D-220 root and
`env_remove` (`94bdfc7`), D-223 (`9a398c1`), D-222 (`276dc87`), D-221 (`e162cf3`), the
webview spike (`838120b`) and its fix (`12a843c`). No verb was added and no Tier 2 default
moved beyond D-220–D-223. The hub, router, `deliver.rs` and the roster command are
untouched, and so is `no_launch_typing.rs`.

- **D-220.** `Layout::for_operator` reads `FLEETOR_TEST_ROOT`, and `base_command_with`
  removes it on both the harness and the stand-in branch. The env tests live in their own
  binary (`tests/state_root.rs`) because they set a process-global variable.
- **Webview storage.** `data_store_identifier` works on macOS 27 and `data_directory` is
  ignored (`docs/notes/test-mode-notes.md`). The window is now `"create": false` in
  `tauri.conf.json` and built in `setup` from its config, so the store can be set per root.
  The store's directory lives under `~/Library/WebKit/fleetor-shell/`, outside the root, as
  the default store always has.
- **D-223.** The orch brief grows about 9 characters (≈2–3 tokens) for a `/Users/<name>`
  root. That was measured size-only with `count.py`, because no tokenizer key is on this
  machine.
- **D-222.** The running fleet's `off` seats reach the UI on `BootSnapshot.off`, not from
  the gate, so a later pick can't change the grid. The cards say "off". The band this doc
  names was folded into the Mission Control cards before WP-39. An `off` row on the gate is
  a fact line, and the all-workers pickers skip it.
- **D-221.** The spec is parsed, validated and applied in `run()` before `tauri::Builder`,
  through `fleet::set_seats` and `fleet::set_target`, which the two commands now call.
  `useFleet` exposes `listening`, and `App` takes the flag once then calls `launch`.

**Demo run** (`FLEETOR_TEST_ROOT=~/.ft/r/04d6a4`, fake panes, worker-4 `off`). The fleet came
up with no click. `fleet roster` listed orch and workers 1–3 live. `fleet send 4 hi` printed
`not delivered — worker-4 is not running` and exited 1. `~/.fleetor` held 181,363 files
before and after, with none modified during the run. Three malformed specs exited 2 before
the window opened.

**Two departures from the session prompt.** `ps eww` shows no environment for any process on
macOS 27.0.1 (a control `FOO_PROBE=1 sleep` showed nothing either). The pane env was
captured instead by a stand-in that ran `env` and then exec'd `fake-pane.sh`: no pane had
`FLEETOR_TEST_ROOT`. The window itself could not be screenshotted, because this session has
no screen-recording or computer-use permission.

**Not green, and not from this package.** Four `src-tauri` tests fail identically on the base
commit: `codex_trust_gate` and three in `vendor_binary_tier`. They drive the real codex on
`PATH`, which is 0.167.0, and their readings were recorded against 0.153.4.

**Side by side (2026-12-03).** Two fake-pane fleets from this branch ran at once on separate
roots, with different seats off: worker-2 was off in one and live in the other. The operator
checked that each window's History listed only its own runs, and that a theme change in one
did not reach the other after a reload. Each fleet had its own socket and worktrees, and
`~/.fleetor` was untouched. Both roots were test roots, so this shows root-against-root
isolation; the default root is the same code path. The second Semantic criterion, one launch
path, was reviewed 2026-12-03 and holds after the restore fix below.

**After landing.**
- An `off` seat's card opens its "off" cell instead of being disabled (`e589c33`).
- The card detail marks an undelivered message and lists the five newest, not the oldest
  (`0111547`).
- A stand-in worker gets no copy of the operator's login (`2e6e917`). Found by fleetor-tester:
  every fake-pane run had left a `.credentials.json` per claude-code worker in its root.
- A spec's seats are no longer overwritten by the gate's remembered picks. `restore()` raced
  the spec launch and could also turn an `off` seat back on; it now skips when
  `GateState.from_spec` is set and never touches an `off` seat. Found in review of the second
  Semantic criterion and reproduced with seeded picks before the fix.
- `scripts/test-mode-demo.sh` runs the demo in one command, `--side` for a second fleet. Test
  roots live in `~/harness/.fleetor-roots/<worktree>`, outside every repo (`1a7f769`).
