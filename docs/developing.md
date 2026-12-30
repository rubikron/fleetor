# Developing fleetor

The dev loop, the zero-token run, the test tiers and the probes. **If you just want to
run the app, the README's *Run it* section is the whole story** — this file is for
changing it.

Read [`building.md`](../building.md) first for the decision tiers and the invariants;
nothing here overrides §1.

---

## 1. The dev loop

```bash
npm install
npm run tauri dev
```

`beforeDevCommand` builds the `fleet` CLI first (`cargo build -p fleetor-cli --bin
fleet`), because a pane with no `fleet` on its PATH looks alive and cannot talk. Vite
serves the frontend with hot reload; a Rust change restarts the shell.

**Two target directories, and it catches people.** `src-tauri/` is *not* a workspace
member, so it has its own `target/`:

| Binary | Built by | Lands in |
|---|---|---|
| `fleet` (the CLI panes run) | the root workspace | `target/{debug,release}/fleet` |
| the desktop shell | `src-tauri` | `src-tauri/target/{debug,release}/` |

`spawn::fleet_bin_path` knows this and checks four places in order:
`FLEETOR_FLEET_BIN`, then next to the running executable, then `../target/<profile>/fleet`
and `./target/<profile>/fleet` relative to the current directory. The sibling rung is what
finds the CLI in the packaged app (§7); the last pair are dev fallbacks, so a bare
`fleetor` from `target/release` finds its CLI only from the repo root. Set
`FLEETOR_FLEET_BIN` if you need another.

## 2. A run that costs nothing

```bash
FLEETOR_PANE_CMD=$PWD/tests/fake-pane/fake-pane.sh npm run tauri dev
```

Every pane runs a five-line echo script instead of `claude`. The registry, socket, hub,
delivery path and UI are all real; only the agents are not. **Use this for anything that
is not specifically about agent behaviour** — it is faster than the real thing and spends
nothing.

Drive it from another terminal (debug builds only; the hub refuses `operator` over the socket in release builds, and any pane claim from outside that pane, D-235):

```bash
export FLEET_SOCKET=~/.fleetor/_shell/fleet.sock FLEETOR_PANE=operator
./target/debug/fleet send 2 "hello worker two"
./target/debug/fleet roster
```

### Test mode: a second fleet beside your own (WP-39)

**Every fleetor you run for a test keeps its state in its own root outside every repo,
`~/harness/.fleetor-roots/<worktree-name>`, never in `~/.fleetor`.** Without
`FLEETOR_TEST_ROOT`, a second instance shares `~/.fleetor`, and its startup orphan sweep
reaps the first instance's panes. Outside a repo, a real `claude` pane loads no project
`CLAUDE.md`; a real-agent run still needs the operator's approval first.

```bash
export FLEETOR_TEST_ROOT="$HOME/harness/.fleetor-roots/$(basename "$(git rev-parse --show-toplevel)")"   # no "test" in the path: panes see paths under it
FLEETOR_PANE_CMD=$PWD/tests/fake-pane/fake-pane.sh \
  src-tauri/target/debug/fleetor --launch spec.json
```

`scripts/test-mode-demo.sh` does all of this in one command (Vite on 5199); add `--side` in
a second terminal for a second fleet at `<worktree-name>-side`.

- `FLEETOR_TEST_ROOT` takes the place of `~/.fleetor` for everything: socket, `state.db`,
  `config.json`, `prompts/` overrides, runs, worktrees, pane config and the pid registry.
  orch's integration worktree moves with it (D-223), and the window gets its own webview
  store, so UI prefs are not shared ([`test-mode-notes.md`](./notes/test-mode-notes.md)).
  No pane inherits the variable (D-220). Undo a run with
  `rm -rf $FLEETOR_TEST_ROOT && git -C <target> worktree prune`.
- `--launch spec.json` starts a fresh fleet with no click, through the Start button's own
  launch (D-221). It types nothing into any pane (D-110): orch waits for a message sent over
  the socket as `operator`. A spec that fails to parse or validate exits 2 with the reason
  before the window opens.

```json
{
  "target": "/abs/path/to/repo",
  "orch": { "harness": "claude-code", "model": null },
  "workers": [{ "harness": "claude-code", "model": null }, "off", "off", "off"]
}
```

  `target`, `orch` and `workers` are required, `model: null` is `default (your login)`,
  there is at least one of `workers` (D-498), and orch cannot be `off`. An optional
  `"limits": { "spend_usd": 25, "time_min": 240, "attempts": 3 }` sets the run's limits
  (D-363); `"time_min": 0` breaches at the first check, which is how to see a needs-you
  limit item without spend. An `off` worker is never spawned, checked by the gate
  or named in a brief, and a `fleet send` to it is `not delivered` (D-222).
- A debug binary built with `cargo build` loads the Vite dev server. Don't use 5173; build with
  `TAURI_CONFIG='{"build":{"devUrl":"http://localhost:5199"}}' cargo build` and run
  `npx vite --port 5199 --strictPort`.
- `FLEET_SOCKET` for driving it is `$FLEETOR_TEST_ROOT/_shell/fleet.sock`.
  As the operator (`FLEETOR_PANE=operator`, debug builds only), `fleet order approve`,
  `fleet order decide --n N --accept` and `fleet resolve <key> <choice>` stand in for the
  panel's buttons, e.g. `fleet resolve limit:time raise-60` (D-346, D-369).

## 3. Tests

```bash
cargo test                      # the five crates
cargo test --manifest-path src-tauri/Cargo.toml   # the shell, incl. real-pty tests
npx tsc --noEmit -p tsconfig.json                 # the frontend
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets
```

CI (`.github/workflows/ci.yml`, D-124) runs all four, with clippy at `-D warnings` and
`cargo fmt --check` on both packages.

A PR that changes the CI surface (D-124: workflows, `scripts/ci/`, the toolchain and fmt
config, and any test a decision names in `guard:`) needs a decision in the same PR and the
`ci-reviewed` label. So does editing an old migration or an old decision's body. Deleting a
decision always fails; supersede it instead.

The shell suite drives **real ptys** in a dozen places and is the slow one; a full run is
a couple of minutes.

**Three tiers, and knowing which you are writing matters:**

| Tier | What it proves | Example |
|---|---|---|
| **Source-reading** | which code may *spell* a thing | `tests/placement_reads_nothing.rs`, `tests/gate_pickers.rs` |
| **Behavioural** | the code actually runs and produces the value | `tests/plan_seat.rs`, `tests/panes.rs` |
| **Render** | a component genuinely mounts and emits markup | `tests/gate_seat_row_renders.rs` |

C63 is the rule behind the third: a source-reading tripwire cannot tell you the component
it is quoting is the one that mounts, and this repo has shipped a screen that could not
load behind a fully passing tripwire. **When a change touches markup, add a render test
and prove it fails on a mutation** — the existing ones show the shape.

The render tier bundles `tests/gate_probe/render.tsx` with the `esbuild` already in
`node_modules` and runs it under `node`. No vitest, no jest, no new dependency (C24). It
**skips loudly** if `esbuild` or `node` is missing and **fails** if the probe or the
component is missing, because that is a deletion rather than an absent toolchain.

## 3a. Screenshots

For a UI change, follow [`ui-testing.md`](./ui-testing.md): which states to shoot, the pixel diff against master, and the real-app launcher.

```bash
scripts/ui-shots.sh <outdir> [view ...]
scripts/window-shot.sh <out.png>
```

`ui-shots.sh` builds the frontend into a temp dir, serves it locally and renders
`<view>-<theme>.png` in headless Chrome for `home terminals feed tasks integration history
scoreboard task gate`, light and dark. The page's Tauri bridge is replaced by
`scripts/ui-shots/shim.js`, injected into the copied `index.html` only, which answers each
command and event from fixtures that `scripts/ui-shots/gen-fixtures.ts` prints on each run, fixes the clock and time zone, and
clicks through to the view. No window, no agents, no Screen Recording. Shots are the
viewport, 1500×1000; set `SHOT_SIZE=1500,1900` for a taller page. A command the shim
does not answer fails the run naming it; add it to `answers` in the shim, and change the
fixtures in `gen-fixtures.ts`.
`?integration=conflict|level|detached|none` on the page URL swaps the Integration fixture for that readiness state (`SHOT_QUERY='&integration=conflict' scripts/ui-shots.sh out integration`).

`window-shot.sh` captures the real running app window. When macOS denies Screen Recording it
prints "screen capture not permitted" and exits 1 without writing a PNG.

## 4. The vendor tier

```bash
cargo test --manifest-path src-tauri/Cargo.toml --test vendor_binary_tier
```

Runs the real vendor binaries. It admits one probe run at a time and announces loudly
when it skips, so a machine without the tools reports that it measured nothing rather
than passing quietly.

## 5. Zero-token probes

`examples/plan-worker-spike/` holds the measurements behind the plan-backed worker
(`docs/notes/plan-worker-notes.md`). Every arm spawns an interactive vendor binary in a
pty, watches the screen for twelve seconds, and SIGKILLs — **nothing is ever submitted**,
so no inference is billed.

```bash
python3 examples/plan-worker-spike/probe.py --bin "$HOME/.local/bin/claude"
python3 examples/plan-worker-spike/probe_env_token.py --arm expiry
python3 examples/plan-worker-spike/probe_config_dir_creds.py --bin "$HOME/.local/bin/claude"
```

Point `--bin` at the real binary rather than the `claude` on your PATH: a wrapper shim in
front of it is not what a fleetor pane resolves (C47).

**Every probe redacts.** Credential material passes through one `redact` function that
every print path goes through, and the pty transcripts are filtered before they land.
Keep that property in anything you add here.

## 6. Conventions worth knowing before your first change

- **`decisions.md` is append-only.** A change that reverses a recorded decision annotates
  the old entry in place and appends a new one; it never edits history. Navigate with
  `grep "^## D-"` and `grep "^- \*\*C"`.
- **`docs/README.md` is the index, and a doc that is not listed there does not exist.**
  Updating it is the last act of any documentation change.
- **Measurement notes are never rewritten.** Where a note and a plan disagree, the note
  wins (`building.md` §4).
- **A test that encodes retired behaviour gets reshaped, not deleted.** The property
  underneath usually survives the change that broke the assertion; find it and pin that.


## 7. Packaging and releasing

```bash
npm run package
```

builds `fleet` in release, bundles it as the `externalBin` sidecar (`Contents/MacOS/fleet`),
builds `fleetor.app` signed ad hoc, then writes `release/fleetor-<git sha>-arm64.dmg` with
`hdiutil` (the Tauri dmg target drives Finder and fails headless, D-195) and prints the
app path, the dmg path and its sha256. Apple Silicon only (D-190).

```bash
sh scripts/smoke-bundle.sh
```

launches the built app in a Finder-like environment (`env -i`, `PATH=/usr/bin:/bin`,
`cwd=/`, the fake pane) and checks the bundled `fleet` runs and the shell stays up. It
spends nothing and cannot start a fleet (D-191).

A downloaded ad-hoc app is quarantined: `xattr -dr com.apple.quarantine
/Applications/fleetor.app`. A locally built one is not. Signed and notarized releases are
a recipe, not a pipeline yet: see `docs/roadmap/37-install.md`.
