# C39 sufficiency: do `sqlite_home` and `log_dir` relocate codex's stores?

`codex-cli 0.167.0`, 2026-12-23. WP-29 gap 4. Zero tokens. Re-runnable: `examples/codex-spike/c39_probe.py`.

**Mostly answered.** Six of codex's stores move with the two keys, and the thread store is the one this probe cannot reach. With `CODEX_HOME=A`, `sqlite_home=B` and `log_dir=C`, a TUI opened on a pty and killed before any input wrote:

| Where | What landed (measured) |
|---|---|
| `B` (`sqlite_home`) | `state_5`, `goals_1`, `memories_1`, `queue_1` (`.sqlite`, each with `-wal`/`-shm`) |
| `C` (`log_dir`) | `logs_2.sqlite`, `codex-tui.log` |
| `A` (`CODEX_HOME`) | no store: only `installation_id`, `skills/.system/`, `.tmp/`, `tmp/` |
| operator's `~/.codex` | nothing newer than the probe (checked by mtime) |

**Not measured: `thread_history_<n>.sqlite`.** It isn't created until the first turn, so a zero-token launch never writes it. Reading the code doesn't settle it either, because the store's location isn't documented. The live reopen run (D-444) settles it: after the run, codex's `session_id` is read from the seat directory, which is `sqlite_home`. If the thread store landed anywhere else, the reopen gate refuses that seat (R19).

**Version moved.** D-089 checked the resume flags on 0.153.4. Re-read from `codex resume --help` on 0.167.0: `[SESSION_ID] [PROMPT]`, `-c`, `-m, --model` and `--dangerously-bypass-hook-trust` are all still options of `resume`. The binary still contains `resume_cwd`. Its behaviour on 0.167.0 is the live run's check (b), not this note's.

Resolved per D-240: `~/.local/bin/codex` → `~/.codex/packages/standalone/releases/0.167.0-aarch64-apple-darwin/bin/codex`. The `codex` first on `PATH` is a cmux shim.
