# 14: Availability — record attention changes, show them per setup

**What to build:** From this version on, each run records its panes' attention changes (working, quiet, rate-limited, errored, exited, with times), and the Scoreboard drill-in's Availability block shows per setup: time rate-limited, errored, exited, and their share of seat time, across N runs (D-207). Runs from before say "collecting (recorded from this version on)". Recording is observation only: it never types into a pane, wakes an agent (D-110) or touches the message path (Tier 1.4); D-170's tripwire must still pass.

**Decision needed first (operator):** where transitions are stored — a sidecar `attention.jsonl` per run, archived with it (recommended: no event-schema change, cheap to delete), or a new `FleetEvent` variant in the run log. Record the pick in D-207 before starting.

Match the **Availability** block in **mock 6, middle window**.

**Blocked by:** 09. Storage decided: sidecar `attention.jsonl` (D-207).

**Status:** done

- [x] Transitions recorded with timestamps for a fake-pane run (test drives paint, quiet and exit).
- [x] Archived with the run; a run without the record reads "collecting".
- [x] Shares computed per setup and unit-tested.
- [x] D-207 updated with the storage choice; D-170's tripwire passes.
- [x] Matches mock 6 Availability block, both themes.
- [x] Definition of done.

## How it landed

`attention_record.rs` samples the existing fold every 5 s while a run is live and appends changes to `attention.jsonl`, which `runs::stage` archives with the run; core `availability` fills the drill-in's block, and runs without a record read "collecting". D-170's tripwire now covers the recorder; rules in D-207 and D-219.
