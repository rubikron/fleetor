# Continue, end to end in the app

2026-12-24. A debug build with its own `FLEETOR_TEST_ROOT` and stand-in panes (no agents, no spend). The stand-in ran orch's commands inside orch's own pane (D-235). Orch posted a goal and three tasks, drafted an order, added a seat (worker-5) and messaged the operator. A standing order was saved for the project. Then the app was quit and reopened.

**What held, all observed in the app:**
- Home's card shows the goal, orch's last message, counts and every seat, worker-5 included. "Read the review" is on the card.
- **Continue** reopens the same fleet: orch, worker-1, worker-2 and worker-5 are live again. Orch's message box holds the draft (goal, open tasks, the active standing order; a retired one stays out). Nothing reached a pane. The order comes back with the standing order in it.
- **History's Open** reopens the newest sitting the same way.
- **Delete** asks in place, then removes all three sittings, their sessions, worktrees and branches. Home falls back to the start screen.

**What broke, fixed in #173:** after a reopened sitting with no task changes, the card lost its goal and counted 0 open, because each sitting archives only the tasks it touched. The card now reads the whole lineage.

**Not covered:** approving the order (it needs typing in the purpose field, which the run couldn't drive), and real agents. The stand-in panes have no transcript, so the chat view is empty where a real orch would show the earlier conversation.

| Home | After Continue |
|---|---|
| ![home](https://raw.githubusercontent.com/rubikron/fleetor/wp-46-screens/wp46/e2e/02-home.png) | ![continue](https://raw.githubusercontent.com/rubikron/fleetor/wp-46-screens/wp46/e2e/03-continued.png) |

| Delete, asked in place | After delete |
|---|---|
| ![ask](https://raw.githubusercontent.com/rubikron/fleetor/wp-46-screens/wp46/e2e/08-delete-ask.png) | ![deleted](https://raw.githubusercontent.com/rubikron/fleetor/wp-46-screens/wp46/e2e/09-deleted.png) |
