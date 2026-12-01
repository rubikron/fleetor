# The Scoreboard: what the vendors write, and what it costs to read

**Measured 2026-12-01 on `~/.fleetor/runs` (31 archives, 15 lineages, 874 MB, read-only), Claude Code 2.1.x transcripts, codex 0.x `state_5.sqlite`, opencode 2.2.5 plugin streams.** WP-34, D-163 to D-166. Zero tokens spent: only archived files were read.

## Claude Code

- A `cost-state` line (`totalCostUSD`, per-model `modelUsage`, `hasUnknownModelCost`) is written when a session ends, in the last few lines, after the final assistant line. A running session has none.
- It is cumulative across reopens: archive 2026-10-18T02-07-11Z and its child 2026-11-04T23-45-25Z hold the same figures for the same sessions (orch 15.87, worker-1 4.43, worker-2 20.66, worker-3 4.79 USD), so a run's share is its figure minus the same session's earlier one.
- Per-call usage (assistant lines, deduplicated by `message.id`) undershoots the vendor's own total, so it is used only for a session with no cost-state and for the per-task timeline.
- `compact_boundary` system lines are the vendor's compaction count.

## Cold-open time (slice 6 gate)

Opening the Scoreboard for every lineage runs `scoreboard::archived` once per History row: 15 lineages, a log read, a `tasks.json` merge and a transcript scan per seat (tail read for the cost-state, a streaming byte search for compactions). Release build, first pass 0.49 s, second pass 0.39 s; the whole *All archived* comparison (`compare_all`, which runs that read for each lineage and groups them) took 0.50 s. Disk cache was not dropped (`purge` needs root), so the first pass is cold only for archives not touched in this session. The 2 s gate was not reached, so slice 6's cache was not built.

## Hand check of the comparison (slice 5)

Archive 2026-10-17T22-46-58Z (21 chain records): 3 goals (#1, #5, #11), 18 tasks of which 17 were taken up in the lineage. Counted independently from its `tasks.json` with a short script (take-up, last receipt, last review after it, per D-161), then compared with the goal view:

| goal | tasks | accepted | rework rounds | receipt only |
|---|---|---|---|---|
| #1 | 3 | 3 | 1 | 0 |
| #5 | 5 | 5 | 1 | 0 |
| #11 | 9 | 9 | 3 | 0 |

The view's rows are identical. Its tokens column is unavailable for each goal because worker-1 is a codex seat with no per-call record, and the unattributed remainder (tokens in no task's window) is listed for the three Claude seats.

## Not measured

- A truly cold disk read of all 874 MB.
- Whether Claude Code flushes `cost-state` on `/clear` or after a crash: a crashed seat shows tokens and no price, which is what the reader does with a transcript that has none.
- Plan usage as a share of the subscription limit: no local source was found.
