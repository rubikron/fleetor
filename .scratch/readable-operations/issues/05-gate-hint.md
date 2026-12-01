# 05: Start gate — a one-line hint beside each seat's model

**What to build:** On the start gate, under each seat's model picker, one muted line tells the operator what the record says about that setup (D-204): `7 of 9 confirmed (45–94%) · ~$0.31 per accepted task · 4 runs  › Scoreboard`. Under n = 5 it says `3 tasks so far`; with no history, `no history for this setup`. It updates when the operator changes harness or model. The link opens the Scoreboard filtered to that setup. It reads the same measures as ticket 03–04 and never blocks Start.

Match **mock 8**.

**Blocked by:** 04.

**Status:** done

- [x] Three variants render correctly (render test for each).
- [x] Changing a seat's model changes its hint without reopening the gate.
- [x] The gate's existing checks and Start button behave exactly as before.
- [x] Matches mock 8, both themes.
- [x] Definition of done.

## How it landed

`SetupHintLine` under each `SeatRow` model picker (the live gate is in `Homepage.tsx`), computed by `ui/src/fleet/setupHint.ts` from one `scoreboard_setups` read at mount; track and pips reuse the Scoreboard's classes. Core `SetupRow` gained `runs`; the Scoreboard gained a `setup:` focus chip. Rules in D-216.
