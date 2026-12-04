# 04: Scoreboard · Setups — interventions, cost, time; one-column sort; filters

**What to build:** The Setups table gains its last three columns and its controls (D-205, D-206):
- **interventions per task** — the operator's messages, comments and flags aimed at that seat or its tasks, over tasks taken; plain number plus "k of n tasks", no colour; counts only under n = 5.
- **cost per accepted task** — spend including failed tasks, over confirmed tasks, only within one unit: Claude Code "$0.31 list price"; opencode "tokens only"; codex "not comparable"; cursor "not available" (D-164, D-165).
- **median time** from taken up to met.
- Clicking a column header sorts by that measure alone; default order is fixed (orch first, then harness, model). Rows under n = 5 stay below the divider whatever the sort. Update D-160's render test to allow the sort while still forbidding rank words.
- Filters: repo (all repos or one) and time (all, 30d, 7d).

Match **mock 6, top window** (caret on "cost per accepted").

**Blocked by:** 03.

**Status:** done

- [x] Unit tests for interventions, cost per accepted (failed spend included; mixed units refuse to sum), median.
- [x] Sorting by each column works; small-n rows never rise above the divider (test).
- [x] Filters change the rows and n; an empty filter result says so.
- [x] Matches mock 6 top, both themes.
- [x] Definition of done.

## How it landed

Core adds interventions, cost per accepted and median time with repo/time filters; `scoreboardSort.ts` sorts one column client-side and keeps n < 5 below the divider; the D-160 render test scans every sorted render for rank words. Archived lineages are cached in shell memory (filter click 9.5 s → 25 ms). Rules in D-215.
