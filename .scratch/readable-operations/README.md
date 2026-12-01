# WP-38 — readable operations: tickets

Fourteen vertical tickets that build the Tasks, Integration and Scoreboard redesign and the start gate's seat hint. Each ticket is meant to be done by one fresh session that reads this README, the ticket, and the sources it names.

## Sources (read before any ticket)

- `docs/roadmap/38-readable-operations.md` — the plan: outcome, invariants, scope.
- `decisions/D-200.md` … `D-208.md` — what was decided and why. They are authoritative; if a ticket and a decision disagree, the decision wins and you flag it.
- `docs/notes/redesign-mockup.html` — the spec. `docs/notes/redesign-mockup-critique.md` explains its visual choices.
- `docs/notes/team-evaluation-research.md` — why the Scoreboard measures are what they are.
- `building.md` §1 (Tier 1 invariants) and `docs/developing.md` (test tiers, render tier, fake-pane run).

## Mock index

`scripts/mockup-shots.sh docs/notes/redesign-mockup.html .scratch/readable-operations/shots/mock` renders `mock-N-{dark,light}.png`:

| N | Screen |
|---|---|
| 0 | Tasks · Now, plus its empty state |
| 1 | Tasks · By goal |
| 2 | Task page |
| 3 | Task timeline excerpts: worker actions expanded (claude) and not available (cursor) |
| 4 | Integration: readiness card and incoming rows |
| 5 | Integration state gallery: conflict card, merged and nothing-to-land rows, no branches, trunk unknown |
| 6 | Scoreboard · Setups, then the drill-in, then the early "not enough data" state |
| 7 | Scoreboard · Teams |
| 8 | Start gate seat hint, three variants |

Open the PNGs with the Read tool and compare against your build. The mockup's example data is illustrative; its layout, hierarchy, words and colours are the spec.

## Working rules

- Branch `feat/production-pass`, worktree `/Users/bubblyducks/harness/fleetor-production-pass`. Commit there, small commits, lowercase prose subject citing `WP-38` and the decision, e.g. `feat: the Scoreboard rows are setups across runs (WP-38, D-204)`. Never push, never touch master, never edit `CLAUDE.md`.
- Pick a ticket whose blockers are all `done`. Set its **Status** to `in-progress`, then `done` with a two-line "How it landed" at the bottom.
- New Tier 2 defaults get a decision from **D-209** upward (next free number; check `decisions/INDEX.md`), with an INDEX row.
- Standing rules: nothing starts or wakes an agent (D-110); nothing sits in the message path (Tier 1.4); nothing writes to the target repo (D-180); messages are "sent"/"accepted", never "delivered"; no composite score, rank number, grade or "best" (D-160, D-206); missing data reads "not enough data", "not comparable", "not available" or "collecting", never a guess.
- Spend no plan usage: use archived runs under `~/.fleetor/runs` (read-only) and `FLEETOR_PANE_CMD=tests/fake-pane/fake-pane.sh`.
- Code comments stay minimal; decisions carry the reasoning.

## Screenshots (every UI ticket)

- Before you change a screen, capture it; after, capture it again; both themes. Until ticket 01 lands there is no harness, so 01 itself is the first user of it.
- Save under `.scratch/readable-operations/shots/NN/` as `before-<view>-<theme>.png` and `after-<view>-<theme>.png` (git-ignored). Read them and compare `after` against the named mock. Fix what differs that the ticket owns.
- Live-window shots need Screen Recording granted to the terminal; if denied, say so and rely on the harness.

## Definition of done (every ticket)

Run from the worktree; all must pass, and report real outcomes:

```
cargo fmt --check && cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --all-targets -- -D warnings && cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test
cargo test --manifest-path src-tauri/Cargo.toml
npx tsc --noEmit -p tsconfig.json
npx vite build
```

- Four `src-tauri` tests that drive the installed codex binary (`codex_trust_gate` ×1, `vendor_binary_tier` ×3) fail on master too; do not chase them, but do not add to them.
- Any markup change needs a render test that fails when the thing it guards is removed (C63; existing ones under `src-tauri/tests/` show the shape).
- If `node`/`npx` are not on PATH, say so and run the same tools through whatever node is available; never report a check you did not run.
