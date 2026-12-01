# 06: Scoreboard · Teams — compare whole fleet compositions

**What to build:** A `Teams` tab beside `Setups` (D-204). One row per fleet composition, named like `opus orch + 4× sonnet` or `opus orch + 2× sonnet + 2× codex`, with runs, tasks, confirmed, rework, interventions per task and cost per accepted. Same small-n rule and divider. When two compositions' confirmed intervals overlap, a muted line between them says "≈ no clear difference on confirmed — the two intervals overlap". This replaces today's "All archived" comparison.

Match **mock 7**.

**Blocked by:** 04.

**Status:** ready-for-agent

- [ ] Composition naming is deterministic and tested (same fleet → same name regardless of seat order).
- [ ] Overlap line appears exactly when intervals overlap (test).
- [ ] Matches mock 7, both themes.
- [ ] Definition of done.
