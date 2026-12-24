# Plan usage per harness (D-304)

**Version-stamped: Claude Code 2.1.358, codex-cli 0.167.0, opencode 2.2.5.** Measured 2026-12-23.

fLeetor reads remaining plan usage from what each harness already writes for its own pane. It calls no usage API and reads no token. `crate::plan_usage::read` returns one reading per harness among the live seats; `fleet_plan_usage` serves it to the status bar.

| Harness | Source | What it holds | Verified |
|---|---|---|---|
| Claude Code | the JSON piped to a `statusLine` command: `rate_limits.five_hour` / `seven_day`, each `used_percentage` (0–100) and `resets_at` (Unix seconds) | 5-hour and weekly windows | live, one turn: both windows present |
| codex | the newest rollout's last `token_count` event: `payload.rate_limits.primary` / `secondary`, each `used_percent`, `window_minutes` (300, 10080), `resets_at`; plus `plan_type` and `rate_limit_reached_type` | 5-hour and weekly windows, plan type, reached flag | read from an existing local rollout, no spend |
| opencode | nothing: `opencode stats` is history and cost, and its database has no quota state | — | a limit only appears as an error string (`OpenCode Go 5 hour usage limit reached`) |

## How Claude Code's reading is captured

Every Claude Code pane's settings get a `statusLine` command that saves its stdin to `<config dir>/fleetor-statusline.json` (through a temp file and a rename). It prints nothing, so the pane's status line is blank. It is never installed over a status line the operator already has in that config dir; that pane then gives no reading and another seat on the same harness can.

The docs list Pro, Max and Ultra plans; Team is not listed. Absent windows mean no reading, never a zero.

## Reached

codex sets `rate_limit_reached_type`; Claude Code is read as reached when a window is at 100%. S5 turns `reached` into a needs-you item.

## What would change this

A harness release that renames these fields; re-run one Claude Code turn with a capture status line and read the newest codex rollout.
