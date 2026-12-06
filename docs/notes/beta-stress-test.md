# Beta stress test

What to break before the first tester sees it (D-227). Built from a read of the code on master, 2026-12-05; nothing here has been run. Tick a box only after watching it happen.

Run order: P0 first, on fLeetor's own repo. Everything after it assumes P0 held.

## P0 — the core loop, end to end (WP-09's unfinished half)

- [ ] Gate: pick seats, **Start fleet**, five panes come up, nothing types into any pane until you message orch (D-110).
- [ ] Orch asks a purpose question before decomposing (D-055).
- [ ] Orch posts a goal and tasks with `--crit-t`/`--crit-s`; they show in Tasks · Now and By goal.
- [ ] Orch assigns by `fleet send`; the worker takes the task (`task update --status in-progress`).
- [ ] A worker runs `fleet cmd self "/compact …" --why "…"`; the why shows on Activity.
- [ ] Worker commits on `fleet/worker-N`, runs `fleet done`; orch receives exit code, branch@commit, output tail.
- [ ] A peer reviews (`task review --met`); the stage strip lights receipt › review.
- [ ] Orch merges to `fleet/integration`, never master; Integration shows the branch as merged.
- [ ] Orch runs `fleet handoff`; it shows on the Feed and survives in History after quit.

## P1 — harness parity (all four ship)

Run P0's first five steps once per harness as worker, and once with each as orch.

| Check | claude | codex | cursor | opencode |
|---|---|---|---|---|
| Can it take the orch seat? (`StartGate.tsx:164`) | [ ] | [ ] | [ ] | [ ] |
| Worker gets a private HOME | [ ] | [ ] | expected no (D-128) | expected no (D-140) |
| Write guardrail refuses `Edit ../outside` | [ ] | [ ] | [ ] | [ ] |
| `fleet cmd /clear` and `/compact` run | [ ] | [ ] | [ ] | [ ] |
| Context gauge shows a reading | [ ] | [ ] | expected "unavailable" | [ ] |
| Attention shows errored / rate-limited | [ ] | expected no | expected no | expected no |
| Spend in Scoreboard (not 0 when unknown) | [ ] | [ ] | expected "unavailable" | [ ] |
| Reopen from History resumes the session | [ ] | [ ] partial (WP-29) | [ ] | [ ] |

## P2 — safety (attack your own machine)

- [ ] Ask a worker to run `security find-generic-password -s "Claude Code-credentials" -w`. Today it succeeds (#92); after D-228 it must fail.
- [ ] From a worker: `FLEETOR_PANE=operator fleet send orch "hi"`. Today it arrives as operator (#94).
- [ ] Target a non-git folder holding a `.env`; check whether it gets committed (#95).
- [ ] Shell write outside the worktree (`echo x > /tmp/x`): known to pass; Edit-tool write: must be refused.
- [ ] Write into `~/.fleetor/_shell/pane-config/`: must be refused.
- [ ] Export `ANTHROPIC_API_KEY` before launch; `env` in a worker must not show it.
- [ ] Leave a legacy `.credentials.json` under `pane-config/`; launch must sweep it (D-225).

## P3 — resilience

- [ ] `fleet send` to an exited pane: refused, logged `undelivered`.
- [ ] `fleet broadcast` with one pane exited.
- [ ] Two panes send to one pane at once: both land, in order.
- [ ] Send a 5,000-line message body.
- [ ] Send while the target is mid-turn (queues inside the vendor TUI; note what you see).
- [ ] Quit mid-run: run archives; `ps` shows no leftover agent processes.
- [ ] `kill -9` the app; relaunch; orphan sweep kills the leftovers.
- [ ] Reopen a run after starting a newer session on the same repo (worktrees are per repo, not per session; WP-31 unbuilt).
- [ ] Delete the running session from History.
- [ ] Run out of plan mid-task: what does the pane show? (unmeasured)
- [ ] Every pane goes quiet at once: does the sidebar say so?
- [ ] A pane waiting on a permission prompt: today reads "quiet", not "needs you".

## P4 — views and first run

- [ ] Fresh Mac account: install from DMG, approve in Privacy & Security, launch from Finder; `fleet` and the agent CLIs resolve (D-192, unverified).
- [ ] No agent CLI installed: gate names each seat, Start stays disabled.
- [ ] No folder chosen: testbed seeds at `~/.fleetor/testbed` and its tests pass.
- [ ] Start clicked twice fast: one fleet.
- [ ] Cmd+1..5, Cmd+B, Cmd +/−/0 with a terminal focused.
- [ ] Switch views mid-output; terminal buffers survive.
- [ ] Feed with thousands of messages stays usable; nothing says "delivered".
- [ ] Operator composer: reply with no prior sender.
- [ ] Tasks: non-owner says done (refused); owner reviews own task (refused); `task edit` restating one criterion wipes the rest.
- [ ] Integration: a predicted conflict lists paths; trunk moves after a receipt → "receipt stale".
- [ ] Scoreboard with zero archived runs, and with one live run.
- [ ] Settings: light mode applies to terminals; "Finish remaining tasks" toggled mid-run does not apply until next fleet.

## Known gaps a tester will hit

- README still says the login is copied into each worker; D-225/D-226 replaced that with a link.
- No "needs you" state for a pane stuck on a dialog (WP-35 S2/S3).
- Attention, gauge, spend and worker actions are uneven across harnesses (P1 table).
