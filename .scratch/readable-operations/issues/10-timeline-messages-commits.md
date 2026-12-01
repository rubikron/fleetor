# 10: Task page — messages and commits in the timeline

**What to build:** The task page keeps its layout (the operator likes it) but its timeline also shows (D-202):
- **Messages** that quote the task id (`#5`), as `orch → worker-1: take #5, reviewer will be worker-2 · 15:03`, marked as sent — never "delivered".
- **Commits** on the owner's branch between taken up and done, as `worker-1 committed 0ef0436 baseline check (+1 −0) · 15:04`.

All interleaved by time with the existing chain entries, in the existing timeline style.

Match **mock 2**.

**Blocked by:** 02.

**Status:** done

- [x] Quote matching is tested: `#5` matches, `#50` and `#5a` do not.
- [x] Commits are read-only git reads limited to the task window; no commits → nothing shown, not an error.
- [x] Matches mock 2, both themes.
- [x] Definition of done.

## How it landed

`fleet_task_timeline` reads quoting messages from the run log (timed via `archive::timed`) and `git log` on the owner's branch in the task window (D-210); TaskPage interleaves them by time, names bold sans, hashes mono, messages marked "sent". Also fixed the pre-existing receipt line to "the receipt message to orch was not accepted" (Tier 1.5).
