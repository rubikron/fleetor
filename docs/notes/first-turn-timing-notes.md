# Time from app open to the first agent turn (WP-43)

**Version-stamped: Claude Code 2.1.358, debug build of `s4/goal-first-start`, 2026-12-24.** One run, test mode.

**The machine's share is about 11 s; the rest of the two-minute target is the operator's.** Measured with orch and one worker on Claude Code, launched by `--launch` (the Start button's own launch, D-221), the goal sent over the socket as `operator`.

| Step | Time (ms, epoch) | From app open |
|---|---|---|
| app opens (`_shell/app-open-ms`) | 1798088153740 | 0 |
| Start's launch begins (`run.json` `started_ms`) | 1798088157351 | +3.6 s |
| orch spawned (`pane-state` → spawning) | 1798088157775 | +4.0 s |
| both TUIs painting (first `attention.jsonl` sample) | 1798088162637 | +8.9 s |
| goal accepted into orch (`message` from operator) | 1798088248174 | (operator's time) |
| orch's first assistant record (transcript) | 1798088250642 | goal + 2.5 s |
| orch's reply to the operator (`message`) | 1798088251092 | goal + 2.9 s |

App open to a reachable orch is about 9 s; a goal gets its first turn about 2.5 s later. A first-time operator therefore has roughly 100 s to choose a folder, press Start and type the goal before the two-minute target is missed.

## Caveats

- This machine has all three CLIs logged in, not one; the seats were all Claude Code, so only one harness was probed at bring-up.
- No clicking: the first screen was skipped by `--launch`, so the operator's own time is not in these numbers. Screen control (cmux computer-use) was not set up on this machine.
- The 90 s gap between a reachable orch and the goal is the measurer waiting, not the app.

## The halt, verified in the same run

With `_halt/all` written, orch's `Read` call was refused by the catch-all hook entry (journal: `"tool": "Read", "detail": "halted"`), and orch told the operator what was done and left through `fleet send` (D-363, D-034).

## Re-running

`FLEETOR_TEST_ROOT=<root> fLeetor --launch spec.json`, then `FLEETOR_PANE=operator FLEET_SOCKET=<root>/_shell/fleet.sock fleet send orch "<goal>"`, and read the files named above.
