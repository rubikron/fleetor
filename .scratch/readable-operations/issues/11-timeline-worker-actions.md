# 11: Task page — what the worker actually did

**What to build:** Between timeline entries, a collapsed line summarises the owner's tool calls in that stretch, read from its transcript (D-202): `▸ worker-1 · 14 actions · edited notes/baseline.txt · ran git commit, fleet done — by time window, approximate`. Expanded, it lists each call with its time. Harnesses whose transcript FLEETOR cannot read (cursor; codex archives without a rollout) say "actions not available for <harness>". Reuse the transcript readers the gauge, spend and attention already use; do not add a new way of reading vendor files.

Match **mock 3** (both windows).

**Blocked by:** 10.

**Status:** done

- [x] Claude Code and opencode transcripts produce action lists (tested on fixtures cut from real archived transcripts, redacted).
- [x] "approximate" label always present; "not available" for unreadable harnesses (test).
- [x] Collapsed by default; expanding does not reload the page.
- [x] Matches mock 3, both themes.
- [x] Definition of done.

## How it landed

`fleet_task_timeline` adds `Extra::Actions` per stretch from `Harness::read_actions` (claude-code, opencode; others "not available") — D-214; `TaskActions.tsx` renders the collapsed line and the six-then-more list. The operator folded the mock-2 task page restyle in here: ✓/○/✗ criteria marks (ticks only where a verdict exists, per D-108), boxed entries, sentence-case sidebar, neutral change links.
