# FLEETOR

*(working name)*

A local desktop app that runs five agent terminals against a git repo you already have, and lets them talk to each other. One is your own login, as orchestrator. Four are workers, each in its own git worktree — running on the plan you are already logged into. All five are **real, interactive TUIs** (`claude`, `codex`) — chat, plan mode, skills and slash commands all work, because each one genuinely is the vendor's own binary.

They coordinate through one command:

```
fleet send 2 "take the parser, I have the CLI"
fleet broadcast "rebasing onto master"
fleet reply "on it"
fleet cmd self "/compact keep the parser design" --why "task block done; the rest is stale"
fleet task post --to 2 --outcome "the parser accepts nested groups" --crit-t "cargo test -p parser" --crit-s "one grammar, end to end"
fleet done task-3 "cargo test -p parser"
fleet handoff --built "the parser accepts nested groups" --evidence "cargo test -p parser"
fleet roster
fleet whoami
```

That's the whole agent-facing surface — nine verbs. A message is typed straight into the target terminal — you watch it land.

`fleet cmd` is the one verb that is not a message: it runs `/clear` or `/compact` — and nothing else — in a pane's own terminal, so a worker can prune its own context between tasks. `--why` is required, because the record of *why* the fleet cleared or compacted is the point of the verb (D-045).

`fleet task` is the shared board: the decomposition the fleet agreed on, with each block's outcome and its performance criteria, visible to every pane and to you. It is **a diary, not a dispatcher** — posting a block assigns nobody, nothing is scheduled from it, and a `done` on it is a claim its author made. Assignment is still an ordinary `fleet send` (D-047).

`fleet done` is the receipt: it runs the block's check in the worker's own worktree and sends the orchestrator the evidence — exit code, branch @ commit, output tail — as an ordinary message. A failing check is still a receipt; the judgement belongs to the peer who reviews the named commit, and reviewed work merges to `fleet/integration`, never your trunk (D-048..D-050).

`fleet handoff` is the orchestrator's, and only the orchestrator's: it says the whole goal you confirmed is met, with what was built, how you could check it, and what it knows is still open. It reaches the log and nothing else — you read it on the Activity feed, and it stays in the archived run as the moment the fleet believed it was finished. Nothing verifies a word of it; the evidence is required so you can (D-064).

Tauri 2 · Rust · React · macOS-first. Plugs in on top of your repo: `rm -rf ~/.fleetor` leaves it untouched.

## How it works

```
  ┌──────────────┬──────────────┐
  │              │  [1][2][3][4]│      fleet send 2 "…"
  │ orchestrator │              │             │
  │  your Opus   │  worker-2    │             ▼
  │              │  your login  │      unix socket ──▶ Hub
  │              │              │                       │
  └──────────────┴──────────────┘      AppCommand::Deliver
         ▲                                              │
         └────── pty://output/orch ◀── PaneRegistry ◀────┘
                                            │
                              bracketed paste + CR into the pty
```

Five ptys, one per pane. The `fleet` CLI runs inside a pane's Bash tool and dials a unix socket. The hub decides where the message goes and asks the app to type it. The app writes it into the target pty as a bracketed paste, then answers with whether the bytes were queued. Only *then* does the hub write the message to the log — so the feed records what actually happened, never an intention.

**`accepted`, never `delivered`.** A zero exit means the bytes reached a live terminal. It is not a claim that the model there read them, and nothing in the UI renders it as one.

**Nothing may delay, refuse, reorder, drop or throttle a message.** There is no timeout anywhere between `fleet send` and the pty, no queue, no idle guard, no rate limiter. A ceiling could only ever report failure for a message that then arrives — which makes the model resend and makes the log lie. See D-034.

## Run it

macOS on Apple Silicon. Everything runs locally; nothing is uploaded anywhere.

### 1. What you need

| | | |
|---|---|---|
| **Xcode command line tools** | `xcode-select -p` | `xcode-select --install` |
| **At least one agent CLI, logged in** | `claude`, `codex`, `cursor-agent` or `opencode` installed | see below |
| To build it yourself: **Node** 18+ and **Rust** 1.80+ | `node --version`, `rustc --version` | [nodejs.org](https://nodejs.org), `curl https://sh.rustup.rs -sSf \| sh` |

**You do not need an API key.** Every worker seat runs on the plan you are already logged
into — `claude` then `/login`, or `codex login`.

The orchestrator has always run your own login, and still does.

### 2. Install and launch

Build the app and its disk image once:

```bash
git clone <this repo> && cd fleetor
npm install
npm run package
```

It prints the paths of `fLeetor.app` and `release/fLeetor-<git sha>-arm64.dmg`, and the
DMG's sha256. Open the DMG, drag FLEETOR to Applications, and launch it from Finder. The
`fleet` CLI ships inside the app, so it runs from anywhere, and it finds your agent CLIs
through your login shell's PATH.

The app is signed ad hoc, not with a Developer ID. An app you built yourself opens as is.
One that was downloaded (a DMG from a teammate or CI) carries a quarantine flag that
Gatekeeper refuses; clear it once:

```bash
xattr -dr com.apple.quarantine /Applications/fLeetor.app
```

To run from source instead, `npm run tauri dev` (see [`docs/developing.md`](docs/developing.md)).

### 3. First launch

The start gate opens before anything spawns, and states what a click will cost.

1. **Pick a folder** — **Choose folder…**, or leave it. With no target it works in a
   seeded testbed at `~/.fleetor/testbed`, a small Python project with a passing test
   suite that is embedded in the binary, so there is nothing to download and nothing of
   yours to break.
2. **Choose each seat's harness and model.** Every seat spends your own plan. A seat on a
   harness this machine has no login for is refused by name, and **Start fleet** stays
   disabled until you fix it.
3. **Start fleet.** Five processes spawn: your own login as orchestrator in the target
   repo, four workers in per-slot git worktrees under
   `~/.fleetor/_shell/worktrees/<target-slug>/`.

To see it work, ask the orchestrator:

```
fleet send 2 "say hello back with fleet reply"
```

and watch worker-2's tab. The message is typed into that terminal — you see it land.

### 4. What it touches, and removing it

Everything FLEETOR owns lives in `~/.fleetor/`: `config.json` (your target), `testbed/`,
and `_shell/` (the socket, the event database, per-worker config directories and
worktrees).

```bash
rm -rf ~/.fleetor && git worktree prune
```

leaves your repo as it was, minus any feature branches you chose to keep. FLEETOR writes
application code only, only on feature branches — never your trunk, never `CLAUDE.md`.

**FLEETOR stores no login token anywhere** (D-225). Each worker reaches the login you
already have by a link: a Claude Code worker's private HOME links your Keychains, a codex
pane links your `auth.json` (D-226). If a login expires, log in again from any terminal;
the panes pick it up. Until the worker sandbox lands (D-228, #92), a worker can read
anything your login can. The start gate says how
many seats will spend your plan before you click, because FLEETOR applies no per-pane
budget, and what an exhausted plan looks like has not been measured. A Claude Code worker whose
last turn ended in an API error shows `errored`; any pane that stops painting shows `quiet`.

### Working on it

`npm run tauri dev`, the zero-token fake-pane run, the test tiers and the probes are in
[`docs/developing.md`](docs/developing.md).

## Layout

```
crates/
  fleetor-core/     contracts: PaneId, Message, FleetEvent, the wire, the briefs
  fleetor-db/       SQLite behind the Store seam — one table, `events`
  fleetor-ipc/      the Transport seam: unix socket, newline-delimited JSON
  fleetor-server/   the hub (routing) and the bus (live event push)
  fleetor-cli/      the `fleet` binary; done.rs runs a receipt's check locally
src-tauri/
  pty.rs            PaneRegistry: N ptys, per-pane channels, coalesced reads
  deliver.rs        one serial writer per pane; the AppCommand receiver
  spawn.rs          how a pane's claude is launched, and what it is told
  fleet.rs          store, bus, hub, target resolution, pane spawning
  prompts.rs        loads ~/.fleetor/prompts/ overrides at bootstrap
  context_gauge.rs  per-worker context estimates from its own transcript
  orphans.rs        startup sweep for panes a crash left behind
  testbed.rs        materializes the embedded fallback project
prompts/            every word a pane is told, as files (D-042) — see prompts/README.md
ui/                 Vite + React + xterm.js
tests/fake-pane/    a pane that is not claude, for zero-token tests
docs/               indexed by docs/README.md
```

State lives in `~/.fleetor/`: `config.json` (your target), `testbed/` (the fallback project), `_shell/` (the socket, the event DB, worker config dirs and worktrees).

## Status

**The pivot is complete and merged, and the Blackboard packages landed on top of it.** FLEETOR previously ran one TUI orchestrator plus four *headless* `claude -p` workers under a sync supervisor, reached through an MCP shim, wrapped in a ticket board with gates and peer review. All of it is gone — see `docs/archive/tui-pivot-plan.md` for why, and D-030 through D-039 in `decisions.md` for each decision. What came after — prompts as files, the command channel, the context gauge, task blocks, receipts and review, the operator as participant, the Fence — is WP-01..09 in `docs/roadmap/00-index.md`, with D-042 through D-056 behind them.

Verified: 226 workspace tests and 442 shell tests, a dozen of them driving five **real ptys**; `tsc --noEmit` clean and `npm run tauri build` producing a running release binary. And the thing no test can prove — five live `claude` TUIs messaging each other through the socket — has been run by hand.

Known gaps, in rough priority order:

- **Broadcast amplification (L5) is mitigated by prompt text, not by a limiter.** Five peers that all answer broadcasts is a token fire. The worker brief says *never reply to a broadcast unless it names you*; there is deliberately no hub-side token bucket, because that is the one mitigation that would sit in the delivery path and refuse sends. It returns only if a real fountain is observed, sized against that measurement.
- **A pane mid-turn still queues messages inside Claude Code**, where we have no visibility. The serial per-pane writer (D-039) fixed the part that was ours; this residual is why `accepted` is the weaker claim.
- The live shakedown (WP-09's second half) is under way but unfinished — one finding closed (D-055); the full loop (vision → task blocks → `/compact` with a logged why → receipt → review → merge) has not yet run end to end. `docs/notes/blackboard-shakedown.md` is the log.
- The coalescing window (~16 ms / 64 KB) is a reasoned guess, not a measurement. No chunks/sec instrument yet.
- `kill_all`'s process-group teardown has not been checked with `ps` after a window close.

## Reading order

1. **`CLAUDE.md`** — orientation, the commands, the conventions, and the documentation system. Auto-loaded if you are a Claude Code session; read it anyway if you are not.
2. **`building.md`** — decision tiers, the seams, the risk register. The invariants in §1 come before everything else.
3. **`docs/developing.md`** — the dev loop, the zero-token run, the test tiers and the probes. Start here if you are about to change something.
4. **`docs/fleet-comms-map.md`** — how a message actually gets from `fleet send` to a terminal; §8 is the walk through the code.
5. **`docs/README.md`** — the index of everything else under `docs/`: the as-built maps, the measurement notes, the roadmap, the archive.
6. **`docs/roadmap/00-index.md`** — the live roadmap: what landed, what's pending, how new work gets filed.
7. **`decisions.md`** — the running log of where defaults lost, and why. Navigate it with `grep "^## D-"`.

Documents under `docs/archive/` describe superseded systems or moments that have passed. They are kept as the record behind decisions that are still in force, not as a description of the code.

## Non-negotiables

Real unmodified Claude Code processes only — the harness lives around `claude`, never inside it. The orchestrator is the operator's genuine interactive TUI. Your repo is never written to except code on feature branches. Nothing may sit between `fleet send` and the target pty that can delay, refuse, reorder, drop or silently alter a message.
