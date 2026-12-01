# 06: Scoreboard · Teams — compare whole fleet compositions

**What to build:** A `Teams` tab beside `Setups` (D-204). One row per fleet composition, named like `opus orch + 4× sonnet` or `opus orch + 2× sonnet + 2× codex`, with runs, tasks, confirmed, rework, interventions per task and cost per accepted. Same small-n rule and divider. When two compositions' confirmed intervals overlap, a muted line between them says "≈ no clear difference on confirmed — the two intervals overlap". This replaces today's "All archived" comparison.

Match **mock 7**.

**Blocked by:** 04.

**Status:** done

- [x] Composition naming is deterministic and tested (same fleet → same name regardless of seat order).
- [x] Overlap line appears exactly when intervals overlap (test).
- [x] Matches mock 7, both themes.
- [x] Definition of done.

## How it landed

Core `team_name` / `teams_filtered` group runs by their recorded seats over the D-215 cache, served by `scoreboard_teams`; `Scoreboard.tsx` gains `Setups | Teams`, with the overlap line from `teamOverlap.ts` and the old `scoreboard_compare` removed. Rules in D-218.
