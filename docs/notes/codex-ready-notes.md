# codex ready-signal notes (#108)

**Version-stamped: `codex-cli 0.167.0`.** Zero tokens: a fabricated provider on loopback, nothing real submitted.

## The question

`wake` announced a codex pane once it had painted and then been quiet for one `QUIET_SAMPLE`. A `fleet send` into a codex worker at the end of a slow start was `accepted` and never started a turn. What signal means the pane reads input?

## What the live run showed

`codex-tui.log` of the failing run: `tui startup initial frame scheduled duration_ms=24356`, logged at 09:15:26.27. The message was accepted at 09:15:26.227, 43 ms before codex created its session. So codex was blocked about 24 s in startup (remote plugin catalog fetch and sync) before it drew anything.

## What was measured

All against a seeded `CODEX_HOME` and `--no-alt-screen`, through `PaneRegistry`, as `tests/codex_bringup.rs` does.

- **A normal start paints its mode-setting bytes and its first frame in one burst.** Announce at 0.84 s. The burst is `ESC[?2004h ESC[>4;0m ESC[>5u ESC[?1004h ... OSC 10/11 queries ... ` then the frame: header `>_ OpenAI Codex (v0.167.0)`, a tip line, the composer `› Ask Codex to do anything`, the status line.
- **A message written at any point of a normal start is read.** Delivered at 0.1 s (55 bytes painted, before the frame), 0.7 s and 2.5 s into an unwoken pane: all three reached the wire. Delivered the instant a woken pane was announced: reached the wire.
- **A start that blocks before its first frame is the failing shape.** Not reproduced for real: the block needs the operator's ChatGPT login for the remote plugin fetch, and a stalled proxy does not stand in for it (first frame still at 1.2 s). It was emulated with a wrapper that prints `ESC[?2004h`, sleeps 6 s, then execs codex. The wake announced it at 0.85 s on 8 painted bytes. The message delivered then did **not** reach the wire, and was left typed in the composer (`› MEASURE-SENTINEL`) unsubmitted when the first frame drew. The wrapper's pty is in cooked mode while it sleeps, so how real codex loses the input (dropped, or flushed on entering raw mode) is not established. The pane in the live run stayed blank.
- **With the ready words required, the same emulated block** was announced at 7.9 s, 30 ms after the first frame, and the message delivered then reached the wire. A normal start is still announced at 0.84 s.

## The signal

The first frame's header words, `OpenAI Codex`, read from the paint with escapes and whitespace removed. Header and composer are painted in the same frame, and neither appears while codex is blocked, so there is nothing to confuse it with. The trust dialog does not paint it, so the trust-gate refusal is unchanged.

Not chosen: the composer placeholder `Ask Codex to do anything`, which is a tip-style string that can change between builds; the bare `›`, which is too generic.

## Not measured

- The real 24 s block, for the reason above. The fix is shaped by the log and the emulation, not by a reproduction.
- Claude Code. Its pane is `AtOnce` and has no wake, so the quiet-versus-ready question does not arise there.
