# 14: Availability — record attention changes, show them per setup

**What to build:** From this version on, each run records its panes' attention changes (working, quiet, rate-limited, errored, exited, with times), and the Scoreboard drill-in's Availability block shows per setup: time rate-limited, errored, exited, and their share of seat time, across N runs (D-207). Runs from before say "collecting (recorded from this version on)". Recording is observation only: it never types into a pane, wakes an agent (D-110) or touches the message path (Tier 1.4); D-170's tripwire must still pass.

**Decision needed first (operator):** where transitions are stored — a sidecar `attention.jsonl` per run, archived with it (recommended: no event-schema change, cheap to delete), or a new `FleetEvent` variant in the run log. Record the pick in D-207 before starting.

Match the **Availability** block in **mock 6, middle window**.

**Blocked by:** 09. Storage decided: sidecar `attention.jsonl` (D-207).

**Status:** ready-for-agent

- [ ] Transitions recorded with timestamps for a fake-pane run (test drives paint, quiet and exit).
- [ ] Archived with the run; a run without the record reads "collecting".
- [ ] Shares computed per setup and unit-tested.
- [ ] D-207 updated with the storage choice; D-170's tripwire passes.
- [ ] Matches mock 6 Availability block, both themes.
- [ ] Definition of done.
