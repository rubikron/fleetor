# Measuring a multi-agent coding team — research notes (2026-12-01)

Desk research by a Sonnet subagent for the Scoreboard redesign. Several sources were search snippets only; those are marked provisional below. Nothing here was measured on FLEETOR data.

## Metrics, ranked for the seat-choice decision

| # | Metric | Definition | Data |
|---|---|---|---|
| M1 | Independently confirmed completion | tasks taken up that reached done with a peer `met` and a receipt `exit 0`, over tasks taken up; dropped tasks count as failures | exists |
| M2 | Rework rate | share of taken-up tasks with ≥1 `not met`, release or reopen before done; plus review rounds per accepted task | exists |
| M3 | Cost per accepted task | spend (incl. failed tasks) over M1's numerator; only within one cost unit, else "cost not comparable"; window attribution is approximate | Claude cheap to add, others partial |
| M4 | Check-honesty gap | receipt `exit 0` but peer `not met`, per seat | exists |
| M5 | Goals met per goal opened | orch-level outcome per orch model | exists, tiny n |
| M6 | Coordination overhead | messages + clears/compacts per accepted task; context only, never good/bad | exists |
| M7 | Survival after merge | accepted tasks merged with no revert/follow-up fix on the same paths within N days; operator's trunk merge as ground truth | new capture |
| M8 | Wall-clock per accepted task | median taken-up → final met | exists |

## Added by the operator (2026-12-01, unsourced reasoning)

| Measure | Definition | Data |
|---|---|---|
| Operator interventions per task | the operator's messages, comments and flags at that seat or its tasks, over tasks taken | exists |
| Reviewer reliability | a seat's met verdicts later contradicted by a reopen, rework, or never reaching trunk | mostly exists; trunk via D-201 |
| Guardrail blocks | writes the guardrail refused, per task | exists (`_shell/guardrail.jsonl`) |
| Availability | share of seat time rate-limited, errored or exited | new capture (D-207) |

Adopted as D-205 (interventions a column; the other three in the drill-in).

## Start gate vs Scoreboard

- Gate, one line per seat: M1 and M3 only, e.g. `7/9 confirmed (45–94%) · ~$0.31 per accepted task · 4 runs`; below the minimum n, only `3 tasks so far`.
- Scoreboard: one row per (role, model, harness); M1 with interval, M2, M4, M3, M8 median, M6 as counts; every cell drills to its tasks; a paired view of tasks two setups both attempted. Sort by one column at a time; no composite, no rank.

## Small samples

- n < 5: counts only. n ≥ 5: rate with a Wilson 95% interval (Brown, Cai & DasGupta 2001, provisional). The cutoff of 5 is a judgement, unsourced.
- Say one setup differs from another only when intervals do not overlap; otherwise "no clear difference".
- Tasks from one run or goal are correlated; the intervals assume independence, so the screen says so.
- With ~11 tasks archived, most cells will honestly read "not enough data".

## Difficulty

- Do not estimate difficulty from outcomes (IRT needs many models × many items).
- Compare within the same task or goal (retaken tasks, the same goal run on two setups); stratify by goal size, files touched, check type.
- Cheap capture: an orch-set small/medium/large tag at task open, shown as a stratum, never a weight (unsourced).

## Avoid

Composite scores or ranks; raw token totals across harnesses; lines/commits/messages as productivity; receipt exit-0 rate alone; pass@k; means of cost or time.

## Sources

Read: MAST failure taxonomy https://arxiv.org/abs/2503.13657v3 · SWE-Effi https://arxiv.org/html/2509.09853v2.
Provisional (snippets): Brown/Cai/DasGupta https://www.doi.org/10.1214/SS/1009213286 · Agresti & Coull https://math.unm.edu/~james/Agresti1998.pdf · SWE-bench Verified costs https://hal.cs.princeton.edu/swebench · LLM-judge bias https://arxiv.org/pdf/2604.16790, https://arxiv.org/pdf/2603.00539 · AIDev https://arxiv.org/html/2602.09185v1 · scaling agent systems https://arxiv.org/abs/2512.08296 · IRT https://arxiv.org/html/2505.15055v3, https://arxiv.org/html/2509.11106v1.
Unsourced: DORA mappings, the n=5 cutoff, the cost-split rule, the size tag, same-model reviewer leniency.
