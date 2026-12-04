# 09: Scoreboard drill-in — the evidence behind a row

**What to build:** Clicking a Setups row expands it (D-204, D-205) to show:
- **Tasks behind these numbers** — newest first, each linked to its task page, with its outcome pill (confirmed, confirmed after rework, needed rework, dropped) and its cost where the unit allows; "… N more".
- **Context** — messages per task, clears/compacts per task, survival after trunk (share of confirmed tasks whose commit reached trunk, via ticket 07's check; "collecting" when none have had the chance).
- **As reviewer** — verdicts given, met count, and met verdicts later contradicted by a reopen, rework, or never reaching trunk, with that definition as a footnote.
- **Guardrail blocks** — refused writes per task from the guardrail log, with the latest example.
- **Head-to-head** — only when two setups worked the same task or goal; one line per pair, labelled as an example, not a comparison.
- An **Availability** placeholder reading "collecting (recorded from this version on)"; ticket 14 fills it.

Match **mock 6, middle window**.

**Blocked by:** 04, 07.

**Status:** done

- [x] Each block's numbers are unit-tested; reviewer reliability and survival use the trunk check.
- [x] Guardrail log missing or unreadable → "not available", not zero.
- [x] Head-to-head absent when no pair exists (test).
- [x] Matches mock 6 middle, both themes.
- [x] Definition of done.

## How it landed

`scoreboard_setup_detail` runs pure core functions (`setup_detail`, `survival`, `reviewer_record`, `guardrail_blocks`, head-to-head) over the D-215 cache plus `stage_facts`; `ScoreboardDrill.tsx` renders the blocks with Availability as a placeholder for ticket 14. No per-task cost (no per-task spend exists). Rules in D-217.
