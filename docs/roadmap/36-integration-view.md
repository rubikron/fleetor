# WP-36 — The Integration view

status: in-progress size: M
depends-on: 31 (soft: slice 3 deferred there) blocks: —
brief-cost: 0 (no prompt file changes; slice 3, which would change `prompts/orch.md`, is deferred to WP-31, D-181)

## Outcome

The operator sees how the worker branches land in the integration branch while orch keeps doing the merging: ahead and behind against trunk and against `fleet/integration`, the latest receipt and whether the branch has moved since, the verdict, a predicted conflict before anyone merges, and a flag when a merge happened with no receipt or no verdict. The view reads and derives; it decides nothing. It also produces the evidence nobody has yet, how orch's prose merge fares.

## Performance criteria

### Technical

- [x] `cargo test --manifest-path src-tauri/Cargo.toml --test integration`: counts, trunk, prediction, receipt join, and an unchanged HEAD, refs, `status` and object count after a conflicting and a clean prediction.
- [x] The source tripwire fails when `integration.rs` spells a write verb; the object-count test fails when the quarantine env is removed (both shown by mutation).
- [x] `--test integration_view_renders`: every state in the mockup renders from the real component; each assertion was shown to fail on a mutation.
- [x] `--test views` accepts the new rail entry.

### Semantic

- [x] Nothing in the view is a guess: a fact that cannot be read is blank or "not measured".
- [x] No merge control, no verb, no brief change.

## Invariant guardrails

- **Tier 1.1.** The view runs reads only. `merge-tree` writes its tree objects into a scratch directory under `_shell`, never the target's object store (D-183).
- **Tier 1.4.** A Tauri command that reads git and the task chain. It is not on the `fleet send` path, in the hub or in `deliver.rs`.
- **Tier 1.5, 1.6.** "merged", "receipt" and "verdict" are derived from git and the chain on screen and stored nowhere (D-184).
- **Tier 1.8.** The view reports a merge with no review and does not block it (D-049, D-108, WP-06).
- **D-110.** Reads on open and on a 10 s UI timer; nothing starts or wakes an agent (D-185).

## Current state (verified 2026-12-01)

- The merge is prose: `prompts/orch.md:95-109` tells orch to `git -C $I merge --no-ff <branch>` into `~/.fleetor/_shell/worktrees/integration` on `fleet/integration`. Nothing in code checked it.
- `src-tauri/src/placement/mod.rs`: `target_slug`, `worker_branch_prefix`, `worker_branch` (the session level is in code); `Layout::worktree`; `git()` returns success only, so the view has its own output-returning helper.
- `crates/fleetor-core/src/task.rs`: `ChainEntry::Receipt { branch, commit, .. }` and `Reviewed { met, .. }`; `ui/src/fleet/flags.ts` `namedReviewerVerdict`.
- `src-tauri/src/fleet.rs`: `fleet_tasks` is the nearest command; `fleet_integration` sits beside it.
- Views are a closed union: `ui/src/components/Sidebar.tsx` `View`, switched in `ui/src/App.tsx`; `src-tauri/tests/views.rs` reads the union.

## Scope

**In:** slice 1 (the view with counts), slice 2 (conflict prediction, receipt and verdict), slice 4 (merged detection and the two flags). Mockup: [`docs/notes/wp-36-mockup.html`](../notes/wp-36-mockup.html).

**Out:** slice 3, a per-session integration branch and worktree and the brief text that names them: deferred to WP-31, which now owns the integration-path half of its layout work (D-181). A merge button or verb (D-180). The flag on worker cards (D-184). A watcher or refresh button (D-185). Rows for branches of earlier runs, which are History's.

## Design sketch & open questions

- `src-tauri/src/integration.rs`: `snapshot(&Query) -> IntegrationSnapshot`, one `git` helper, no write verbs. Takes the seats' branch names and the receipts as arguments, so tests drive it with scratch repos.
- `fleet_integration(receipts, predict)`: async, runs the snapshot on a blocking thread, returns `None` with no fleet.
- UI: `fleet/integration.ts` joins git rows to the chain (receipt names the branch, else the open task the worker owns); `IntegrationScreen` renders a read state; `IntegrationView` owns the timer.
- Open: orch's merge reliability (D-180), squash or rebase merges read as not merged (D-184), trunk on a feature-branch checkout (D-182).

## Session prompt

```
Read docs/roadmap/36-integration-view.md in full, then building.md §1 and docs/developing.md.
Slice 3 is WP-31's. Do not touch prompts/orch.md or the integration path.
```

## Session exit checklist

- [x] Decisions D-180 to D-185 filed and indexed.
- [x] No verb, prompt or message-path change.
- [x] Mockup updated where the build departed from it.
- [ ] Status → landed once the operator has seen the view against a fleet run.
- [x] `00-index.md` row, graph edge, and WP-31's row note.

## How it landed

Slices 1, 2 and 4 landed together on `feat/wp-36-integration`: one backend module and one view carry all three, so the commits are split by layer rather than by slice. Unverified: a live fleet run (no real sessions were launched); the 10 s timer and the on-open read were not exercised against a running app.
