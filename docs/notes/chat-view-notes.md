# Chat view: reading each harness's transcript live (WP-44, D-255)

Measured 2026-12-23, read-only, on transcripts already on disk (fleet pane-config dirs and run archives). No harness was run for this note. It records structure and timings only, never transcript content.

## Summary

All three harnesses can be read live enough to render chat, so D-255's reversal ("that harness shows Terminal only") applies to none of them. None stream token by token to disk: text appears when its block or item finishes, a few seconds behind the TUI. Tool cards appear at once in Claude Code and opencode. In codex a command card appears only when the command finishes.

| | Live source | Unit written | Text lag behind TUI | Tool card | Pending permission on disk |
|---|---|---|---|---|---|
| Claude Code 2.1.263–2.1.358 | `<config>/projects/<slug>/<session>.jsonl` | one content block per line | one block (median ~2 s) | at call | no (looks like a slow tool) |
| codex 0.153.4–0.167.0 | rollout named by `state_5.sqlite` | one completed item per line | one item (median ~1–2 s) | at finish (a "running" card from `custom_tool_call`) | approvals never occur (`approval_policy = "never"`) |
| opencode 2.2.5 | `<config>/sessions/ses_<id>.jsonl` (fLeetor's plugin) | one event per line | one block (median 0.2–0.9 s) | at announce, live status | none expected (`permission "*": allow`) |

**Shared reader shape.** Tail one file per pane by byte offset, consume only up to the last newline, ignore unknown record types, and normalise each harness's records into one chat item list (user, fleet message, assistant text, tool card, divider, error). Poll about every 500 ms while a chat view is open. Each harness needs its own parser; pin fixtures per vendor version, since all three formats are vendor-internal.

**Fleet messages vs typed input.** In all three, fLeetor's messages are recognisable only by the `[fleet · <from>] ` / `[fleet · <from> → all] ` prefix (`fleetor-core/src/message.rs`). Several can arrive joined by a blank line in one record (`deliver.rs` `SEPARATOR`), so split on each header. `[fleet · operator]` is the operator through the composer; unframed text is the operator typing in the TUI. Typed text that imitates the prefix cannot be told apart. The brief is never a user record in any harness.

**Waiting states.** No harness records "waiting on the operator". What chat can show: errors that are recorded (Claude Code `authentication_failed` / 401, opencode `session.step.failed` with `provider.*-limit`), Claude Code's `AskUserQuestion` call and its input, and a tool or turn with no update for a while. That last case should read "no update for N s, see Terminal", not "waiting for you", because a long tool looks the same. An explicit signal for Claude Code permission prompts would need a seeded hook (below).

**Open, each settled by one live action in a fleet pane:** what `/clear` writes (all three), the compaction record shapes (codex, opencode), what a hit usage limit writes (Claude Code, codex), and whether Claude Code's `<config>/sessions/<pid>.json` `status` reports a prompt.

## Claude Code

Measured on 105 main-thread pane transcripts, record `version` 2.1.263–2.1.358.

### Where
- `<pane CLAUDE_CONFIG_DIR>/projects/<slug>/<session-uuid>.jsonl`; `<slug>` is the cwd with every non-alphanumeric character replaced by `-`. The filename stem equals `sessionId`.
- Reuse: `GaugeSources::source(pane)` (`context_gauge.rs`, orch has one too), `project_dir` and `latest_transcript` (`placement/claude_code.rs`, private), `read_tail` / `last_turn_ended` for turn state, `Action::of` for tool summaries. There is no incremental reader yet.
- Subagent transcripts are separate files under `<slug>/<session-uuid>/subagents/` (`isSidechain: true`); main files held none.
- `docs/notes/context-gauge-notes.md` describes an older schema.

### Format
One JSON object per line; one assistant line holds one content block; lines of one reply share `message.id`.

| Chat item | Where |
|---|---|
| User message | `type:"user"`, `message.content` string or `[{type:"text",text}]` |
| Message sent mid-turn | `type:"attachment"`, `attachment.type:"queued_command"`, `attachment.prompt`, `attachment.origin.kind` |
| Assistant text | `type:"assistant"`, `message.content[].type:"text"` |
| Tool call | same, `type:"tool_use"`, `.id`, `.name`, `.input` |
| Tool result | `type:"user"`, `message.content[].type:"tool_result"`, `.tool_use_id`, `.content`, `.is_error` |

- Do not drop attachments wholesale: 439 of 440 `queued_command` prompts (mostly fleet messages) appear in no `user` record.
- Skip other attachments, `isMeta`, `thinking` blocks (almost all empty), and other record types (`mode`, `permission-mode`, `system`, `ai-title`, `queue-operation`, `file-history-*`, `cost-state`, `api-request*`, …). `isCompactSummary` and `system`/`subtype:"compact_boundary"` become a "compacted" divider.
- `user` strings starting with `<` are slash-command, bash-mode or notification wrappers (`<command-name>`, `<task-notification>`): render compactly or hide. `[Request interrupted…` marks an interrupt.
- `origin.kind` and `promptSource` do not separate fleet messages from typing, because fleet messages are pasted into the pty; only the prefix does. Fleet slash commands are unframed and look typed.

### Liveness
- Appended during the turn, per content block (verified: a running command found its own `tool_use` on disk before its result). No partial lines for a block.
- `tool_use` → `tool_result` (n=2728): median 0.5 s, p90 13.9 s, max 601 s.
- Previous record → assistant record, median / p90 / max: text 2.0 / 6.2 / 37 s; tool_use 2.2 / 7.0 / 228 s.
- File order is not strictly timestamp order; render in file order.

### Waiting states
| State | On disk |
|---|---|
| Permission prompt | no marker; a `tool_use` with no result, like a slow tool |
| `AskUserQuestion` | the call and its input, so chat can show the question and point to Terminal |
| Login failure | `isApiErrorMessage`, `error:"authentication_failed"`, `apiErrorStatus:401` |
| Usage limit | `error:"rate_limit"` / 429 expected by the code; none in the sample (unverified) |
| Trust dialog | pre-empted by `json_seed.rs` |

- fLeetor seeds only a `PreToolUse` hook. A `PermissionRequest` or `Notification` (`permission_prompt`) hook could write a marker file, cleared on the next tool result; its behaviour under `--permission-mode auto` is unverified.
- `<config>/sessions/<pid>.json` has a `status` (`busy`, `idle`, `shell` seen outside the fleet); whether it reports a prompt is unverified and might remove the need for a hook.

### Reader
- Tail by byte offset; filter by `type` before parsing (one file was 39 MB, 34 MB of it `api-request` records); page the first load from the end.
- Pick the file from the status line's `transcript_path` once S4's status-line capture merges, with `latest_transcript` as fallback; reset on a path change or a shrink.
- `/compact` stays in the same file; resume appends to it. `/clear` is unverified: treat a new newest file as a new session with a divider.

## codex

Measured on 31 rollouts and their state dbs, `cli_version` 0.153.4–0.167.0.

### Where
- `<CODEX_HOME>/sessions/<yyyy>/<mm>/<dd>/rollout-<time>-<thread_id>.jsonl`; `<CODEX_HOME>/state_5.sqlite` `threads.rollout_path` names it.
- Reuse: `STATE_DB`, `latest_rollout` (`placement/codex.rs`, private, picks the newest thread without filtering). `read_usage` re-reads whole files, so chat needs its own incremental reader. codex has no `read_actions`; no recorded reason.
- The rollout is created at the first message (median 84 s after the session starts). Until then chat is empty and should offer Terminal.

### Format
Each line is `{timestamp, ordinal, type, payload, metadata?}`; `ordinal` was gapless. Render from `type:"event_msg"`, `payload.type:"item_completed"`, switching on `payload.item.type`:

| Chat item | `item.type` | Fields |
|---|---|---|
| User message | `UserMessage` | `content[].text` |
| Assistant text | `AgentMessage` | `content[].text`, `phase` (`final_answer`, `commentary`) |
| Command card | `CommandExecution` | `command[]`, `cwd`, `aggregated_output`, `exit_code`, `status`, `duration` |
| Patch card | `FileChange` | `changes.<path>.{type, unified_diff or content, move_path}`, `status` |
| Agent wait/spawn | `CollabAgentToolCall` | `tool`, `status`, `receiver_thread_ids` |
| Reasoning | `Reasoning` | empty text in 787 of 787 |

- `type:"response_item"` repeats the same events at model level, plus `developer` messages and `<environment_context>` user messages that must not be shown. Use its `custom_tool_call` / `function_call` only as a "running" card until the matching `_output` (`call_id`). `CommandExecution.id` is not the `call_id`, so replace the running card by order.
- Skip `session_meta`, `turn_context`, `world_state`, `token_usage_record`, `thread_settings_applied`, `token_count`. `task_started`, `task_complete`, `turn_aborted` drive a working indicator.

### Liveness
- One line per completed item; no streaming, no `item_started`. Line time equals the item's completion time.
- Call → output: median 0.17 s, p90 2.0 s, max 30 s. Before a call nothing is written while the model generates: median 1.9 s, p90 5.5 s, max 67 s. Before an agent message: median 1.1 s.
- fLeetor send → `UserMessage` record (486 matched): median 0.29 s, p90 11 s; the tail is presumably messages queued during a turn (unverified).
- No partial last line in 31 files; flush timing itself is unverified, so consume complete lines only.

### Waiting states
- Approvals: every pane runs `approval_policy = "never"` (all 145 `turn_context` records), so exec and patch prompts should not occur.
- Usage: `token_count` carries `rate_limits.{primary,secondary}.{used_percent,resets_at}` and `rate_limit_reached_type` (null in all 946); what a hit limit writes is unverified.
- Login and trust come before any rollout exists. `request_user_input` is in the tool list; whether it can block a pane is unverified.
- D-236's `OSC 7501 state=idle|working` in the pty stream could drive the working indicator.

### Reader
- Pick the rollout from `state_5.sqlite` (read-only): newest `threads` row by `updated_at_ms` with `thread_source = 'user'`. Re-query each poll; reset the offset when `rollout_path` changes.
- Reopen appends to the same thread, so load from offset 0. `/clear` and `/compact` shapes are unverified.

## opencode

Measured on 18 event files and the vendor db (read-only), opencode 2.2.5.

### Where
- Live source: `<pane config dir>/sessions/ses_<id>.jsonl`, appended by fLeetor's `fleetor-sessions.js` plugin (`SESSIONS_PLUGIN`, `placement/opencode.rs`, D-151), durable events only. `<pane config dir>/current.json` names the current session.
- The archive's `transcripts/<seat>/ses_*.jsonl` is a plain copy (`walk_transcripts`, `runs.rs`), so one reader serves both.
- The vendor db (`~/.local/share/opencode/opencode.db`) also holds fleet sessions but is shared with the operator's own sessions and login tables: do not read it.
- Reuse: `Harness::session_id` (reads `current.json`), `spec().transcript`, `runs::transcript_files_for`; `read_actions` parses the same events but re-reads whole files.
- `current.json` is rewritten on `session.step.started` for the `fleetor` agent only: after `/new`, chat stays on the old session until the first step. A pane with no turn yet has no file.

### Format
Envelope: `id`, `type`, `created` (ms), `data`, `durable.{seq,…}`. `seq` can skip numbers.

| Chat item | Event `type` | Fields |
|---|---|---|
| User message | `session.inbox.enqueued` / `.delivered` | `data.item.payload.text`; `data.inboxID` |
| Turn start / end | `session.execution.started` / `.succeeded` / `.interrupted` | |
| Step end / failure | `session.step.ended` / `.failed` | `data.tokens.*`; `data.error.{type,message}` |
| Assistant text | `session.text.started` / `.ended` | `data.assistantMessageID`, `data.ordinal`; `data.text` on ended |
| Reasoning | `session.reasoning.started` / `.ended` | same shape |
| Tool pending → running | `session.tool.input.started` → `session.tool.called` | `data.id`, `data.name`, `data.input` |
| Tool done / error | `session.tool.success` / `.failed` | `data.content[].text`; `data.error.{type,message}` |

- State comes from the last event per `data.id`; there is no status field. Hide `session.instructions.updated`.
- Unframed text is the operator typing, except fLeetor's `Your context was just compacted. Carry forward: …` (`command.rs`).
- Compaction events: none in the sample (unverified).

### Liveness
- Appended during the turn (`appendFileSync`). Streaming deltas are not durable, so the plugin drops them.
- Gaps, median / p90 / max: text started → ended 0.24 / 1.0 / 2.5 s; reasoning 0.87 / 2.5 / 9.4 s; tool announced → called 0.14 / 0.6 / 1.6 s; called → success 0.09 / 0.14 / 3.1 s. Across the vendor db, a tool can run 79 s at p99.

### Waiting states
- Permission prompts are not expected: seats run `permission "*": allow` with `external_directory: deny`, and the guardrail (D-142, D-239) refuses by throwing, which shows as a failed tool.
- Rate limits are recorded as `session.step.failed` with `data.error.type` (`provider.go-limit`, `provider.free-limit` seen).
- Login failures and TUI dialogs are unverified.

### Reader
- Tail `sessions/<current sessionID>.jsonl`, switch when `current.json` changes, key tool cards by `data.id` and text by (`assistantMessageID`, `ordinal`). Close any open card on `session.execution.interrupted`.
- Streaming text would need the plugin to also write delta events, after one live turn confirms they reach it.

## Clear and compaction, measured 2026-12-24

Live runs, one tiny turn each, record shapes only.

- **codex 0.167.0** (`gpt-6-luna`). `/clear` opens a new rollout, which the state db names. `chat_file` follows it, and the chat page resets. `/compact` writes a top-level `compacted` record (`replacement_history` and other fields), then `event_msg` `item_completed` with `item.type = "ContextCompaction"` and only an `id`. The reader turns that item into a "Context compacted" divider.
- **opencode 2.2.5**. `/new` creates a new session file starting with `session.created`, and `current.json` switches to it, so the chat page resets. `/compact` writes `session.inbox.enqueued` with `item.type = "compaction"` and an empty payload, then `session.compaction.started` (`reason: manual`). The run ended in `session.compaction.failed` with the `provider.quota` error. Both the Go and the free models were out of quota, so a successful run was not observed. Its event, `session.compaction.ended`, is named in the binary next to `started`, `delta` and `failed`. The reader shows `ended` as the divider and `failed` as an error. It skips the empty item and fLeetor's carry-forward text, so a divider is not drawn twice.
