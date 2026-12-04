# 03: Scoreboard · Setups — rows are setups across runs, with the core measures

**What to build:** Opening the Scoreboard shows one row per setup — role · harness · model, e.g. `worker · claude · sonnet` — counted across every archived lineage and the live run, replacing today's per-lineage seat table and its lineage pill wall (D-204). This ticket ships the first four columns: tasks (n), confirmed, rework, check gap, with the small-sample rule.

Definitions (D-205): confirmed = tasks a setup took up that reached a peer `met` after a receipt with exit 0, over tasks taken; dropped tasks count as failures. Rework = tasks needing at least one `not met` or a release before done. Check gap = receipt exit 0 but peer `not met`. Orch rows show goals met over goals opened instead of confirmed. Credit goes to the seat that owned the task when last taken up (D-161). Reopened runs count once per lineage (D-162).

Small samples: n < 5 → counts only ("2 of 3") with pips, row under a "not enough data (n < 5)" divider. n ≥ 5 → percentage, Wilson 95% interval and "k of n", drawn as a dot with whiskers on a shared 0–100% axis. When every compared interval overlaps, a line says "no clear difference on confirmed". Footnote: "Intervals treat tasks as independent; tasks in one run aren't."

Match **mock 6, top window** and the **early state** (third window).

Notes: the existing scoreboard fold (WP-34) already counts receipts, reviews and claims per seat; regroup it by setup rather than starting over. Keep the computation in pure, unit-tested functions; the UI only renders.

**Blocked by:** 02.

**Status:** done

- [x] Rows are setups across runs; the per-lineage table and pills are gone; seat-level detail is not lost (it moves to the drill-in, ticket 09).
- [x] Unit tests: hand-counted fixtures for each measure, dropped-as-failure, Wilson bounds against known values, the n < 5 switch, orch goals.
- [x] Checked against at least one real archived lineage by hand; note the numbers in "How it landed".
- [x] Matches mock 6 top and early state, both themes (attach shots).
- [x] The existing no-rank render test still passes (rank, best, winner, grade never appear).
- [x] Definition of done.

## How it landed

`fleetor_core::scoreboard::setups` regroups the per-lineage fold by role · harness · model (Wilson 95%, n < 5 → counts and pips), served by `scoreboard_setups`; the per-lineage table, scope tabs, pills, ScoreSpend and ScoreCompare are gone. Hand-checked lineage `2026-10-18T02-07-11Z`: worker sonnet n 14 / confirmed 13 / rework 3 / check gap 3; worker opus 3 / 2 / 1 / 1; orch opus 2 goals, 0 met — fold agrees on every cell (counting rules D-211).
