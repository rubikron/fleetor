# FLEETOR

*(working name)*

A local desktop app that runs agent terminals against a git repo you already have, and lets them talk to each other. One is your own login, as orchestrator. The rest are workers — three to start, more when the orchestrator adds them — each in its own git worktree, running on the plan you are already logged into. All of them are **real, interactive TUIs** (`claude`, `codex`) — chat, plan mode, skills and slash commands all work, because each one genuinely is the vendor's own binary.

They coordinate through one command:

```
fleet send 2 "the parser needs the grammar note first"
fleet broadcast "rebasing onto master"
fleet reply "on it"
fleet cmd self "/compact keep the parser design" --why "task block done; the rest is stale"
fleet task post --outcome "the parser accepts nested groups" --crit-t "cargo test -p parser"
fleet task take 3 --files src/parser/ --approach "extend the list rule"
fleet done 3 "cargo test -p parser"
fleet handoff --built "the parser accepts nested groups" --evidence "cargo test -p parser"
fleet seat add --reason "two parsers to write in parallel"
fleet roster
fleet whoami
```

That's the whole agent-facing surface — ten verbs. A message is typed straight into the target terminal — you watch it land.

`fleet cmd` is the one verb that is not a message: it runs `/clear` or `/compact` — and nothing else — in a pane's own terminal, so a worker can prune its own context between tasks. `--why` is required, because the record of *why* the fleet cleared or compacted is the point of the verb (D-045).

`fleet task` is the shared board: the decomposition the fleet agreed on, with each block's outcome and its performance criteria, visible to every pane and to you. It is **a diary, not a dispatcher** — posting a block assigns nobody, nothing is scheduled from it, and a `done` on it is a claim its author made. Assignment is still an ordinary `fleet send` (D-047).

Workers claim tasks themselves and tell everyone what they are about to touch. `fleet done` is the receipt: it runs the task's check in the worker's own worktree, records the exit code, branch @ commit and output tail on the task, and sends the orchestrator one line. A failing check is still a receipt. When a worker has code to land, it asks the orchestrator, who merges it into the fleet's integration branch, never your trunk (D-253, D-326).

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
| **At least one agent CLI, logged in** | `claude`, `codex` or `opencode` installed | see below |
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
3. **Start fleet.** Your own login spawns as orchestrator in the target repo, and three
   workers (more when the orchestrator adds them) in per-slot git worktrees under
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
the panes pick it up.

**Workers run their commands in a sandbox** (D-232, D-239). A worker cannot read your
Keychains, `~/.ssh`, `~/.config` or `~/.codex/auth.json`, and writes only inside its own
worktree. Network differs by harness:

- **Claude Code and codex workers** reach only package registries (npm, crates.io, PyPI,
  Homebrew, ghcr.io) and their own API host (D-233). Hosts added at setup, or `[fence] host`
  in `launch.conf`, add more (D-263).
- **opencode workers** reach nothing but the fleet socket, so `npm install` and the like
  fail there (D-368).
- **No worker can listen on a local port**, on any harness, so a worker cannot run a local
  server (D-368).

Orch is not sandboxed: it is your own session.

**What leaves your machine.** FLEETOR has no telemetry and uploads nothing itself. Each pane
is the vendor's own CLI, which sends your code and prompts to that vendor and spends your
plan. The start gate says how many seats will spend it before you click; FLEETOR applies no
per-pane budget.

### 5. Reporting a bug

Send these:

- `~/.fleetor/_shell/logs/fleetor.log`: the app's own log (D-243). When you start it from a
  terminal, the log goes to the terminal instead.
- For a crash, the newest `fLeetor-*.ips` in `~/Library/Logs/DiagnosticReports/`.
- What you did, the harness for each seat, and `claude --version`, `codex --version` or
  `opencode --version`.

Run archives under `~/.fleetor/runs/` hold your code and transcripts, so send one only if
you are happy to share them.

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

**Invite-only beta** (D-227). A fleet seats Claude Code, codex and opencode, alone or mixed
(cursor was dropped, D-238). The full loop (goal, one task per worker, receipts, review by a
different worker, merge to `fleet/integration`) ran live end to end on 2026-12-08 with all
three harnesses, and again with opencode as orch.

Known gaps:

- Open security issues: #93, #97, #98.
- Two messages that reach an opencode pane within about 70 ms arrive as one.
- Apple Silicon only.

## Reading order

1. **`CLAUDE.md`** — orientation, the commands, the conventions, and the documentation system. Auto-loaded if you are a Claude Code session; read it anyway if you are not.
2. **`building.md`** — decision tiers, the seams, the risk register. The invariants in §1 come before everything else.
3. **`docs/developing.md`** — the dev loop, the zero-token run, the test tiers and the probes. Start here if you are about to change something.
4. **`docs/fleet-comms-map.md`** — how a message actually gets from `fleet send` to a terminal; §8 is the walk through the code.
5. **`docs/README.md`** — the index of everything else under `docs/`: the as-built maps, the measurement notes, the roadmap, the archive.
6. **`docs/roadmap/00-index.md`** — the live roadmap: what landed, what's pending, how new work gets filed.
7. **`decisions/INDEX.md`** — one row per decision; each links to its own file.

Documents under `docs/archive/` describe superseded systems or moments that have passed. They are kept as the record behind decisions that are still in force, not as a description of the code.

## Non-negotiables

Real unmodified Claude Code processes only — the harness lives around `claude`, never inside it. The orchestrator is the operator's genuine interactive TUI. Your repo is never written to except code on feature branches. Nothing may sit between `fleet send` and the target pty that can delay, refuse, reorder, drop or silently alter a message.
