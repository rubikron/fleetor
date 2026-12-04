# 08: Tasks · Now — the work in flight, newest activity first

**What to build:** Tasks gets two top-level tabs, `Now | By goal`, with counts; Now is the default (D-200). Now lists open tasks (taken up, not done or dropped), newest activity first. Each row: `#id` and title; under it the goal crumb and last activity ("worker-2 sent a receipt · 4m ago"); the stage strip; the owner as seat over harness · model; alerts on the right (e.g. "receipt, no verdict from worker-4", exit code). A gold `stale 25m` marker appears after 15 minutes without activity (a named constant). Below the list, "landed this run (n) ›" opens By goal filtered to this run's closed tasks. Now's only filter is owner; New goal / New task stay top right. Empty: "nothing in flight — every task is closed or not yet taken up".

Match **mock 0** (both windows).

**Blocked by:** 07.

**Status:** done

- [x] Ordering, stale threshold and "landed this run" count are unit-tested with timed fixtures.
- [x] By goal is unchanged apart from the tab bar.
- [x] Empty state renders (render test).
- [x] Matches mock 0, both themes.
- [x] Definition of done.

## How it landed

Tasks opens on `Now | By goal`; `ui/src/fleet/now.ts` holds ordering, stale and landed-count (render-probe tested, no TS runner) and Now reuses the strip, pills and edges; rules in D-212. By goal is unchanged apart from the tab bar; shots `tasks`, `tasks-bygoal`, `tasks-empty`.
