# `~/.fleetor` — the runtime layout

Everything fleetor writes at runtime lives here, and nowhere else — that is Tier 1.1: `rm -rf ~/.fleetor && git worktree prune` leaves the target repo untouched, minus kept feature branches. This map gathers what was previously spread across the README, `prompts/README.md`, `docs/notes/fence-notes.md` and half a dozen D-entries.

```
~/.fleetor/
  config.json        the operator's target repo, if one is configured
  testbed/           the embedded fallback project (logstat), materialized by
                     src-tauri/src/testbed.rs when no target is set
  runs/              PAST RUNS, the long-term memory (WP-11, D-058/D-059). A
    index.json       sibling of _shell/ rather than a child, because _shell is
                     disposable and this is the part worth keeping. index.json
                     carries the operator's labels and is a CACHE — delete it and
                     list() rebuilds everything but the names.
    <timestamp>/     one directory per archived run, WRITTEN TO BE READ BY AN
      state.db       AGENT: a `cat`/`jq` job, no SQLite and no running app needed
      events.json      the whole log as one JSON array, oldest first; each row is
                       the event as it crossed the wire plus its `seq` and `ts`
                       `ask-*` and `pop-up-*` rows share one number series (D-516)
      starting-instructions/  what each seat was handed at each launch,
                       <seat>-<launch>.md (D-516)
      manifest.json    what the run is, what each file here holds, and what the
                       data does NOT cover
      transcripts/     each pane's own Claude Code session .jsonl files, MOVED
        orch/          here at archive time so they do not accumulate in
        worker-N/      pane-config/. `orch` included since WP-14 (D-062)
  prompts/           OPERATOR OVERRIDES for the shipped prompt files — same names as
                     the repo's prompts/ (orch.md, worker.md, the fragments,
                     launch.conf). Read once at fleet start; absent files fall back
                     to the compiled-in copies. prompts/README.md has the rules.
  projects/          EVERY FLEET'S GIT (D-362). The operator's folder is only the
    <target-slug>/   origin: no fleet branch or worktree is ever written there
      repo/            `git clone --local --no-checkout` of the folder; a fresh
                       fleet fetches the folder's branches first, a reopen does not
      worktrees/
        <sessions>/    one fleet (a lineage): branches fleet/<target-slug>/<sessions>/*.
                       A reopen returns here; deleting the row removes this
                       directory and those branches, keeping branches with
                       unlanded work unless the operator ticks a box (D-446)
          orch/          orch's cwd, detached at the fleet's base commit
          integration/   the fleet's integration branch; landing fetches it (D-266)
          worker-N/      the worker's own branch, started from integration
  _shell/            everything the running fleet owns
    fleet.sock         the unix socket the `fleet` CLI dials (fleetor-ipc)
    state.db           the event log of the LIVE run only — one SQLite table,
                       `events`, WAL mode. Archived to `runs/` when the app
                       quits (D-086), or at the next launch after a crash
                       (D-085)
    run.json           what the live run is: when it started, what it points at
    starting-instructions/  moved to runs/ with the log (D-516)
    panes.pids         the orphan ledger: spawned pids, swept at next startup
                       (src-tauri/src/orphans.rs)
    guardrail.jsonl    the write guardrail's refusal journal (WP-17, D-065): one
                       line per refused tool call, drained onto the Activity feed
                       once a second. Emptied at every fleet start — last run's
                       refusals went to runs/ with the rest of its log
    pane-config/       one CLAUDE_CONFIG_DIR per pane, per lineage (R4): the
      <sessions>/      lineage root's id, shared by every reopen and removed with
        orch/          the row (R15). The seeded .claude.json that gets a pane
        worker-N/      past onboarding, and projects/<cwd-slug>/<session>.jsonl — the transcript the context gauge reads
                       (docs/notes/context-gauge-notes.md) and the one rotation
                       archives. orch/ is WP-14 (D-062); it is also where the
                       write guardrail lives, since this app may write policy here
                       and never into the operator's own ~/.claude:
        settings.json    the PreToolUse hook, merged into whatever the operator
                         has already put there
        write-guardrail.py  the decision, rewritten from the binary every spawn
    home/              the Fence (D-052): a private HOME per worker
      worker-N/        so ~/.ssh and the operator's dotfiles stop resolving by
                       name; exactly one file seeded — .gitconfig, because
                       receipts made worker commits load-bearing
                       (docs/notes/fence-notes.md)
    cargo/             the fleet's CARGO_HOME (D-069). ONE directory, shared by
      bin/             every worker — two concurrent builds serialize on
                       cargo's own package lock, and the per-worker state that
                       does need splitting (target/) already lives in each
                       worktree. bin/ holds eight shims symlinked to the
                       operator's real rustup, and is a rung on the worker PATH:
                       without it a worker gets `cargo: command not found`,
                       because no cargo exists outside the operator's HOME
    rustup/            the fleet's RUSTUP_HOME (D-069) — a MIRROR, not a copy:
      settings.toml    settings copied, one symlink per toolchain into the
      toolchains/      operator's real ~/.rustup/toolchains. 4 KB seeded against
                       the 1.9 GB it points at. It exists because a
                       rust-toolchain.toml naming an uninstalled channel silently
                       downloads one — 35,981 files, measured — and this is what
                       decides whether that lands here or in the operator's home
```

Points that bite:

- **The orchestrator is exempt from most of this.** It runs as the operator's own `claude` — their login, their model, their HOME — in its own worktree of the fleet's clone (D-362), or in the testbed when no folder is set. Only workers get `home/` and worktrees; that asymmetry is the product, not an accident. Since WP-14 it shares exactly one thing with them: a `pane-config/` directory of its own.
- **Workers must not see `ANTHROPIC_API_KEY`.** Every worker runs the operator's own login (D-118); the spawn env is curated in `src-tauri/src/spawn.rs`, and the three env settings there each wedge a pane forever if wrong (`prompts/README.md` names them).
- **`prompts/` overrides take effect at the next fleet start**, not live — they are read once at bootstrap (D-042).
- **The Fence is a fence, not a sandbox** (D-052): name resolution stops; absolute paths, `SSH_AUTH_SOCK` and inherited PATH entries do not. `docs/notes/fence-notes.md` carries the breakage catalogue.
- **A worker's Rust toolchain is the fleet's, not the operator's** (D-069). `CARGO_HOME` and `RUSTUP_HOME` both point under `_shell/`, so a `cargo install` a worker decides to run cannot plant a binary in `~/.cargo/bin` — which is on the *operator's* login PATH — and a toolchain download lands where `rm -rf ~/.fleetor` reaches it. Both measured; neither is something the write guardrail could refuse, because neither command names a path. `orch` gets neither variable: it is the operator's own `claude` and already has their toolchain. With no rustup on the machine both are **absent rather than pointing at nothing**, and the Activity feed says so once — a `RUSTUP_HOME` naming a missing directory makes rustup try to *install* there.
- **The write guardrail is about writes only, and about paths a command *names*** (D-065). Each pane may write under its own cwd and `_shell/`, and nowhere else; reads are not restricted at all. What it cannot see is a write no command states — `cargo build` into `~/.cargo`, and a worker's `git commit` into the target repo's `.git`, both measured in `docs/notes/write-guardrail-notes.md` and both of which a pane cannot work without. `pane-config/` is inside a root and still refused, because a pane that edits its own `settings.json` switches the guardrail off.
- **Nothing under `_shell/` is precious — but `runs/` is** (D-058). `_shell` holds only the live run and the machinery around it, and a deleted `~/.fleetor` costs history, never correctness of the target repo. `runs/` is where that history now accumulates, so it is the one directory here worth backing up.
- **`orch`'s transcript is archived with the run** (D-062, closing the gap D-059 named). It used to sit in the operator's own `CLAUDE_CONFIG_DIR` outside `~/.fleetor`, and this app still does not reach in there — instead `orch` was given a directory of its own at `pane-config/orch/`. **Two environment variables make that safe and they move together:** `CLAUDE_CONFIG_DIR` alone would log `orch` out, because `claude` hashes the config dir into its Keychain service name, and the pane would reach its input box with no credential while every `fleet send` reported `accepted`. `CLAUDE_SECURESTORAGE_CONFIG_DIR` set to the *empty string* selects the operator's own entry. `docs/notes/orch-config-dir-notes.md` measures both, at CC 2.1.224.
- **`orch` does not inherit the operator's Claude Code setup any more** (D-062). User `CLAUDE.md`, skills, subagents, MCP servers, settings and hooks are read from `CLAUDE_CONFIG_DIR`, so `orch`'s are now whatever is in `pane-config/orch/` — which this app seeds with two onboarding keys and nothing else. The operator may put their own files there; nothing else writes into it.
- **Never copy `state.db` on its own.** Between runs it is typically a few KB while the whole log sits in an uncheckpointed `state.db-wal`; a backup that took the one file would capture an empty database. `docs/notes/run-rotation-notes.md` measures this — it is why archiving leaves WAL mode first.
