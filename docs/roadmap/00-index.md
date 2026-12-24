# Blackboard requirements — index

The Blackboard vision, split into nine session-sized work packages. The vision in one line: FLEETOR stops being only a messaging spine and becomes a collaboration system that fosters communication, teamwork, and novel ideas — vision-first problem understanding, task blocks with real performance criteria, context-aware execution, and peer review.

**How to use this directory.** Pick the lowest-numbered `not-started` package whose `depends-on` are all `landed`. Open a fresh Claude Code session against this repo. Paste the package's **Session prompt** section verbatim. Each doc is self-contained: the implementing session needs `building.md` plus the one doc — not the whole of `decisions.md`. New packages start from [`TEMPLATE.md`](./TEMPLATE.md): next number, fill the sections, add a row to the table below and an edge to the graph.

**Launch (2026-12-23):** WP-41..46 (and WP-40 after WP-41) run as parallel sessions; see [`launch-sessions.md`](./launch-sessions.md) for ownership and contracts.

## Operator decisions on record (2026-08-06)

1. **Panes own the entire system prompt.** Switch `--append-system-prompt` → `--system-prompt` so the prompt files *replace* Claude Code's default system prompt rather than appending to it. Owned by WP-02, spike-first (interactive-mode support must be measured, and the replacement must carry whatever CC-default behavior the panes still need). Sanctioned by Tier 1.2 — `building.md:16` places "system prompt" in harness territory.
2. **The Fence is in scope** (WP-08) even though it wasn't in the original dump — the command channel, receipts, and merge flow raise the stakes.
3. **Worktrees stay.** Peer review happens from each worker's own worktree via the shared git object DB; orch merges reviewed branches to `fleet/integration`, never trunk (WP-06). *Validated live and closed — D-048, transcript in `docs/notes/peer-review-notes.md`.*
4. **Task blocks ship as the full package** — verb + event + Tasks UI view in one session (WP-05).

## The packages

| WP | Doc | Name | Depends on | Size | Status |
|----|-----|------|-----------|------|--------|
| 01 | `01-land-context-management.md` | Land `feat/context-management` (prompts-as-files) | — | M | **landed** |
| 02 | `02-vision-culture-briefs.md` | Own the system prompt: vision & culture | 01 | L | **landed** |
| 03 | `03-command-channel.md` | `fleet cmd` — `/clear` + `/compact` with `--why` | 01 | L | **landed** |
| 04 | `04-context-visibility.md` | Context visibility (the Loadout counter + gauge) | 01 | M | **landed** |
| 05 | `05-task-blocks.md` | Task blocks — the blackboard record + Tasks view | 01, 02 (soft) | L | **landed** |
| 06 | `06-receipts-review-merge.md` | Receipts, peer review, and the merge step | 01, 05 | L | **landed** |
| 07 | `07-operator-participant.md` | Operator as participant | 01 | M | **landed** |
| 08 | `08-the-fence.md` | The Fence — private worker HOME | 01 | S/M | **landed** |
| 09 | `09-brief-budget-shakedown.md` | Prompt budget + live shakedown | all | S/M + live spend | **budget half landed** — shakedown half pending operator |
| 10 | `10-ui-architecture-map.md` | The `ui/` architecture map (docs only) | — | S/M | not-started |
| 11 | `11-run-history.md` | Run history — past runs as long-term memory | — | L | **landed** |
| 12 | `12-self-improving-loop.md` | The self-improving loop — **arc doc**, not a package | 11 | XL | **design** — its evaluator parts were removed by D-092, dev mode by D-094 |
| 13 | `13-done-verb.md` | The done verb — `fleet handoff` | — | M | **landed** |
| 14 | `14-orch-transcript.md` | `orch`'s own transcript + config dir | — | M | **landed** |
| 15 | [`../archive/15-evaluator-window.md`](../archive/15-evaluator-window.md) | The evaluator window | 13, 16 | L | **removed** (D-092) |
| 16 | [`../archive/16-dev-mode.md`](../archive/16-dev-mode.md) | Dev mode | — | S/M | **removed** (D-094) |
| 17 | `17-write-guardrail.md` | The write guardrail | 14, 16 | M | **landed** |
| 18 | (from TEMPLATE) | More than one fleet at once | — | L | not-started |
| 19 | (from TEMPLATE) | Orch-to-orch, and its cutoff | 18 | M | not-started |
| 20 | `20-placement-and-the-critic.md` | Placement, and the Critic — **arc doc**, not a package | — | L | **design** — its critic and evaluator parts were removed by D-092; placement stands |
| 21 | [`../archive/21-the-critic-interviews.md`](../archive/21-the-critic-interviews.md) | The Critic interviews, on the operator's word | 20 | L | **removed** (D-092) |
| 22 | (from TEMPLATE) | The evaluator becomes a view | 20 | S/M | **removed** (D-092) |
| 23 | (from TEMPLATE) | The Critic | 20, 22 | M | **removed** (D-092) |
| 24 | `24-multi-tui.md` | Multi-TUI — register cursor through the seam | 25, 30 | M | **dropped (D-238)** — cursor is not a supported harness. Was: in progress, re-measuring the M-series on `2026.10.22-27dcf5f` (`cursor-spike-notes.md`); D-128 runs cursor workers on the operator's real `HOME` |
| 25 | `25-codex-tui.md` | The `Harness` seam, and codex as the first harness through it | 20 | L | **landed** — the seam holds two harnesses, conformance green over all fourteen checkpoints for both. 43 commits, 37 tickets (#14–#48), spec in [issue #13](https://github.com/rubikron/fleetor/issues/13), decisions C1–C68 |
| 27 | `27-reopening-a-run.md` | Reopening a run — History becomes a session switcher | 11, 25 | L | **landed** — S1–S3 for Claude Code; S4 as WP-29; R12's backend enforcement and the R15 lineage test landed in WP-46. Decisions R0–R24, [visual guide](https://claude.ai/code/artifact/5b6ff072-faeb-49cf-9372-73bd41f0776c). R11's harness-authoring guide unfiled |
| 28 | `28-archive-on-quit.md` | The session is archived when you quit | 11, 27 | S | **landed** — D-086; quit verified live 2026-09-11; codex seat's archive verified live 2026-12-23 (`reopen-live-notes.md`); crash path and `tauri dev` restart unchecked |
| 29 | `29-codex-history-parity.md` | codex reaches History parity | 27, 28 | M + live spend | **landed** — on `codex-cli 0.167.0`, in S8 (#129): codex reopen placement test, C39 measured, trust and vendor tier re-measured and green, D-448–D-450; mixed fleet reopened live (D-444). A codex orch gets no fLeetor hook and starts (D-452) |
| 30 | `30-harness-interface.md` | `harness.rs` becomes the interface: one file per harness | 25 | M | **landed** (D-090, D-127) — unblocks WP-24. The seam holds two harnesses but the file layout does not match the trait: `harness.rs` is both the interface and Claude Code's answers, and both vendors' bodies live in shared modules under generic names. Moves each harness's implementation into its own file, puts the machine probe on the trait so the gate stops naming vendors, and points the literals tripwire at the registry so it guards more than one. Spec in [issue #52](https://github.com/rubikron/fleetor/issues/52), decision D-090 |
| 31 | `31-per-session-worktrees.md` | Worker worktrees belong to a session, not to a repo | 27 | M | **landed** — session level (R23, `6ab8451`); every fleet in its own clone with per-session orch, integration and worker worktrees (D-362, S4); lineage-scoped delete keeping unlanded work (D-446) and the pre-clone refusal (D-447) in S8 (#129) |
| 32 | `32-opencode-tui.md` | opencode as a harness: orch and worker seats | 25, 30 | M | **landed** — orch and worker seats verified live 2026-12-08; worker sandbox D-239. Spec in [issue #79](https://github.com/rubikron/fleetor/issues/79), decisions D-140–D-151 |
| 33 | (from TEMPLATE) | Skills and agent roles across harnesses | 24 | L | not-started — future feature. Each vendor keeps skills, subagents and role prompts in its own place and format (Claude Code `.claude/skills` and `.claude/agents`, Cursor `.cursor/rules`, codex `AGENTS.md`). FLEETOR should let the operator define a skill or a role once and place it into whichever harness takes the seat, as it already does for the brief (D-130). 32 is taken by the opencode branch |
| 34 | `34-scoreboard.md` | The Scoreboard: what each seat did, counted | 11, 27, 30 | L | **landed** (slices 1–5, D-160–D-167; the cache slice was skipped, cold open 0.5 s) — a read-only view of per-seat counts and spend that never grades or ranks (D-160). Derived on demand, nothing persisted (D-163). Mockup: [`wp-34-mockup.html`](../notes/wp-34-mockup.html). |
| 35 | `35-attention.md` | Attention — which pane needs me | — | M | **in progress** — S1 (working, quiet, exited), S4 (errored, rate-limited from a Claude Code transcript) and S5 (dock bounce) built, D-170–D-176; needs-operator (S2, S3) deferred until dialog strings are measured |
| 36 | `36-integration-view.md` | The Integration view: worker branches against trunk and the integration branch | 31 (soft) | M | **in progress** — read-only (D-180): ahead/behind, receipt, verdict, predicted conflicts and the "merged, no verdict" flag; orch keeps merging. Slice 3 (per-session integration branch and worktree) deferred to WP-31 (D-181). Decisions D-180–D-185 |
| 37 | `37-install.md` | Install and first run — the bundle, the DMG, a Finder-launched PATH | — | M | **landed, Finder launch unverified** (slices 1-3) — D-190–D-195. Signed release is a recipe in the doc, not built (D-124) |
| 38 | `38-readable-operations.md` | Tasks, Integration and Scoreboard, redesigned for reading; the gate's seat hint | 34, 35, 36 | L | **landed** — 2026-12-01 on `feat/production-pass`; D-200–D-219, D-224 |
| 39 | `39-test-mode.md` | Test mode: an isolated state root, a headless launch, and `off` worker seats | — | M | **landed** (2026-12-01, `feat/wp-39-test-mode`) — requested by fleetor-tester (its PRD, "What fleetor must provide first"). `FLEETOR_TEST_ROOT` relocates everything plus webview storage and orch's integration path, and is hidden from panes; `--launch spec.json` runs the Start button's own launch at boot; `off` worker seats. Decisions D-220–D-223 |
| 40 | `40-growing-fleet.md` | A growing fleet: three workers by default, orch adds seats up to a ceiling, workers request teammates | 39 | L | landed — D-247, D-248 (amend D-099, D-126); gate UI and pick S4's, any-count layout S5's |
| 41 | `41-open-fleet-protocol.md` | Open fleet protocol: mentor orch, self-claim, receipts only, peer review removed | — | L | landed — D-320..D-328 (amend D-184; follow D-252, D-253, D-259) |
| 42 | `42-the-order.md` | The order and the ideation screen | 41 | L | landed (#132, #135, #144; S5 mounts the panel and viewer) — launch session S3; D-251, D-259, D-340–D-348 |
| 43 | `43-goal-first-start.md` | Goal-first start, scouts, seats and limits | 41, 42 | L | in review — #123 merged; D-360–D-368; needs-you wiring, order limits and the 8-worker stepper in review |
| 44 | `44-running-screen.md` | The running screen and the chat view | — | L | landed 2026-12-24 — S5; D-380 to D-385 |
| 45 | `45-review-and-return.md` | After-run review and landing to trunk | 42, 44 | L | landed — review sheet, standing orders, Land to trunk; D-256, D-266, D-400–D-405 |
| 46 | `46-continue-and-reopen.md` | Continue: the returning user and reopen | 29, 31, 45, 44 | L | **landed** — S8, #129, D-440–D-451: Continue with an unsent draft from the rail, History and Home; Home drawn to the hi-fi with in-place delete; R12 in the backend, recorded seats on reopen, live mixed-fleet reopen; "Read the review" and standing orders in the draft (#160); codex orch starts (D-452, #158) |

**WP-26 is deliberately absent.** The parked branch `wp-26-view-resume-past-runs` carries
its own `26-resume-past-runs.md` for an earlier design of the same feature. That work is
preserved and is **not** the basis for WP-27 (operator's call, 2026-09-07); 27 exists so
the two never collide at one number.

WP-13..19 are filed by [`12-self-improving-loop.md`](./12-self-improving-loop.md), which
carries their design, the diagrams and the invariant arguments already had. Write each
package from `TEMPLATE.md` when it is picked up — the arc doc is the input, not a
substitute. **The rewind harness (Stream 3) has no WP number on purpose:** it is a
separate repo that imports nothing from this codebase, and that is what keeps the largest
chunk of the arc incapable of causing core churn.

## Dependency graph

```
WP-01 ─┬─→ WP-02 ─→ WP-05 ─→ WP-06 ─┐
       ├─→ WP-03 ───────────────────┤
       ├─→ WP-04 ───────────────────┼─→ WP-09
       ├─→ WP-07 ───────────────────┤
       └─→ WP-08 ───────────────────┘

WP-10 (docs only, no dependencies — runnable any time)
WP-11 ─→ WP-12 (arc) ─┬─→ WP-13
                      ├─→ WP-14 ─→ WP-17 (blocks any improve run)
                      └─→ WP-18 ─→ WP-19

WP-20 (placement) ─→ WP-25 (the Harness seam lands in placement) ─┬─→ WP-30 (interface-only harness.rs) ─→ WP-24 (cursor)
                                                                 └─→ WP-27 (reopening a run)
WP-30 ─→ WP-32 (opencode — parallel to WP-24)
WP-11, WP-27, WP-30 ─→ WP-34 (the Scoreboard)

WP-35 (attention — no dependencies; needs-operator waits on a measurement spike)
WP-11 (run history) ──────────────────────────────────────────────┘

WP-27 (reopening a run) ─┬─→ WP-29 (codex parity)
                         └─→ WP-31 (per-session worktrees — R23, with R15's delete cascade) ─·→ WP-36 (Integration view; soft — slice 3 deferred to WP-31)

WP-39 (test mode — no dependencies; fleetor-tester waits on it)
WP-39 ──► WP-40 (growing fleet — off seats give the variable roster)

rewind harness (separate repo, no WP — fully parallel, no dependencies)

WP-37 (install and first run — no dependencies)
WP-34, WP-35, WP-36 ─→ WP-38 (readable operations — the redesign)
```

- **Serial spine** (mirrors the session-cycle phases in the vision): 01 → 02 → 05 → 06 → 09.
- **Parallel lanes** after 01: 03, 04, 07, 08 are mutually independent.
- **Recommended solo order:** 01, 02, 03, 04, 05, 06, 07, 08, 09.

## Contention warning — read before running packages in parallel

- WP-03, WP-05, WP-06, WP-07 all edit `prompts/orch.md` + `prompts/worker.md`, `VERBS`, and the clap enum. The validation WP-01 lands **refuses** a prompt that fails to teach every verb, so a verb and its prompt text must move in one commit. Run **at most one verb-adding package (03, 05, 06, 13) at a time**. *WP-07 landed and added no verb — `VERBS` and the clap enum are untouched; it edited both prompt files and `prompts/delivery-contract.md`.*
- **WP-13 landed and added the ninth verb, `handoff` (D-064).** It found the rule's sharpest edge: `require_verbs` validates the rendered **worker** brief against the same `VERBS` list, so an orchestrator-only verb still has to be named in `worker.md` or the shipped template fails its own validation. The verb list is written down in nine places — `VERBS`, the clap enum, `Op`, both prompt files, the pinned literals in `brief.rs` (three of them, including two rewritten-template fixtures) and `src-tauri/src/prompts.rs`'s override fixture. All nine move together or the build is broken between commits.
- **WP-17 is "the write guardrail", not "the fence" (D-065).** `12-self-improving-loop.md`'s stream table calls it the fence; that name belongs to WP-08's private `HOME` (D-052) and one name per concept is a rule this repo keeps. The two are separate mechanisms with separate reversal conditions: the Fence is about *name resolution* for workers only, the write guardrail is a `PreToolUse` hook about *writes* for every pane. It also gained a dependency the arc doc did not have — **WP-14**, because `orch`'s deny rules need the config dir D-062 gave it; that is the second job WP-12 filed WP-14 for. Its spike found a real Fence breakage on the way past (a worker cannot `cargo build`, because rustup resolves `$HOME/.rustup`), which is D-052's to fix and is WP-17's open question 1 — **closed by D-069**, which found the breakage was larger than recorded (under any PATH but an inherited login one, a worker cannot find `cargo` at all) and gave workers fleet-owned `CARGO_HOME` and `RUSTUP_HOME` under `_shell/`. No guardrail root moved.
- **WP-06 landed first, so WP-08 discharged the debt (D-052).** A private HOME drops the global `user.name`/`user.email`, and WP-06 made worker commits load-bearing rather than incidental: the receipt names a commit and the reviewer reads it, so a worker that cannot commit produces a receipt pointing at nothing. WP-08 seeds a gitconfig for exactly this, and re-validated both a real worker commit and a peer's `git diff HEAD...fleet/worker-N` live, under the fenced env — `docs/notes/fence-notes.md` is the transcript; the worktree mechanism `peer-review-notes.md` measured turned out not to route through `HOME` at all, so peer review is unaffected.

## Reconciliation with the autonomy-designs build order

The "FLEETOR — Autonomy Designs" doc (landed by WP-01, at [`./source/`](./source/)) ordered: Fence → Receipts → Shakedown. No conflict: **Fence** is WP-08 intact; **Receipts** is folded into WP-06 (receipts are the evidence the review phase examines — they were never separable); **Shakedown-as-code** moves *after* WP-09, whose manual live pass produces the data that justifies or kills building it.

Deferred, with reasons — do not resurrect without new evidence:

- **Shakedown-as-code, Double Entry** — observer reports; wait for WP-09's manual findings.
- **Callsign's analysis graph** — fails its own weak-model threshold; only the auto reply-tag survived, as a WP-06 stretch item. **Not taken** (D-050): review replies are ordinary sends quoting the task id, which the receipt's first line already makes greppable, and WP-06's prompt budget had nothing left to spend teaching a second tagging convention. **Not taken by WP-07 either** (D-051): that package's whole budget went on one name, one word and one authority clause, and a second tagging convention would have doubled it. Nothing downstream now claims it.
- **Carryover** (handover notes) — its own verdict was "measure restart frequency first"; WP-04 adds the one-line restart counter if trivial, and WP-03's after-`/clear` re-brief rule covers the near-term need.
- **A local filtering proxy for opencode workers** (after launch, D-368): it would give their commands D-233's registries, the reversal D-239 names. Held because Seatbelt would then have to allow every localhost port.
- **Bake-Off, Cheap Twin, Hearsay, Posture Ladder** — rejected upstream in the adversarial review; reasons recorded in the designs doc.

## Standing tensions (every session should know these)

1. **The system prompt is a shared budget — it overran four times, and WP-09 has now closed the audit.** Five packages appended prompt text; each doc carried a `brief-cost` line and WP-09 (budget half, landed) reconciled the sum against `examples/system-prompt-spike/count.py`'s measurement (DeepSeek Flash tokenizer). With `--system-prompt` (WP-02, D-043), the budget is the *whole* prompt, baseline included. Progression: WP-02's 1,637 / 1,115 → WP-03's 1,885 / 1,343 → WP-04's 1,910 / 1,343 → WP-05's 2,228 / 1,591 → WP-06's 2,542 / 1,967 → WP-07's 2,668 / 2,102. **The reconciliation (D-053): the five `brief-cost` guesses summed to 510 tokens combined; the actual combined spend was 2,018 — ~4.0× overall.** WP-04, the one package that added no protocol, landed *under* budget (~0.8×); every package that added a verb or a protocol (WP-03, 05, 06, 07) landed between 3.8× and 4.6×, confirming Q-2/Q-3's reading: **a `brief-cost` line written before the prose is fiction, and a verb costs what its *rules* cost — not what its syntax costs.** WP-09's own conservative wording-only prune recovered a further **−23 orch / −3 worker** (~0.5% of the whole prompt — confirmation, again, that there is essentially no fat left that isn't protocol), landing the budget half at **orch 2,645 / worker 2,099**. A Tier 2 cap is now set (D-053): **orch 2,800 / worker 2,200**, thin headroom above today's measured reality on purpose. *Since superseded three times: D-056 put the operator's full tenets essay into the orch brief, landing orch at **3,366** with the cap restated to **3,500** (worker unchanged at 2,099 / 2,200); D-054 raised the worker window from 128,000 to **500,000** tokens — the percentages below are against the old window; and D-064 (WP-13) added the ninth verb at **+302 orch / +40 worker**, landing at **orch 3,668 / worker 2,139** with the orch cap restated to **3,800**. That last one is the ledger's finding holding on its sixth test: a guess of ~80 against an actual 342 is ~4.3×, inside the 3.8–4.6× band every verb-adding package has landed in.* Contextualized: both figures sit under 2.1% of `WORKER_WINDOW_TOKENS` (128,000, D-046), and no behavioral cost has been observed at either number — that is Q-3's "is this a problem?" answered in measurable terms rather than vibes; see [`OVERNIGHT-QUESTIONS.md`](../archive/OVERNIGHT-QUESTIONS.md)'s resolution note and [`prompt-budget-menu.md`](../archive/prompt-budget-menu.md) for the six costed, protocol-level cut candidates left for the operator to choose from (or not) before or after the live shakedown.
2. **"Better than human work" vs the worker model.** Every worker runs the operator's own login (D-118), and its model is the seat's pick or the login's default (D-126). If a model can't carry peer review or task-criteria judgment, pick a stronger one for that seat — bring the evidence, not the intuition.

## Conventions (all packages)

Feature branches only, never trunk (Tier 1.1). Lowercase prose-y commit messages in repo style, decisions cited by ID. Tier 2 changes get a three-line `decisions.md` entry. Update this index's Status column as the last act of every session.
