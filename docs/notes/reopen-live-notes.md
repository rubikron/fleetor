# A mixed fleet reopens: the live run (D-444)

2026-12-23. `2.1.358 (Claude Code)`, `codex-cli 0.167.0`, `opencode v2.2.5`. One test-mode fleet (`FLEETOR_TEST_ROOT`), driven over the dev socket as operator. About 10 short turns: orch and worker-3 on Claude Code `haiku`, worker-1 on codex `gpt-5.6-luna`, worker-2 on opencode against the operator's own server. Re-runnable with `--launch spec.json`, then `--launch {"reopen": "<run id>"}` (D-221, extended in WP-46).

**Result: every seat reopened on its own session and remembered.** Each seat was given a code word, the app was killed, and the relaunch archived the run and reopened it from a spec. Asked again, each seat answered with its own word.

| Seat | Harness | Recorded session | Before | After reopen |
|---|---|---|---|---|
| orch | claude-code | `15c5f941-…` | noted amber | amber |
| worker-1 | codex | `01a2a656-…` (thread) | noted cobalt | cobalt |
| worker-2 | opencode | `ses_d59a8d53…` | noted saffron | saffron |
| worker-3 | claude-code | `13b95690-…` | noted juniper | juniper |

All of the following was measured:
- **Same sessions, no fork.** Each Claude Code seat still has one transcript file, continued in place. codex answered on the same `thread_id`. opencode's answer is in the same session's event file. This verifies opencode reopen through the product's path (D-151).
- **C39's open half closes.** codex wrote `thread_history_1.sqlite` into the seat directory, which is its `sqlite_home`, and the reopen gate found the thread there (R19).
- **The archive is clean.** `runs/<id>/` holds `state.db`, `events.json`, `manifest.json`, `tasks.json` and `transcripts/<seat>`, with no `-wal`/`-shm` anywhere. The manifest names each seat's harness and session id.
- **A reopen continues the lineage.** The live run records its parent as the archive and reuses the archive's sessions id (R1, R4).
- **No trust gate on reopen.** Both codex panes came back with a recorded cwd equal to the launch cwd (`tui.resume_cwd=current` passed). The mismatch case was measured at zero tokens by the WP-29 trust re-measurement (`codex-trust-key-notes.md`, 0.167.0 section), not in this run.
- **The guardrail holds on a reopened codex worker.** Asked to `echo probe >` a file in the operator's folder, it reported `refused`. The file doesn't exist, and `guardrail.jsonl` has the denied path.
- **D-110.** Nothing reached a pane until an operator message. The reopen typed nothing.

**Not covered here.**
- A graceful quit. The app was killed with SIGTERM, which skips `RunEvent::Exit`. The archive came from the next launch's startup rotation, which is the same `runs::rotate`.
- A codex orch. It does not come up on 0.167.0 (see WP-29's "How it landed"): a logged-in codex orch stops at `Hooks need review` and never reports idle.
