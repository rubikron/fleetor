# codex ready-signal notes (#108)

**Version-stamped: `codex-cli 0.167.0`.** Zero tokens: only bracketed pastes without a carriage return, never a submitted prompt.

## The question

`wake` announced a codex pane once it had painted and been quiet for one `QUIET_SAMPLE`. A `fleet send` into a codex worker right after that was `accepted` and never started a turn. What signal means the pane reads input?

## What the live runs showed

- First run: message accepted 26.227, `tui startup initial frame scheduled duration_ms=24356` logged 26.271.
- Second run, on a build that already waited for the header words: message accepted 10:01:00.599, `initial frame scheduled duration_ms=467` at 00.638, no turn, and not left in the composer either (a later message was answered "I don't see an earlier operator message"). So the header is painted before codex reads input.

## How it was measured

Placed a real worker through `placement::place` against the operator's own login (linked, D-226), model `gpt-6.2-sol`, scratch root under `~/harness/.fleetor-roots/`, spawned as the app does at `AtOnce` so the wake does not interfere. Pasted `Q<n>Q` markers (no CR) at fixed offsets from spawn, then a final marker, and read which markers sit contiguously in the composer. The Rust-side `screen()` is a cumulative paint log, not a screen, so a marker only counts as kept if it is still in the composer next to the later ones.

- **First frame at spawn +0.29 s** (header `OpenAI Codex (v0.167.0) loading`, the composer placeholder, the path). Then the pane is silent from about +0.38 s to about +0.9–1.2 s. That silence is longer than `QUIET_SAMPLE`, so the wake announced it there.
- **Input in that window is discarded, not queued.** Pastes at +0.1 to +0.9 s were lost in every one of 8 ladder runs, and pastes at the first painted byte, at the header, and at header plus 0.4 s of quiet were lost in every start tried. They echo once into the screen and are then gone.
- **The cutoff is the session starting, not a timer.** It moved between +0.9 s and +1.9 s with the network. In every run a paste was kept from about 20 ms before the first `state=working` status OSC, and every paste before that was lost.
- **The signal is codex's own status OSC.** `ESC ] 7501 ; state=idle:app=codex ESC \` appears first when the session is configured (+0.9 to +1.1 s), 150 ms before `state=working` and the spinner title (`ESC ] 0 ; ⠙ worker-1 BEL`). The whole startup then runs as a working task that repaints a spinner every ~100 ms and ends in a second `state=idle` (+1.9 to +3.0 s). It is emitted with the cmux, ghostty and `TERM_PROGRAM` variables removed, so it is not terminal-specific. It is also emitted under the fabricated-provider panes of `tests/codex_bringup.rs`.
- **What did not work as a signal:** the header words and the placeholder (painted at +0.29 s, before input is read), the model name in the status line (a repaint that lands with the idle OSC; a paste at that instant was lost in 3 of 3 starts), a second `OpenAI Codex`, and header plus a 400 ms quiet window.
- **The log lines up.** With `RUST_LOG`-level logging on, `tui startup initial frame scheduled` lands 0.7 to 1.0 s after the header is painted, on the same beat as the first `state=idle`. That is why the live message sat 40 ms before that line.

## With the fix

The wake now waits for the first `state=idle` and then for quiet, as before. Over 5 starts on the same path, a paste written the instant `spawn` returned was kept every time (announce at +2.6 to +5.3 s, after the startup task and its spinner end). The same starts announced at once lost the paste every time.

## Not measured

- One start in the set had no `state=idle` before `state=working`: the first status OSC was `working` and the only `idle` came at the end of the startup task, so the wake announces later there, never earlier.
- Claude Code. It is `AtOnce` and has no wake.
- A start where codex has no startup task at all (no `state=working` after the first `state=idle`). The fixed 150 ms between them is shorter than the 400 ms quiet window, so the wake cannot announce inside it.
