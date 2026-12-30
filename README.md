# fleetor

*(working name)*

A local desktop app that runs a fleet of agent terminals on a git repository you already have, and lets them talk to each other. One terminal is the orchestrator, `orch`; the rest are workers, three to start and as many as the work needs. Every seat is the vendor's own interactive CLI (`claude`, `codex` or `opencode`) running on the plan you are already logged into, so chat, plan mode, skills and slash commands all work.

The agents coordinate through one command:

```
fleet send 2 "the parser needs the grammar note first"
fleet broadcast "rebasing onto integration"
fleet reply "on it"
fleet cmd self "/compact keep the parser design" --why "task done; the rest is stale"
fleet order draft order.md
fleet ask "keep the old invoices?" --order "every invoice exports" --holds 9
fleet ask done 12 "left out, with a link to support"
fleet task take 3 --files src/parser/ --approach "extend the list rule"
fleet done 3 "cargo test -p parser"
fleet merge 3
fleet handoff --built "the parser accepts nested groups" --evidence "cargo test -p parser"
fleet seat add --seat codex/gpt-5 --reason "two parsers to write in parallel"
fleet roster
fleet whoami
```

Those are all thirteen verbs. A message is typed straight into the target terminal, and you can watch it land.

## A run, start to finish

1. **Start.** Choose a folder. The first screen shows the fleet in one line: orch, one worker, and the harness and model each one runs. Click "change" to set the seats, the number of workers, extra network hosts and how many times a task's check may fail before its worker pauses and you are asked (3 by default). Start clones the folder into `~/.fleetor/projects/<repo>/`. Every branch and worktree the fleet makes lives in that clone, and your folder is not touched until you land (D-362). Nothing is sent at Start: no agent acts until you message orch (D-110, D-360).
2. **The order.** Tell orch the goal in its chat. Orch drafts a one-page order beside the conversation, with your intent (purpose and end state), a check, and, for larger work, assumptions, blocks and the workers it wants, each with a harness, a model and a reason (D-507). You approve it once; the workers start and every seat is told. Later changes come as numbered amendments that you accept or reject (D-340–D-348).
3. **The work.** Orch posts goals and tasks on a shared board and assigns nobody. A worker claims a task with `fleet task take`, which puts a backbrief on the board: the files it will touch and its approach. Orch gets a line for every change a worker makes to the board; the other workers read it when they need to (D-501). The board shows who is doing what and decides nothing (D-320–D-328). Orch can add workers mid-run with `fleet seat add`, several at once, on the harness and model it picks, with no cap (D-247, D-498, D-507). When a worker reaches its usage limit, orch can carry on with it as another harness or model, in the same worktree and with the same tasks (D-508).
4. **Receipts and merges.** `fleet done` runs the task's check in the worker's own worktree and records the exit code, the branch and commit, and the end of the output. A failing check still makes a receipt. A worker with code to land merges it with `fleet merge` into the fleet's integration branch, never your trunk. Workers ask each other to check work before it merges when it matters; no one has to approve it (D-512).
5. **The running screen.** Needs-you lists what only you can settle: a plan limit reached, a question from orch that puts the order at stake, an amendment waiting, a seat added, a prompt in a pane. Next to it are activity lanes, goal tiles and one row per seat. Open any seat as Chat, read live from the harness's own transcript, or as Terminal, the real TUI (D-380–D-385). A limit breach pauses the panes at their next tool call until you raise the limit or keep the pause.
6. **Review and land.** When the run stops, the review sets the order against the outcome and lists findings. Accept a finding as a standing order and it carries into this project's next orders. Land to trunk merges the fleet's integration branch into your folder's trunk. It refuses when a conflict is predicted, and only you can press it (D-266, D-400–D-405).
7. **Continue.** Home shows the last run. Continue reopens every seat as it was left and puts a draft in orch's message box: the goal, the open tasks and the project's standing orders. Nothing reaches a pane until you send it (D-440–D-446).

`fleet handoff` is orch's alone. It says the whole goal is met, with what was built and how to check it. It is recorded and verified by nothing, which is why it must name its evidence (D-064). `fleet cmd` runs `/clear` or `/compact`, and nothing else, in a pane's own terminal, and `--why` is required (D-045).

Tauri 2 · Rust · React · macOS-first. `rm -rf ~/.fleetor` removes everything it made.

## How a message travels

```
  ┌──────────────┬──────────────┐
  │              │ [1][2][3]…   │      fleet send 2 "…"
  │     orch     │              │             │
  │              │  worker-2    │             ▼
  │              │              │      unix socket ──▶ Hub
  │              │              │                       │
  └──────────────┴──────────────┘      AppCommand::Deliver
         ▲                                              │
         └────── pty://output/orch ◀── PaneRegistry ◀────┘
                                            │
                              bracketed paste + CR into the pty
```

One pty per seat. The `fleet` CLI runs inside a pane's shell tool and dials a unix socket. The hub decides where the message goes and asks the app to type it. The app writes it into the target pty as a bracketed paste, then reports whether the bytes were queued. Only then does the hub write the message to the log, so the log records what happened, never an intention.

**`accepted`, never `delivered`.** A zero exit means the bytes reached a live terminal. It does not claim the model there read them, and nothing in the UI says so.

**Nothing may delay, refuse, reorder, drop or throttle a message.** There is no timeout between `fleet send` and the pty, no queue, no idle guard and no rate limiter (D-034).

## Run it

macOS on Apple Silicon. The app runs locally and uploads nothing itself; each agent CLI talks to its own vendor.

### 1. What you need

| | | |
|---|---|---|
| **Xcode command line tools** | `xcode-select -p` | `xcode-select --install` |
| **At least one agent CLI, logged in** | `claude`, `codex` or `opencode` installed | see below |
| To build it yourself: **Node** 18+ and **Rust** 1.80+ | `node --version`, `rustc --version` | [nodejs.org](https://nodejs.org), `curl https://sh.rustup.rs -sSf \| sh` |

**You do not need an API key.** Every worker seat runs on the plan you are already logged
into — `claude` then `/login`, `codex login`, or `opencode auth login`.

### 2. Install and launch

Build the app and its disk image once:

```bash
git clone <this repo> && cd fleetor
npm install
npm run package
```

It prints the paths of `fleetor.app` and `release/fleetor-<git sha>-arm64.dmg`, and the
DMG's sha256. Open the DMG, drag fleetor to Applications, and launch it from Finder. The
`fleet` CLI ships inside the app, so it runs from anywhere, and it finds your agent CLIs
through your login shell's PATH.

To run from source instead, `npm run tauri dev` (see [`docs/developing.md`](docs/developing.md)).

### 3. First launch

Choose a folder and press Start (⌘↩). A seat on a harness this machine has no login for is refused by name, and Start stays disabled until you fix it. Orch opens in its chat; tell it what you want built. The steps after that are in [A run, start to finish](#a-run-start-to-finish).

### 4. What it touches, and removing it

Everything fleetor owns lives in `~/.fleetor/`: `projects/` (each fleet's clone, its
branches and worktrees), `runs/` (past runs) and `_shell/` (the socket, the event database
and per-seat config). [`docs/runtime-layout.md`](docs/runtime-layout.md) maps it.

`rm -rf ~/.fleetor` leaves your folder as it was. The fleet writes only in its clone, and
your folder's trunk changes only when you press Land to trunk.

**fleetor stores no login token anywhere** (D-225). Each worker reaches the login you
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

Orch is not sandboxed: it is your own session. No seat can open a question dialog in its
pane; questions to you arrive as messages (D-333).

**What leaves your machine.** fleetor has no telemetry and uploads nothing itself. Each pane
is the vendor's own CLI, which sends your code and prompts to that vendor and spends your
plan. The first screen says how many seats will spend it before you click. fleetor sets
no limits of its own (D-510); your plan's are the only ones.

### 5. Reporting a bug

Send these:

- `~/.fleetor/_shell/logs/fleetor.log`: the app's own log (D-243). When you start it from a
  terminal, the log goes to the terminal instead.
- For a crash, the newest `fleetor-*.ips` in `~/Library/Logs/DiagnosticReports/`.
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
  fleetor-core/     contracts: panes, the wire, the briefs, the order, the task fold, needs-you
  fleetor-db/       SQLite behind the Store seam — one table, `events`
  fleetor-ipc/      the Transport seam: unix socket, newline-delimited JSON
  fleetor-server/   the hub (routing) and the bus (live event push)
  fleetor-cli/      the `fleet` binary; done.rs runs a receipt's check locally
src-tauri/
  placement/        one file per harness behind the Harness seam; spawn, seeding, clones
  pty.rs            PaneRegistry: one pty per seat, coalesced reads
  deliver.rs        one serial writer per pane; the AppCommand receiver
  fleet.rs          store, bus, hub, the start gate, seats
  review.rs         the after-run review; land.rs lands to trunk
  continuing.rs     Home's last-run card and Continue
prompts/            every word a pane is told, as files (D-042) — see prompts/README.md
ui/                 Vite + React + xterm.js
tests/fake-pane/    a pane that is not an agent, for zero-token tests
docs/               indexed by docs/README.md
```

## Status

Pre-release, built from source. A fleet seats Claude Code, codex and opencode, alone or
mixed. The launch packages (WP-40 to WP-46) have landed; `docs/roadmap/00-index.md` has
the state of each.

Known gaps:

- Apple Silicon only, and the DMG is not yet signed (`docs/release-signing.md`).
- Two messages that reach an opencode pane within about 70 ms arrive as one.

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

Real, unmodified vendor CLIs only: fleetor lives around each one, never inside it. The orchestrator is the operator's own interactive session. Your folder is never written to until you land. Nothing may sit between `fleet send` and the target pty that can delay, refuse, reorder, drop or silently alter a message.
