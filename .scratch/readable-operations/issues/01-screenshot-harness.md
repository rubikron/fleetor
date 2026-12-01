# 01: Screenshot harness — the real UI, rendered headless against fixtures

**What to build:** A developer can run one command and get PNGs of every FLEETOR view (Home, Tasks, task page, Integration, Scoreboard, start gate), in light and dark, rendered from the app's own built frontend in headless Chrome. The Tauri bridge is replaced by a stub that answers each command and event from fixture JSON, so no window, no agents and no Screen Recording permission are needed. A second, small script captures the real app window when the OS allows it, and says plainly when it does not.

Why: macOS denies screen capture to the terminal here, and every later ticket must show before/after screenshots of the app next to the mockup.

Notes for the implementer:
- The frontend talks to the shell only through Tauri's `invoke` and `listen`. The stub must cover every command the views call on mount; an unanswered command should fail loudly in the log, not hang.
- Fixtures should be realistic and small: one live run with orch + four workers on mixed harnesses, a handful of goals and tasks across states (taken up, receipt, met, not met, merged), two archived lineages, and integration rows in several states. Derive their shape from the real command return types, and prefer capturing a real response once from an archived run over hand-writing it.
- Choose the view and theme by URL parameters, the way `scripts/mockup-shots.sh` picks a mock. Headless Chrome is at `/Applications/Google Chrome.app`; reuse that script's pattern. Add no npm dependency (C24) unless you record a decision for it.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] One command writes `<view>-<theme>.png` for every rail view plus the task page and the start gate, both themes, into a directory you pass.
- [x] The stub answers from fixtures; a view calling an unstubbed command makes the run fail with the command's name.
- [x] The current Scoreboard, Tasks and Integration screens render with data (not empty or error states) — attach those PNGs as the baseline `before` set in `shots/01/`.
- [x] A live-window capture script exists; on this machine it reports "screen capture not permitted" (or succeeds), never a blank image.
- [x] `docs/developing.md` gains a short section on both scripts; `docs/README.md` indexes nothing new unless you add a doc.
- [x] Definition of done (README).

## How it landed

`scripts/ui-shots.sh <outdir> [view ...]` renders the built frontend in headless Chrome with `scripts/ui-shots/shim.js` standing in for `__TAURI_INTERNALS__` (fixtures hand-written via `gen-fixtures.ts`, not captured; no `ui/src` change); an unanswered command fails the run by name. `window-shot.sh` reports "screen capture not permitted" here; mock PNGs now render to the git-ignored `shots/mock/` because PNGs under `docs/` broke `doc_indexes`.
