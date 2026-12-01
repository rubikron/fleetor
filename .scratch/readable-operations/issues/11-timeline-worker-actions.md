# 11: Task page — what the worker actually did

**What to build:** Between timeline entries, a collapsed line summarises the owner's tool calls in that stretch, read from its transcript (D-202): `▸ worker-1 · 14 actions · edited notes/baseline.txt · ran git commit, fleet done — by time window, approximate`. Expanded, it lists each call with its time. Harnesses whose transcript FLEETOR cannot read (cursor; codex archives without a rollout) say "actions not available for <harness>". Reuse the transcript readers the gauge, spend and attention already use; do not add a new way of reading vendor files.

Match **mock 3** (both windows).

**Blocked by:** 10.

**Status:** ready-for-agent

- [ ] Claude Code and opencode transcripts produce action lists (tested on fixtures cut from real archived transcripts, redacted).
- [ ] "approximate" label always present; "not available" for unreadable harnesses (test).
- [ ] Collapsed by default; expanding does not reload the page.
- [ ] Matches mock 3, both themes.
- [ ] Definition of done.
